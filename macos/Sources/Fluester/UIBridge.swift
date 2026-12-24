import AppKit
import AVFoundation
import FluesterCore

// Kanal zur Oberfläche (fluester-ui): Unix-Socket `ui.sock` im Support-Ordner. Eine Verbindung = eine Anfrage:
// eine Zeile JSON hin, eine Zeile JSON zurück. Protokoll: rust/IPC.md.

/// Der Socket selbst. Annehmen und Lesen auf eigenen Threads, die Befehle laufen auf dem Main-Thread (`UIBridge`).
final class UISocketServer: @unchecked Sendable {
    typealias Handler = @Sendable (Data) async -> Data

    let path: String
    private let handler: Handler
    private let lock = NSLock()
    private var listener: Int32 = -1   // nur unter lock

    init(path: String, handler: @escaping Handler) {
        self.path = path
        self.handler = handler
    }

    @discardableResult
    func start() -> Bool {
        let bytes = Array(path.utf8)
        var addr = sockaddr_un()
        guard bytes.count < MemoryLayout.size(ofValue: addr.sun_path) else {
            NSLog("Flüster: Pfad für ui.sock zu lang (%@)", path)
            return false
        }
        unlink(path)
        let fd = socket(AF_UNIX, SOCK_STREAM, 0)
        guard fd >= 0 else {
            NSLog("Flüster: ui.sock – socket() fehlgeschlagen (%d)", errno)
            return false
        }
        addr.sun_family = sa_family_t(AF_UNIX)
        addr.sun_len = UInt8(MemoryLayout<sockaddr_un>.size)
        withUnsafeMutableBytes(of: &addr.sun_path) { $0.copyBytes(from: bytes) }
        // Von Anfang an nur für den Nutzer (kein Zeitfenster mit offenen Rechten)
        let oldMask = umask(0o077)
        let bound = withUnsafePointer(to: &addr) { p in
            p.withMemoryRebound(to: sockaddr.self, capacity: 1) { Darwin.bind(fd, $0, socklen_t(MemoryLayout<sockaddr_un>.size)) }
        }
        umask(oldMask)
        guard bound == 0, Darwin.listen(fd, 8) == 0 else {
            NSLog("Flüster: ui.sock – bind/listen fehlgeschlagen (%d)", errno)
            Darwin.close(fd)
            return false
        }
        chmod(path, 0o600)
        lock.lock(); listener = fd; lock.unlock()
        let thread = Thread { [self] in acceptLoop(fd) }
        thread.name = "Fluester.UISocket"
        thread.qualityOfService = .userInitiated
        thread.start()
        return true
    }

    func stop() {
        lock.lock()
        let fd = listener
        listener = -1
        lock.unlock()
        if fd >= 0 {
            Darwin.shutdown(fd, SHUT_RDWR)
            Darwin.close(fd)
        }
        unlink(path)
    }

    private func acceptLoop(_ fd: Int32) {
        while true {
            let client = Darwin.accept(fd, nil, nil)
            if client < 0 {
                if errno == EINTR { continue }
                return   // geschlossen
            }
            var on: Int32 = 1
            setsockopt(client, SOL_SOCKET, SO_NOSIGPIPE, &on, socklen_t(MemoryLayout<Int32>.size))
            var tv = timeval(tv_sec: 5, tv_usec: 0)
            setsockopt(client, SOL_SOCKET, SO_RCVTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))
            let handler = self.handler
            DispatchQueue.global(qos: .userInitiated).async {
                let request = UISocketServer.readLine(client)
                Task {
                    var reply = await handler(request)
                    reply.append(0x0A)
                    UISocketServer.writeAll(client, reply)
                    Darwin.close(client)
                }
            }
        }
    }

    /// Bis zum Zeilenende lesen, höchstens 64 KB.
    private static func readLine(_ fd: Int32) -> Data {
        var data = Data()
        var buf = [UInt8](repeating: 0, count: 4096)
        while data.count < 65_536 {
            let n = buf.withUnsafeMutableBytes { Darwin.read(fd, $0.baseAddress, $0.count) }
            if n < 0 && errno == EINTR { continue }
            if n <= 0 { break }
            data.append(contentsOf: buf[0..<n])
            if let i = data.firstIndex(of: 0x0A) { return Data(data[data.startIndex..<i]) }
        }
        return data
    }

    private static func writeAll(_ fd: Int32, _ data: Data) {
        data.withUnsafeBytes { (raw: UnsafeRawBufferPointer) in
            guard var p = raw.baseAddress else { return }
            var left = raw.count
            while left > 0 {
                let n = Darwin.write(fd, p, left)
                if n < 0 && errno == EINTR { continue }
                if n <= 0 { return }
                p += n
                left -= n
            }
        }
    }
}

/// Führt die Befehle der Oberfläche aus – mit genau den Bausteinen, die das Diktat selbst nutzt.
@MainActor
final class UIBridge {
    private weak var app: AppDelegate?
    private var server: UISocketServer?

    static var socketPath: String { AppPaths.support.appendingPathComponent("ui.sock").path }

    init(app: AppDelegate) {
        self.app = app
    }

    func start() {
        let server = UISocketServer(path: Self.socketPath) { [weak self] data in
            guard let self else { return Data(#"{"ok":false,"error":"Flüster wird beendet"}"#.utf8) }
            return await self.handle(data)
        }
        if server.start() { self.server = server }
    }

    func stop() {
        server?.stop()
        server = nil
    }

    func handle(_ data: Data) async -> Data {
        guard let obj = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
              let cmd = obj["cmd"] as? String else {
            return Self.encode(["ok": false, "error": "Ungültige Anfrage"])
        }
        do {
            var reply = try await run(cmd, obj)
            reply["ok"] = true
            return Self.encode(reply)
        } catch {
            return Self.encode(["ok": false, "error": error.localizedDescription])
        }
    }

    private static func encode(_ obj: [String: Any]) -> Data {
        if JSONSerialization.isValidJSONObject(obj),
           let d = try? JSONSerialization.data(withJSONObject: obj, options: [.withoutEscapingSlashes]) {
            return d
        }
        return Data(#"{"ok":false,"error":"Antwort nicht darstellbar"}"#.utf8)
    }

    private static func string(_ obj: [String: Any], _ key: String) -> String {
        (obj[key] as? String) ?? ""
    }

    private static func number(_ obj: [String: Any], _ key: String, _ fallback: Double) -> Double {
        (obj[key] as? NSNumber)?.doubleValue ?? fallback
    }

    // MARK: Befehle

    private func run(_ cmd: String, _ obj: [String: Any]) async throws -> [String: Any] {
        guard let app, let controller = app.controller else { throw FluesterError("Flüster startet noch") }
        switch cmd {
        case "hello":
            return ["app": AppUpdater.currentVersion, "os": "mac", "protocol": 1]

        case "status":
            return status(app, controller)

        case "reload-settings":
            app.store.reloadFromDisk()
            return [:]

        case "mics":
            let def = AudioDevices.defaultInputID
            let mics: [[String: Any]] = AudioDevices.inputs().map { d in
                ["id": d.uid, "name": d.name, "isDefault": d.id == def, "bluetooth": AudioDevices.transport(d.id) == .bluetooth]
            }
            return ["mics": mics, "defaultName": AudioDevices.defaultInput?.name ?? ""]

        case "mic-test":
            return try await micTest(id: Self.string(obj, "id"), seconds: Self.number(obj, "seconds", 3))

        case "capture-key":
            return try await captureKey(app, timeout: Self.number(obj, "timeoutMs", 10_000) / 1000)

        case "try-cleanup":
            let text = Self.string(obj, "text").trimmingCharacters(in: .whitespacesAndNewlines)
            guard !text.isEmpty else { throw FluesterError("Kein Text zum Bereinigen") }
            let s = app.store.s
            let r = await DictationController.cleanText(text, style: s.styles.style(for: .other), appName: "", settings: s)
            let usedAi = r.warning == nil && Rewriters.cleanup(s) != nil && Stats.wordCount(text) >= 3
            var out: [String: Any] = ["text": r.text, "usedAi": usedAi]
            if let w = r.warning { out["warning"] = w }
            return out

        case "permissions":
            return ["items": permissions(app)]

        case "open-permission":
            try openPermission(app, Self.string(obj, "id"))
            return [:]

        case "secret-get":
            let provider = Self.string(obj, "provider")
            guard !provider.isEmpty else { throw FluesterError("Kein Anbieter angegeben") }
            return ["key": Keychain.apiKey(for: provider) ?? ""]

        case "secret-set":
            let provider = Self.string(obj, "provider")
            guard !provider.isEmpty else { throw FluesterError("Kein Anbieter angegeben") }
            Keychain.setAPIKey(Self.string(obj, "key"), for: provider)
            return [:]

        case "unload-model":
            await WhisperServer.shared.stop()
            return [:]

        case "check-update":
            let latest = try await AppUpdater.latest()
            let current = AppUpdater.currentVersion
            return ["current": current, "latest": latest, "available": Updates.isNewer(latest, than: current), "notes": ""]

        case "install-update":
            let latest = try await AppUpdater.latest()
            guard Updates.isNewer(latest, than: AppUpdater.currentVersion) else { throw FluesterError("Flüster ist schon aktuell") }
            let (newApp, work) = try await AppUpdater.download(latest)
            try AppUpdater.startReplace(with: newApp, work: work)
            // Erst antworten, dann beenden – das Skript ersetzt die App und öffnet sie neu
            onMain(after: 0.5) { NSApp.terminate(nil) }
            return ["version": latest]

        case "onboarding-done":
            app.store.s.onboardingDone = true
            app.closeOnboarding()
            app.restartHotkey()
            return [:]

        default:
            throw FluesterError("unbekannter Befehl")
        }
    }

    private func status(_ app: AppDelegate, _ c: DictationController) -> [String: Any] {
        let s = app.store.s
        let state: String
        switch c.state {
        case .idle: state = "idle"
        case .recording: state = "recording"
        case .processing: state = "processing"
        }
        var problems: [String] = []
        if !Permissions.accessibility { problems.append("Bedienungshilfen fehlen – die Diktat-Taste ist aus") }
        else if !c.hotkeyActive { problems.append("Diktat-Taste nicht aktiv – unter Berechtigungen neu starten") }
        if !Permissions.microphoneGranted { problems.append("Mikrofon nicht freigegeben") }
        if let e = c.lastError { problems.append(e) }
        let mic = AudioDevices.resolve(uid: s.microphoneUID, name: s.microphoneName)?.name ?? ""
        return [
            "state": state,
            "hotkeyLabel": s.hotkeyLabel,
            "hotkeyActive": c.hotkeyActive,
            "microphone": mic,
            "defaultMicrophone": AudioDevices.defaultInput?.name ?? "",
            "problems": problems,
            "engine": s.engine.label,
        ]
    }

    /// Kurz aufnehmen und den Pegel messen – mit einem eigenen Recorder, das Diktat bleibt unberührt.
    private func micTest(id: String, seconds: Double) async throws -> [String: Any] {
        guard Permissions.microphoneGranted else { throw FluesterError("Mikrofon nicht freigegeben – unter Berechtigungen erlauben") }
        let secs = min(max(seconds, 0.5), 10)
        let name = id.isEmpty ? "" : (AudioDevices.inputs().first { $0.uid == id }?.name ?? "")
        let recorder = AudioRecorder()
        let failure: Error? = await withCheckedContinuation { (cont: CheckedContinuation<Error?, Never>) in
            recorder.start(deviceUID: id, deviceName: name, avoidBluetooth: false, keepOpenSeconds: 0) { error in
                cont.resume(returning: error)
            }
        }
        if let failure {
            _ = recorder.stop()
            throw failure
        }
        try? await Task.sleep(nanoseconds: UInt64(secs * 1_000_000_000))
        let samples = recorder.stop().samples
        var peak: Float = 0
        var sum: Double = 0
        for x in samples {
            let a = abs(x)
            if a > peak { peak = a }
            sum += Double(x) * Double(x)
        }
        let rms = samples.isEmpty ? 0 : (sum / Double(samples.count)).squareRoot()
        return ["peak": min(Double(peak), 1), "rms": min(rms, 1), "seconds": secs]
    }

    /// Nächste Taste – systemweit, denn das Fenster der Oberfläche gehört nicht zu Flüster. Die Diktat-Taste ruht solange.
    private func captureKey(_ app: AppDelegate, timeout: Double) async throws -> [String: Any] {
        guard Permissions.accessibility else {
            throw FluesterError("Bedienungshilfen fehlen – ohne sie kann Flüster keine Taste aufnehmen")
        }
        app.setHotkeySuspended(true)
        defer { app.setHotkeySuspended(false) }
        let session = KeyCaptureSession()
        switch await session.run(timeout: min(max(timeout, 1), 30)) {
        case .success(let code, let name, let choice):
            return ["code": code, "name": choice == .custom ? name : choice.label, "hotkey": choice.rawValue]
        case .failure(let message):
            throw FluesterError(message)
        }
    }

    private func permissions(_ app: AppDelegate) -> [[String: Any]] {
        var items: [[String: Any]] = [
            ["id": "microphone", "name": "Mikrofon", "ok": Permissions.microphoneGranted,
             "help": "Zum Aufnehmen, nur solange die Taste gedrückt ist.", "canOpen": true],
            ["id": "accessibility", "name": "Bedienungshilfen", "ok": Permissions.accessibility,
             "help": "Für die Diktat-Taste und zum Einfügen in andere Apps. Flüster in der Liste einschalten.", "canOpen": true],
        ]
        if app.store.s.engine == .apple {
            items.append(["id": "speechRecognition", "name": "Spracherkennung (optional)", "ok": Permissions.speechRecognitionGranted,
                          "help": "Nur für die ältere Apple-Erkennung, die einspringt, solange das neue Sprachpaket lädt.", "canOpen": true])
        }
        items.append(["id": "keyboard", "name": "Diktat-Taste aktiv", "ok": app.hotkeyActive,
                      "help": "Startet automatisch, sobald Bedienungshilfen erlaubt sind.", "canOpen": true, "actionTitle": "Neu starten"])
        return items
    }

    private func openPermission(_ app: AppDelegate, _ id: String) throws {
        switch id {
        case "microphone":
            if Permissions.microphone == .notDetermined { Permissions.requestMicrophone { _ in } }
            else { Permissions.openPrivacy("Privacy_Microphone") }
        case "accessibility":
            Permissions.promptAccessibility()
            Permissions.openPrivacy("Privacy_Accessibility")
        case "speechRecognition":
            if Permissions.speechRecognitionUndetermined { Permissions.requestSpeechRecognition() }
            else { Permissions.openPrivacy("Privacy_SpeechRecognition") }
        case "inputMonitoring":
            Permissions.openPrivacy("Privacy_ListenEvent")
        case "keyboard":
            app.restartHotkey()
        default:
            throw FluesterError("Unbekannte Berechtigung: \(id)")
        }
    }
}

enum KeyCaptureResult: Sendable {
    case success(code: Int, name: String, choice: HotkeyChoice)
    case failure(String)
}

/// Wartet auf die nächste Taste (systemweit und in eigenen Fenstern) und prüft sie wie „Eigene Taste …“.
@MainActor
final class KeyCaptureSession {
    private var monitors: [Any] = []
    private var cont: CheckedContinuation<KeyCaptureResult, Never>?
    private var timer: Timer?

    func run(timeout: Double) async -> KeyCaptureResult {
        await withCheckedContinuation { (c: CheckedContinuation<KeyCaptureResult, Never>) in
            begin(c, timeout: timeout)
        }
    }

    private func begin(_ c: CheckedContinuation<KeyCaptureResult, Never>, timeout: Double) {
        cont = c
        if let g = NSEvent.addGlobalMonitorForEvents(matching: [.keyDown, .flagsChanged], handler: { [weak self] e in
            MainActor.assumeIsolated { self?.handle(e) }
        }) {
            monitors.append(g)
        }
        if let l = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .flagsChanged], handler: { [weak self] e in
            MainActor.assumeIsolated { self?.handle(e) }
            return nil
        }) {
            monitors.append(l)
        }
        timer = Timer.scheduledTimer(withTimeInterval: timeout, repeats: false) { [weak self] _ in
            MainActor.assumeIsolated { self?.finish(.failure("Keine Taste gedrückt")) }
        }
    }

    private func handle(_ e: NSEvent) {
        let code = Int(e.keyCode)
        if e.type == .flagsChanged {
            // Nur das Drücken eines Modifiers zählt, nicht das Loslassen
            let f: NSEvent.ModifierFlags
            switch code {
            case 0x37, 0x36: f = .command
            case 0x3A, 0x3D: f = .option
            case 0x3B, 0x3E: f = .control
            case 0x38, 0x3C: f = .shift
            case 0x3F: f = .function
            case 0x39: f = .capsLock
            default: return
            }
            if !e.modifierFlags.contains(f) && code != 0x39 { return }
        } else if e.isARepeat {
            return
        }
        let v = HotkeyCapture.mac(code)
        if v.ok {
            let name = HotkeyCapture.macName(code, characters: e.type == .keyDown ? e.charactersIgnoringModifiers : nil)
            finish(.success(code: code, name: name, choice: v.choice))
        } else {
            finish(.failure(v.error ?? "Diese Taste geht nicht"))
        }
    }

    private func finish(_ r: KeyCaptureResult) {
        guard let c = cont else { return }
        cont = nil
        timer?.invalidate()
        timer = nil
        for m in monitors { NSEvent.removeMonitor(m) }
        monitors = []
        c.resume(returning: r)
    }
}
