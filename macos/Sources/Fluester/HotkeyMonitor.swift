import AppKit
import Carbon.HIToolbox
import FluesterCore

/// Globale Diktat-Taste über einen CGEventTap (braucht Bedienungshilfen-Freigabe).
/// Meldet Drücken/Loslassen der gewählten Taste, Esc und andere Tasten während des Haltens.
///
/// Der Tap läuft auf einem eigenen Thread mit eigener Run-Loop: Hängt der Main-Thread kurz (Fenster zeichnen, Text
/// einfügen, Mikrofon öffnen), kommen Tastendrücke trotzdem sofort an – und macOS schaltet den Tap nicht wegen
/// Zeitüberschreitung ab (dann gingen Drücken/Loslassen verloren). Die Rückmeldungen gehen mit dem genauen Zeitpunkt
/// des Tastendrucks asynchron an den Main-Thread, damit Halten/Doppeltipp richtig erkannt werden.
final class HotkeyMonitor {
    private let lock = NSLock()
    private var _choice: HotkeyChoice = .fn
    private var _customCode: Int = -1
    private var _suspended = false
    private var _swallowEscape = false

    var choice: HotkeyChoice {
        get { lock.lock(); defer { lock.unlock() }; return _choice }
        set { lock.lock(); _choice = newValue; lock.unlock() }
    }
    /// Tastencode der eigenen Taste (`.custom`), kVK_…
    var customCode: Int {
        get { lock.lock(); defer { lock.unlock() }; return _customCode }
        set { lock.lock(); _customCode = newValue; lock.unlock() }
    }
    /// Vorübergehend nichts auswerten (Einstellungen nehmen gerade eine neue Taste auf)
    var suspended: Bool {
        get { lock.lock(); defer { lock.unlock() }; return _suspended }
        set { lock.lock(); _suspended = newValue; lock.unlock() }
    }
    /// Esc schlucken und melden (läuft gerade eine Aufnahme/Verarbeitung). Setzt der Controller bei jedem Zustandswechsel.
    var swallowEscape: Bool {
        get { lock.lock(); defer { lock.unlock() }; return _swallowEscape }
        set { lock.lock(); _swallowEscape = newValue; lock.unlock() }
    }

    /// Taste gedrückt; Parameter: Command-Modus (⌃ gleichzeitig gehalten), Zeitpunkt (systemUptime)
    var onPress: ((Bool, TimeInterval) -> Void)?
    /// Taste losgelassen; Zeitpunkt (systemUptime)
    var onRelease: ((TimeInterval) -> Void)?
    /// ⌃ kam nach der Diktat-Taste dazu → Command Mode
    var onCommandModifier: (() -> Void)?
    var onOtherKey: (() -> Void)?
    /// Esc während Aufnahme/Verarbeitung (nur wenn `swallowEscape`)
    var onEscape: (() -> Void)?

    // Nur auf dem Tap-Thread
    private var tap: CFMachPort?
    private var isDown = false
    // Thread und Run-Loop des Taps
    private var thread: Thread?
    private var runLoop: CFRunLoop?

    var isRunning: Bool { lock.lock(); defer { lock.unlock() }; return running }
    private var running = false

    /// Tap anlegen (auf eigenem Thread). false = keine Bedienungshilfen-Freigabe.
    @discardableResult
    func start() -> Bool {
        stop()
        let ready = DispatchSemaphore(value: 0)
        var ok = false
        let t = Thread { [weak self] in
            guard let self else { ready.signal(); return }
            let mask = (1 << CGEventType.flagsChanged.rawValue) | (1 << CGEventType.keyDown.rawValue) | (1 << CGEventType.keyUp.rawValue)
            let callback: CGEventTapCallBack = { _, type, event, refcon in
                guard let refcon = refcon else { return Unmanaged.passUnretained(event) }
                let monitor = Unmanaged<HotkeyMonitor>.fromOpaque(refcon).takeUnretainedValue()
                return monitor.handle(type: type, event: event)
            }
            guard let tap = CGEvent.tapCreate(tap: .cgSessionEventTap, place: .headInsertEventTap, options: .defaultTap,
                                              eventsOfInterest: CGEventMask(mask), callback: callback,
                                              userInfo: Unmanaged.passUnretained(self).toOpaque()) else {
                ready.signal()
                return
            }
            self.tap = tap
            self.isDown = false
            let loop = CFRunLoopGetCurrent()
            let src = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, tap, 0)
            CFRunLoopAddSource(loop, src, .commonModes)
            CGEvent.tapEnable(tap: tap, enable: true)
            self.lock.lock(); self.runLoop = loop; self.running = true; self.lock.unlock()
            ok = true
            ready.signal()
            CFRunLoopRun()
            // Beendet: aufräumen
            CGEvent.tapEnable(tap: tap, enable: false)
            CFRunLoopRemoveSource(loop, src, .commonModes)
            CFMachPortInvalidate(tap)
            self.tap = nil
        }
        t.name = "Fluester.Taste"
        t.qualityOfService = .userInteractive
        t.start()
        ready.wait()
        if ok { thread = t }
        return ok
    }

    func stop() {
        lock.lock()
        let loop = runLoop
        runLoop = nil
        running = false
        lock.unlock()
        if let loop { CFRunLoopStop(loop) }
        thread = nil
    }

    /// Auf den Main-Thread – ohne den Tap-Thread warten zu lassen.
    private func main(_ work: @escaping () -> Void) { DispatchQueue.main.async(execute: work) }

    /// Zeitpunkt des Ereignisses in systemUptime-Sekunden (CGEvent-Zeitstempel sind Nanosekunden seit dem Start, im
    /// selben Takt wie systemUptime). Unplausible Werte → jetzt.
    private static func time(of event: CGEvent) -> TimeInterval {
        let now = ProcessInfo.processInfo.systemUptime
        let t = TimeInterval(event.timestamp) / 1_000_000_000
        return t > 0 && abs(now - t) < 5 ? t : now
    }

    private static func keyCode(_ choice: HotkeyChoice, _ customCode: Int) -> Int64 {
        switch choice {
        case .fn: return Int64(kVK_Function)
        case .rightOption: return Int64(kVK_RightOption)
        case .rightCommand: return Int64(kVK_RightCommand)
        case .rightControl: return Int64(kVK_RightControl)
        case .custom: return Int64(customCode)
        }
    }

    private static func flag(_ choice: HotkeyChoice, _ customCode: Int) -> CGEventFlags {
        switch choice {
        case .fn: return .maskSecondaryFn
        case .rightOption: return .maskAlternate
        case .rightCommand: return .maskCommand
        case .rightControl: return .maskControl
        case .custom:
            switch customCode {
            case kVK_Command, kVK_RightCommand: return .maskCommand
            case kVK_Option, kVK_RightOption: return .maskAlternate
            case kVK_Control, kVK_RightControl: return .maskControl
            case kVK_Function: return .maskSecondaryFn
            default: return []
            }
        }
    }

    private func handle(type: CGEventType, event: CGEvent) -> Unmanaged<CGEvent>? {
        lock.lock()
        let choice = _choice, customCode = _customCode, suspended = _suspended, swallowEscape = _swallowEscape
        lock.unlock()
        let plain = choice == .custom && customCode >= 0 && !HotkeyCapture.modifierCodes.contains(customCode)
        let keyCode = Self.keyCode(choice, customCode)
        let flag = Self.flag(choice, customCode)
        let controlIsHotkey = flag == .maskControl
        let commandFlag: CGEventFlags = controlIsHotkey ? .maskAlternate : .maskControl
        let commandKeyCodes: Set<Int64> = controlIsHotkey ? [Int64(kVK_Option), Int64(kVK_RightOption)] : [Int64(kVK_Control), Int64(kVK_RightControl)]

        if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
            if let tap = tap { CGEvent.tapEnable(tap: tap, enable: true) }
            // Solange der Tap aus war, kam kein Loslassen an – sonst liefe die Aufnahme weiter, bis man nochmal drückt
            let stillDown = plain
                ? CGEventSource.keyState(.combinedSessionState, key: CGKeyCode(max(0, customCode)))
                : CGEventSource.flagsState(.combinedSessionState).contains(flag)
            if isDown && !stillDown {
                isDown = false
                let now = ProcessInfo.processInfo.systemUptime
                main { [weak self] in self?.onRelease?(now) }
            }
            return Unmanaged.passUnretained(event)
        }
        if suspended { return Unmanaged.passUnretained(event) }
        let code = event.getIntegerValueField(.keyboardEventKeycode)
        let t = Self.time(of: event)
        if plain && code == keyCode && (type == .keyDown || type == .keyUp) {
            // Eigene normale Taste: Drücken/Loslassen auswerten und schlucken (auch die Wiederholungen beim Halten)
            if type == .keyDown && !isDown && event.getIntegerValueField(.keyboardEventAutorepeat) == 0 {
                isDown = true
                let cmd = event.flags.contains(commandFlag)
                main { [weak self] in self?.onPress?(cmd, t) }
            } else if type == .keyUp && isDown {
                isDown = false
                main { [weak self] in self?.onRelease?(t) }
            }
            return nil
        }
        if type == .flagsChanged {
            if !plain && code == keyCode {
                let down = event.flags.contains(flag)
                if down && !isDown {
                    isDown = true
                    let cmd = event.flags.contains(commandFlag)
                    main { [weak self] in self?.onPress?(cmd, t) }
                } else if !down && isDown {
                    isDown = false
                    main { [weak self] in self?.onRelease?(t) }
                }
            } else if isDown && commandKeyCodes.contains(code) && event.flags.contains(commandFlag) {
                main { [weak self] in self?.onCommandModifier?() }
            } else if isDown {
                // anderer Modifier (⌘, ⇧ …) während des Haltens: Diktat-Taste als Modifier benutzt
                if !event.flags.isDisjoint(with: [.maskCommand, .maskShift]) { main { [weak self] in self?.onOtherKey?() } }
            }
            return Unmanaged.passUnretained(event)
        }
        if type == .keyDown {
            if event.getIntegerValueField(.keyboardEventAutorepeat) != 0 { return Unmanaged.passUnretained(event) }
            if code == Int64(kVK_Escape) && swallowEscape {
                main { [weak self] in self?.onEscape?() }
                return nil
            }
            if isDown { main { [weak self] in self?.onOtherKey?() } }
        }
        return Unmanaged.passUnretained(event)
    }
}
