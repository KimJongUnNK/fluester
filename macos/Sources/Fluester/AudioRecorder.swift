import AVFoundation
import CoreAudio
import AudioToolbox
import FluesterCore

/// Mikrofon-Aufnahme: AVAudioEngine → 16 kHz mono Float32 im Speicher, plus Pegel für die Wellenform.
/// USB-fest: findet das Mikrofon auch unter neuer UID (anderer Port oder Hub), nimmt alle Kanäle mit, übernimmt die
/// Abtastrate des Geräts und baut sich neu auf, wenn sich mitten im Diktat das Gerät ändert (abgesteckt, Hub trennt kurz).
final class AudioRecorder {
    static let sampleRate: Double = 16000
    /// So viel Audio vor dem Tastendruck kommt mit, wenn das Mikrofon schon offen war (erste Silbe nicht abschneiden).
    static let preRollSeconds: Double = 0.3

    /// Alles, was das Audio-Gerät anfasst, läuft hier – nie auf dem Main-Thread. Ein Bluetooth-Kopfhörer braucht zum
    /// Umschalten bis zu ein paar Sekunden; solange stand früher die Tastenerkennung still (Loslassen kam zu spät an).
    private let queue = DispatchQueue(label: "app.fluester.audio", qos: .userInteractive)

    private var engine: AVAudioEngine?             // nur auf queue
    private var configObserver: NSObjectProtocol?  // nur auf queue
    private var wantedUID = ""                     // nur auf queue
    private var wantedName = ""                    // nur auf queue
    private var avoidBluetooth = false             // nur auf queue
    private var keepOpen: Double = 0               // nur auf queue: Sekunden offen halten nach dem Diktat, < 0 = immer
    private var closeToken = 0                     // nur auf queue: spätes Schließen abbrechen
    private var restarts = 0                       // nur auf queue

    private let lock = NSLock()
    private var converter: AVAudioConverter?   // nur unter lock
    private var samples: [Float] = []          // nur unter lock
    private var ring: [Float] = []             // nur unter lock: die letzten Sekunden, auch zwischen den Diktaten
    private var capturing = false              // nur unter lock
    private var liveSignaled = false           // nur unter lock
    private var openKey: String?               // nur unter lock: mit welchen Einstellungen das offene Gerät läuft
    /// Zählt jede Aufnahme hoch; Rückmeldungen einer alten Aufnahme werden verworfen. Nur unter lock.
    private var generation = 0

    private var startDate = Date()
    private(set) var isRecording = false

    /// Das gewählte Mikrofon, so wie es gerade heißt – auch wenn es unter neuer UID wiedergefunden wurde.
    /// nil = Systemstandard (so eingestellt oder weil das gewählte fehlt). Gültig in der Rückmeldung von `start`.
    private(set) var selected: AudioDevices.Device?
    /// Das gewählte Mikrofon fehlt oder streikt, es läuft der Systemstandard.
    private(set) var usingFallback = false
    /// Statt des Bluetooth-Kopfhörers (Standard-Eingang) nimmt das eingebaute Mikrofon auf.
    private(set) var avoidedBluetooth: String?

    /// Wird auf dem Main-Thread mit dem aktuellen Pegel (0…1) aufgerufen.
    var onLevel: ((Float) -> Void)?
    /// Main-Thread: das Mikrofon liefert echten Ton – ab jetzt kommt das Gesprochene an. Parameter: Nummer der Aufnahme.
    var onLive: ((Int) -> Void)?

    /// Nummer der laufenden Aufnahme (für `onLive`).
    var currentRecording: Int { lock.lock(); defer { lock.unlock() }; return generation }

    /// Aufnahme starten. Kehrt sofort zurück; das Gerät wird im Hintergrund geöffnet – oder ist noch offen, dann geht es
    /// ohne Verzögerung los, mit einem kurzen Vorlauf. `completion` kommt auf dem Main-Thread: nil = läuft, sonst der Fehler.
    /// `keepOpenSeconds`: so lange bleibt das Mikrofon nach dem Diktat offen (0 = gleich schließen, < 0 = immer offen).
    func start(deviceUID: String, deviceName: String = "", avoidBluetooth: Bool = false, keepOpenSeconds: Double = 0,
               completion: @escaping (Error?) -> Void) {
        if isRecording { _ = stop() }
        let key = "\(deviceUID)|\(deviceName)|\(avoidBluetooth)"
        lock.lock()
        generation += 1
        let gen = generation
        let warm = openKey == key
        samples = warm ? Array(ring.suffix(Int(Self.sampleRate * Self.preRollSeconds))) : []
        capturing = true
        liveSignaled = false
        lock.unlock()
        isRecording = true
        startDate = Date()
        queue.async { [self] in
            closeToken += 1          // geplantes Schließen abbrechen
            keepOpen = keepOpenSeconds
            guard isCurrent(gen) else { return }
            if warm, engine?.isRunning == true {
                DispatchQueue.main.async { completion(nil) }
                return
            }
            teardown()
            wantedUID = deviceUID
            wantedName = deviceName
            self.avoidBluetooth = avoidBluetooth
            restarts = 0
            var failure: Error?
            do {
                try startEngine()
                lock.lock(); openKey = key; lock.unlock()
                // Inzwischen gestoppt (z. B. kurzer Tipp) → je nach Einstellung offen lassen oder schließen
                if !isCurrent(gen) { scheduleClose() }
            } catch {
                failure = error
            }
            DispatchQueue.main.async { completion(failure) }
        }
    }

    private func isCurrent(_ gen: Int) -> Bool {
        lock.lock(); defer { lock.unlock() }
        return gen == generation
    }

    /// Bei „Systemstandard“: eingebautes Mikrofon statt Bluetooth-Kopfhörer (siehe `InputRoute`), sonst nil.
    private func systemDefaultDevice() -> AudioDevices.Device? {
        avoidedBluetooth = nil
        let all = AudioDevices.inputs()
        let def = AudioDevices.defaultInputID
        let i = InputRoute.systemDefault(defaultIndex: all.firstIndex { $0.id == def },
                                         transports: all.map { AudioDevices.transport($0.id) }, avoidBluetooth: avoidBluetooth)
        guard let i else { return nil }
        avoidedBluetooth = all.first { $0.id == def }?.name
        NSLog("Flüster: Standard-Eingang ist Bluetooth (%@) – nehme „%@“", avoidedBluetooth ?? "?", all[i].name)
        return all[i]
    }

    /// Gerät auflösen und Engine starten. Frisch eingesteckte oder gerade aufgewachte USB-Geräte sind manchmal erst nach
    /// einem Moment bereit – dann noch einmal versuchen, zuletzt mit dem Systemstandard.
    private func startEngine() throws {
        let device = AudioDevices.resolve(uid: wantedUID, name: wantedName)
        selected = device
        usingFallback = !wantedUID.isEmpty && device == nil
        if usingFallback {
            NSLog("Flüster: gewähltes Mikrofon „%@“ nicht angeschlossen – nehme den Systemstandard", wantedName.isEmpty ? wantedUID : wantedName)
        }
        do {
            try runEngine(device: device ?? systemDefaultDevice())
        } catch {
            guard let device else { throw error }
            NSLog("Flüster: Mikrofon „%@“ startet nicht (%@) – neuer Versuch", device.name, error.localizedDescription)
            Thread.sleep(forTimeInterval: 0.25)
            do {
                try runEngine(device: AudioDevices.resolve(uid: wantedUID, name: wantedName) ?? device)
            } catch {
                NSLog("Flüster: Mikrofon „%@“ startet nicht (%@) – nehme den Systemstandard", device.name, error.localizedDescription)
                selected = nil
                usingFallback = true
                try runEngine(device: systemDefaultDevice())
            }
        }
    }

    private func runEngine(device: AudioDevices.Device?) throws {
        let engine = AVAudioEngine()
        let input = engine.inputNode
        if let device {
            guard let unit = input.audioUnit else { throw FluesterError("Mikrofon „\(device.name)“ lässt sich nicht wählen") }
            var id = device.id
            let status = AudioUnitSetProperty(unit, kAudioOutputUnitProperty_CurrentDevice, kAudioUnitScope_Global, 0, &id, UInt32(MemoryLayout<AudioDeviceID>.size))
            guard status == noErr else { throw FluesterError("Mikrofon „\(device.name)“ lässt sich nicht wählen (Fehler \(status))") }
        }
        // Der Tap muss die Abtastrate der Hardware haben, sonst bricht AVAudioEngine mit einer Ausnahme ab (Absturz).
        // Nach dem Gerätewechsel kann das Ausgabeformat noch das des alten Geräts sein – dann aus der Hardware bauen.
        let hw = input.inputFormat(forBus: 0)
        guard hw.sampleRate > 0, hw.channelCount > 0 else { throw FluesterError("Kein Mikrofon gefunden") }
        let out = input.outputFormat(forBus: 0)
        let tapFormat: AVAudioFormat? = out.sampleRate == hw.sampleRate && out.channelCount > 0 ? out
            : AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: hw.sampleRate, channels: hw.channelCount, interleaved: false)
        guard let tapFormat else { throw FluesterError("Audioformat des Mikrofons wird nicht unterstützt") }
        input.installTap(onBus: 0, bufferSize: 2048, format: tapFormat) { [weak self] buffer, _ in
            self?.process(buffer)
        }
        engine.prepare()
        do {
            try engine.start()
        } catch {
            input.removeTap(onBus: 0)
            throw FluesterError("Mikrofon lässt sich nicht starten: \(error.localizedDescription)")
        }
        self.engine = engine
        configObserver = NotificationCenter.default.addObserver(forName: .AVAudioEngineConfigurationChange, object: engine, queue: nil) { [weak self] _ in
            guard let self else { return }
            self.queue.async { self.configurationChanged() }
        }
    }

    /// Gerät mitten im Diktat abgesteckt, Hub hat kurz getrennt, Abtastrate geändert: AVAudioEngine hält dann still an.
    /// Während einer Aufnahme neu aufbauen und weiter aufnehmen – das bisher Gesagte bleibt erhalten. Ohne Aufnahme nur
    /// schließen; das nächste Diktat öffnet neu.
    private func configurationChanged() {
        lock.lock(); let active = capturing; lock.unlock()
        guard active, restarts < 5 else { teardown(); return }
        restarts += 1
        teardown()
        do {
            try startEngine()
            NSLog("Flüster: Audio-Gerät geändert – Aufnahme läuft weiter mit %@", selected?.name ?? "dem Systemstandard")
        } catch {
            NSLog("Flüster: Aufnahme nach Gerätewechsel nicht fortsetzbar: %@", error.localizedDescription)
        }
    }

    /// Nach dem Diktat: je nach Einstellung gleich schließen, später schließen oder offen lassen.
    private func scheduleClose() {
        closeToken += 1
        let token = closeToken
        if keepOpen == 0 { teardown(); return }
        guard keepOpen > 0 else { return }
        queue.asyncAfter(deadline: .now() + keepOpen) { [self] in
            lock.lock(); let active = capturing; lock.unlock()
            if token == closeToken, !active { teardown() }
        }
    }

    /// Offenes Mikrofon schließen, wenn gerade nicht aufgenommen wird (z. B. Einstellung geändert, Mac schläft ein).
    func closeIfIdle() {
        queue.async { [self] in
            lock.lock(); let active = capturing; lock.unlock()
            if !active { closeToken += 1; teardown() }
        }
    }

    private func teardown() {
        lock.lock(); openKey = nil; ring.removeAll(keepingCapacity: true); lock.unlock()
        if let o = configObserver {
            NotificationCenter.default.removeObserver(o)
            configObserver = nil
        }
        guard let engine else { return }
        engine.inputNode.removeTap(onBus: 0)
        engine.stop()
        self.engine = nil
    }

    private func process(_ buffer: AVAudioPCMBuffer) {
        let frames = Int(buffer.frameLength)
        guard frames > 0, let data = buffer.floatChannelData else { return }
        let count = Int(buffer.format.channelCount)
        let interleaved = buffer.format.isInterleaved
        let stride = buffer.stride
        let channels: [[Float]] = (0..<count).map { c in
            interleaved ? (0..<frames).map { data[0][$0 * stride + c] } : Array(UnsafeBufferPointer(start: data[c], count: frames))
        }
        let mono = AudioUtil.downmix(channels)
        let lvl = mono.withUnsafeBufferPointer { AudioUtil.level($0) }
        // Bluetooth liefert beim Umschalten erst reine Nullen – „bereit“ erst, wenn echter Ton ankommt
        let hasSignal = mono.contains { abs($0) > 1e-6 }

        let rate = buffer.format.sampleRate
        lock.lock()
        defer { lock.unlock() }
        let converted: [Float]
        if rate == Self.sampleRate {
            converted = mono
        } else {
            guard let src = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: rate, channels: 1, interleaved: false),
                  let target = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: Self.sampleRate, channels: 1, interleaved: false) else { return }
            // Neuer Wandler, wenn sich die Rate ändert (anderes Gerät nach einem Wechsel mitten im Diktat)
            if converter?.inputFormat.sampleRate != rate { converter = AVAudioConverter(from: src, to: target) }
            guard let converter = converter,
                  let inBuf = AVAudioPCMBuffer(pcmFormat: src, frameCapacity: AVAudioFrameCount(frames)),
                  let dst = inBuf.floatChannelData,
                  let out = AVAudioPCMBuffer(pcmFormat: target, frameCapacity: AVAudioFrameCount(Double(frames) * Self.sampleRate / rate + 64)) else { return }
            inBuf.frameLength = AVAudioFrameCount(frames)
            mono.withUnsafeBufferPointer { dst[0].update(from: $0.baseAddress!, count: frames) }
            let fed = Flag()
            var error: NSError?
            let status = converter.convert(to: out, error: &error) { _, inputStatus in
                if fed.value {
                    inputStatus.pointee = .noDataNow
                    return nil
                }
                fed.value = true
                inputStatus.pointee = .haveData
                return inBuf
            }
            guard status != .error, let result = out.floatChannelData, out.frameLength > 0 else { return }
            converted = Array(UnsafeBufferPointer(start: result[0], count: Int(out.frameLength)))
        }
        // Vorlauf für das nächste Diktat (nur solange das Mikrofon offen bleibt)
        ring.append(contentsOf: converted)
        let maxRing = Int(Self.sampleRate)
        if ring.count > maxRing * 2 { ring.removeFirst(ring.count - maxRing) }
        guard capturing else { return }
        samples.append(contentsOf: converted)
        let gen = generation
        DispatchQueue.main.async { [weak self] in self?.onLevel?(lvl) }
        if hasSignal && !liveSignaled {
            liveSignaled = true
            DispatchQueue.main.async { [weak self] in self?.onLive?(gen) }
        }
    }

    /// Stoppt und liefert die Aufnahme. Kehrt sofort zurück; das Gerät wird im Hintergrund geschlossen
    /// oder – je nach Einstellung – für das nächste Diktat offen gehalten.
    func stop() -> (samples: [Float], seconds: Double) {
        guard isRecording else { return ([], 0) }
        isRecording = false
        lock.lock()
        generation += 1
        capturing = false
        let s = samples
        samples = []
        lock.unlock()
        queue.async { [self] in scheduleClose() }
        return (s, Date().timeIntervalSince(startDate))
    }

    var elapsed: Double { isRecording ? Date().timeIntervalSince(startDate) : 0 }
}

/// Veränderbarer Merker für Closures (statt eingefangener `var`).
final class Flag: @unchecked Sendable {
    var value = false
}

/// Eingabegeräte über CoreAudio.
enum AudioDevices {
    struct Device: Identifiable, Hashable {
        let id: AudioDeviceID
        let uid: String
        let name: String
    }

    /// Kommt auf dem Main-Thread, wenn Geräte an- oder abgesteckt werden oder sich der Standard-Eingang ändert.
    static let changed = Notification.Name("FluesterAudioDevicesChanged")

    /// Eingänge mit mindestens einem Kanal – ohne verborgene und gerade verschwindende Geräte.
    static func inputs() -> [Device] {
        startMonitoring()
        var addr = AudioObjectPropertyAddress(mSelector: kAudioHardwarePropertyDevices, mScope: kAudioObjectPropertyScopeGlobal,
                                              mElement: kAudioObjectPropertyElementMain)
        var size: UInt32 = 0
        guard AudioObjectGetPropertyDataSize(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &size) == noErr, size > 0 else { return [] }
        var ids = [AudioDeviceID](repeating: 0, count: Int(size) / MemoryLayout<AudioDeviceID>.size)
        guard AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &size, &ids) == noErr else { return [] }
        return ids.compactMap { id in
            guard inputChannels(id) > 0,
                  (uint32Property(id, kAudioDevicePropertyDeviceIsAlive) ?? 1) != 0,
                  (uint32Property(id, kAudioDevicePropertyIsHidden) ?? 0) == 0,
                  let uid = stringProperty(id, kAudioDevicePropertyDeviceUID), let name = stringProperty(id, kAudioObjectPropertyName) else { return nil }
            return Device(id: id, uid: uid, name: name)
        }
    }

    /// Das gewählte Mikrofon – notfalls unter neuer UID wiedergefunden (anderer USB-Port oder Hub) –, sonst nil (Systemstandard).
    static func resolve(uid: String, name: String) -> Device? {
        guard !uid.isEmpty else { return nil }
        let all = inputs()
        guard let i = MicrophoneMatch.find(all.map { MicrophoneMatch.Candidate(uid: $0.uid, name: $0.name) }, uid: uid, name: name) else { return nil }
        if all[i].uid != uid { NSLog("Flüster: Mikrofon „%@“ unter neuer UID wiedergefunden (anderer USB-Port oder Hub)", all[i].name) }
        return all[i]
    }

    /// ID des Standard-Eingangs (0 = keiner).
    static var defaultInputID: AudioDeviceID {
        var addr = AudioObjectPropertyAddress(mSelector: kAudioHardwarePropertyDefaultInputDevice, mScope: kAudioObjectPropertyScopeGlobal,
                                              mElement: kAudioObjectPropertyElementMain)
        var id = AudioDeviceID(0)
        var size = UInt32(MemoryLayout<AudioDeviceID>.size)
        return AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &size, &id) == noErr ? id : 0
    }

    /// Wie das Gerät angeschlossen ist (eingebaut, Bluetooth, USB …).
    static func transport(_ id: AudioDeviceID) -> InputRoute.Transport {
        switch uint32Property(id, kAudioDevicePropertyTransportType) ?? 0 {
        case kAudioDeviceTransportTypeBuiltIn: return .builtIn
        case kAudioDeviceTransportTypeBluetooth, kAudioDeviceTransportTypeBluetoothLE: return .bluetooth
        case kAudioDeviceTransportTypeUSB: return .usb
        default: return .other
        }
    }

    /// Aktueller Standard-Eingang des Systems.
    static var defaultInput: Device? {
        var addr = AudioObjectPropertyAddress(mSelector: kAudioHardwarePropertyDefaultInputDevice, mScope: kAudioObjectPropertyScopeGlobal,
                                              mElement: kAudioObjectPropertyElementMain)
        var id = AudioDeviceID(0)
        var size = UInt32(MemoryLayout<AudioDeviceID>.size)
        guard AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &size, &id) == noErr, id != 0 else { return nil }
        return inputs().first { $0.id == id }
    }

    private static var monitoring = false

    /// Einmalig: bei An-/Abstecken und neuem Standard-Eingang `changed` senden, damit die Auswahl aktuell bleibt.
    private static func startMonitoring() {
        guard !monitoring else { return }
        monitoring = true
        for selector in [kAudioHardwarePropertyDevices, kAudioHardwarePropertyDefaultInputDevice] {
            var addr = AudioObjectPropertyAddress(mSelector: selector, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
            AudioObjectAddPropertyListenerBlock(AudioObjectID(kAudioObjectSystemObject), &addr, DispatchQueue.main) { _, _ in
                NotificationCenter.default.post(name: changed, object: nil)
            }
        }
    }

    private static func inputChannels(_ id: AudioObjectID) -> Int {
        var addr = AudioObjectPropertyAddress(mSelector: kAudioDevicePropertyStreamConfiguration, mScope: kAudioDevicePropertyScopeInput,
                                              mElement: kAudioObjectPropertyElementMain)
        var size: UInt32 = 0
        guard AudioObjectGetPropertyDataSize(id, &addr, 0, nil, &size) == noErr, size > 0 else { return 0 }
        let raw = UnsafeMutableRawPointer.allocate(byteCount: Int(size), alignment: MemoryLayout<AudioBufferList>.alignment)
        defer { raw.deallocate() }
        guard AudioObjectGetPropertyData(id, &addr, 0, nil, &size, raw) == noErr else { return 0 }
        let list = UnsafeMutableAudioBufferListPointer(raw.assumingMemoryBound(to: AudioBufferList.self))
        return list.reduce(0) { $0 + Int($1.mNumberChannels) }
    }

    private static func uint32Property(_ id: AudioObjectID, _ selector: AudioObjectPropertySelector) -> UInt32? {
        var addr = AudioObjectPropertyAddress(mSelector: selector, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
        var value: UInt32 = 0
        var size = UInt32(MemoryLayout<UInt32>.size)
        return AudioObjectGetPropertyData(id, &addr, 0, nil, &size, &value) == noErr ? value : nil
    }

    private static func stringProperty(_ id: AudioObjectID, _ selector: AudioObjectPropertySelector) -> String? {
        var addr = AudioObjectPropertyAddress(mSelector: selector, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
        var value: Unmanaged<CFString>?
        var size = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
        let err = withUnsafeMutablePointer(to: &value) { ptr in
            AudioObjectGetPropertyData(id, &addr, 0, nil, &size, ptr)
        }
        guard err == noErr, let v = value else { return nil }
        return v.takeRetainedValue() as String
    }
}

/// AVAudioPCMBuffer aus Samples bauen und ins gewünschte Format wandeln.
enum AudioBuffers {
    /// Audiodatei (AIFF, WAV, M4A …) als 16 kHz mono Float laden.
    static func loadFile(_ url: URL, sampleRate: Double = AudioRecorder.sampleRate) throws -> [Float] {
        let file = try AVAudioFile(forReading: url)
        let format = file.processingFormat
        guard let buf = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(file.length)) else {
            throw FluesterError("Datei zu groß")
        }
        try file.read(into: buf)
        guard let target = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: sampleRate, channels: 1, interleaved: false),
              let conv = AVAudioConverter(from: format, to: target),
              let out = AVAudioPCMBuffer(pcmFormat: target, frameCapacity: AVAudioFrameCount(Double(buf.frameLength) * sampleRate / format.sampleRate + 4096)) else {
            throw FluesterError("Audioformat nicht wandelbar")
        }
        let fed = Flag()
        var error: NSError?
        let status = conv.convert(to: out, error: &error) { _, inputStatus in
            if fed.value {
                inputStatus.pointee = .endOfStream
                return nil
            }
            fed.value = true
            inputStatus.pointee = .haveData
            return buf
        }
        if status == .error { throw FluesterError(error?.localizedDescription ?? "Audio-Wandlung fehlgeschlagen") }
        guard let data = out.floatChannelData else { return [] }
        return Array(UnsafeBufferPointer(start: data[0], count: Int(out.frameLength)))
    }

    static func make(samples: [Float], sampleRate: Double, to target: AVAudioFormat?) throws -> AVAudioPCMBuffer {
        guard !samples.isEmpty,
              let src = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: sampleRate, channels: 1, interleaved: false),
              let buf = AVAudioPCMBuffer(pcmFormat: src, frameCapacity: AVAudioFrameCount(samples.count)),
              let dst = buf.floatChannelData else {
            throw FluesterError("Leere Aufnahme")
        }
        buf.frameLength = AVAudioFrameCount(samples.count)
        samples.withUnsafeBufferPointer { p in
            dst[0].update(from: p.baseAddress!, count: samples.count)
        }
        guard let target = target, !target.isEqual(src) else { return buf }
        guard let conv = AVAudioConverter(from: src, to: target) else { throw FluesterError("Audioformat nicht wandelbar") }
        let capacity = AVAudioFrameCount(Double(samples.count) * target.sampleRate / sampleRate + 4096)
        guard let out = AVAudioPCMBuffer(pcmFormat: target, frameCapacity: capacity) else { throw FluesterError("Kein Speicher für Audio") }
        let fed = Flag()
        var error: NSError?
        let status = conv.convert(to: out, error: &error) { _, inputStatus in
            if fed.value {
                inputStatus.pointee = .endOfStream
                return nil
            }
            fed.value = true
            inputStatus.pointee = .haveData
            return buf
        }
        if status == .error { throw FluesterError(error?.localizedDescription ?? "Audio-Wandlung fehlgeschlagen") }
        return out
    }
}
