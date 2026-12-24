import AppKit
import SwiftUI

/// Zustand der schwebenden Leiste unten am Bildschirm.
@MainActor
final class FlowBarModel: ObservableObject {
    enum Phase: Equatable {
        case idle
        case listening(handsFree: Bool, command: Bool)
        case processing(command: Bool)
        case done(String)
        case error(String)
    }

    @Published var phase: Phase = .idle
    /// Höhen der Pegelbalken in Punkt – 60-mal pro Sekunde aus dem Pegelverlauf berechnet (siehe `step`)
    @Published var bars: [CGFloat] = Array(repeating: CGFloat(FlowBarModel.minHeight), count: FlowBarModel.barCount)
    @Published var seconds: Int = 0
    /// Name der Diktat-Taste für die Hinweise („Fn“, „⌥ rechts“, eigene Taste …)
    @Published var keyName = "Fn"
    /// Mikrofon öffnet noch (AirPods schalten um) – statt Wellenform „Mikro startet …“
    @Published var micWarming = false

    /// ■ auf der Leiste: Aufnahme beenden und Text einfügen.
    var onStop: (() -> Void)?
    /// ✕ auf der Leiste: Aufnahme bzw. Verarbeitung verwerfen.
    var onCancel: (() -> Void)?

    nonisolated static let barCount = 20
    nonisolated static let minHeight: Double = 3
    nonisolated static let maxHeight: Double = 24

    /// Pegelverlauf (älteste … neueste), schon an das Mikrofon angepasst
    private var history: [Float] = Array(repeating: 0, count: 30)
    /// Angezeigte Werte 0…1 je Balken – gleiten weich zum Ziel, nichts springt
    private var shown: [Float] = Array(repeating: 0, count: FlowBarModel.barCount)
    private var meter = BarLevelMeter()
    private var ticker: Timer?
    private var lastFrame: TimeInterval = 0

    func push(_ level: Float) {
        history.removeFirst()
        history.append(meter.next(level))
    }

    func resetLevels() {
        history = Array(repeating: 0, count: history.count)
        shown = Array(repeating: 0, count: Self.barCount)
        meter.reset()
        bars = Array(repeating: CGFloat(Self.minHeight), count: Self.barCount)
    }

    /// Wellenform mit ~60 Bildern/s animieren (nur beim Zuhören).
    func startAnimating() {
        guard ticker == nil else { return }
        lastFrame = ProcessInfo.processInfo.systemUptime
        let timer = Timer(timeInterval: 1.0 / 60.0, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.step() }
        }
        RunLoop.main.add(timer, forMode: .common)
        ticker = timer
    }

    func stopAnimating() {
        ticker?.invalidate()
        ticker = nil
    }

    /// Ein Bild: der neueste Pegel in der Mitte, ältere wandern symmetrisch nach außen; Mitte höher gewichtet;
    /// in der Stille eine ruhig atmende Linie.
    private func step() {
        let now = ProcessInfo.processInfo.systemUptime
        let dt = min(0.1, max(0, now - lastFrame))
        lastFrame = now
        let k = Float(1 - exp(-dt * 16))
        let n = Self.barCount
        let mid = Double(n - 1) / 2
        let last = history.count - 1
        var out: [CGFloat] = []
        out.reserveCapacity(n)
        for i in 0..<n {
            let age = min(Int(abs(Double(i) - mid)), last)
            let a = history[last - age]
            let b = history[last - min(age + 1, last)]
            let target = min(1, max(0, 0.65 * a + 0.35 * b))
            shown[i] += (target - shown[i]) * k
            let d = abs(Double(i) - mid) / mid
            let envelope = 0.45 + 0.55 * cos(d * Double.pi / 2)
            let v = Double(min(1, max(0, shown[i])))
            let breath = 1.2 * (0.5 + 0.5 * sin(now * 2.4 - d * 3)) * (1 - v)
            out.append(CGFloat(Self.minHeight + breath + v * envelope * (Self.maxHeight - Self.minHeight)))
        }
        bars = out
    }
}

/// Macht aus dem Mikrofonpegel (0…1, logarithmisch) eine gut sichtbare Wellenform – wie `LevelMeter` in
/// Fluester.Core (Windows/Linux): passt sich an leise und laute Mikrofone an (Grundrauschen und Spitze werden laufend
/// geschätzt), damit normale Sprache die Leiste füllt und Stille flach bleibt.
struct BarLevelMeter {
    private var floor: Float = -1
    private var peak: Float = 0
    private var shown: Float = 0

    mutating func reset() {
        floor = -1
        peak = 0
        shown = 0
    }

    mutating func next(_ input: Float) -> Float {
        let raw = min(1, max(0, input))
        if floor < 0 {
            floor = raw
            peak = raw + 0.3
        }
        // Grundrauschen: fällt sofort, steigt langsam
        floor = raw < floor ? raw : floor + 0.0015
        // Spitze: steigt sofort, fällt langsam; mindestens 0,22 über dem Rauschen
        peak = raw > peak ? raw : peak - 0.003
        peak = max(peak, floor + 0.22)
        var v = min(1, max(0, (raw - floor - 0.04) / (peak - floor - 0.04)))
        v = pow(v, 0.75)
        // Schnell hoch, etwas weicher runter
        shown = v > shown ? v : shown * 0.55 + v * 0.45
        return shown
    }
}

/// Farben der Leiste – Violett aus dem App-Symbol, Rot für „nimmt auf“.
enum BarStyle {
    static let accent = Color(red: 0.49, green: 0.36, blue: 1.0)
    static let accentLight = Color(red: 0.72, green: 0.60, blue: 1.0)
    static let record = Color(red: 1.0, green: 0.30, blue: 0.27)
    static let good = Color(red: 0.20, green: 0.84, blue: 0.42)
    static let warn = Color(red: 1.0, green: 0.66, blue: 0.10)
    static let text = Color.white.opacity(0.92)
    static let dim = Color.white.opacity(0.55)
}

struct FlowBarView: View {
    @ObservedObject var model: FlowBarModel

    var body: some View {
        HStack(spacing: 10) {
            icon.frame(width: 16, height: 16)
            content
            buttons
        }
        .font(.system(size: 13, weight: .medium))
        .padding(.leading, 14)
        .padding(.trailing, hasButtons ? 6 : 14)
        .frame(height: 40)
        .background(
            ZStack {
                Capsule(style: .continuous).fill(.ultraThinMaterial)
                Capsule(style: .continuous).fill(Color.black.opacity(0.72))
                Capsule(style: .continuous).strokeBorder(Color.white.opacity(0.10), lineWidth: 1)
            }
            .shadow(color: .black.opacity(0.35), radius: 16, y: 8)
        )
        .environment(\.colorScheme, .dark)
        .fixedSize()
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .animation(.spring(response: 0.3, dampingFraction: 0.86), value: model.phase)
        .animation(.easeOut(duration: 0.2), value: model.micWarming)
    }

    private var hasButtons: Bool {
        switch model.phase {
        case .listening, .processing: return true
        default: return false
        }
    }

    private var isCommand: Bool {
        switch model.phase {
        case .listening(_, let c), .processing(let c): return c
        default: return false
        }
    }

    @ViewBuilder private var icon: some View {
        switch model.phase {
        case .idle:
            Image(systemName: "waveform").font(.system(size: 12, weight: .semibold)).foregroundStyle(BarStyle.dim)
        case .listening(_, let command):
            // Einzige Akzentfarbe der Leiste: rot = nimmt auf, violett = Command Mode
            RecordDot(active: !model.micWarming, color: command ? BarStyle.accentLight : BarStyle.record)
        case .processing(let command):
            ProcessingDots(tint: command ? BarStyle.accentLight : BarStyle.text)
        case .done:
            Image(systemName: "checkmark.circle.fill").font(.system(size: 14)).foregroundStyle(BarStyle.good)
        case .error:
            Image(systemName: "exclamationmark.circle.fill").font(.system(size: 14)).foregroundStyle(BarStyle.warn)
        }
    }

    /// Stopp und Abbrechen zum Anklicken – falls die Taste mal nicht reagiert.
    @ViewBuilder private var buttons: some View {
        switch model.phase {
        case .listening:
            HStack(spacing: 4) {
                BarButton(symbol: "stop.fill", help: "Stopp – Text einfügen", prominent: true) { model.onStop?() }
                BarButton(symbol: "xmark", help: "Abbrechen (Esc)") { model.onCancel?() }
            }
        case .processing:
            BarButton(symbol: "xmark", help: "Abbrechen (Esc)") { model.onCancel?() }
        default:
            EmptyView()
        }
    }

    @ViewBuilder private var content: some View {
        switch model.phase {
        case .idle:
            Text("\(model.keyName) halten zum Diktieren").foregroundStyle(BarStyle.dim)
        case .listening where model.micWarming:
            Text("Mikro startet …").foregroundStyle(BarStyle.dim)
        case .listening(let handsFree, let command):
            HStack(spacing: 12) {
                Waveform(heights: model.bars, tint: command ? BarStyle.accentLight : .white)
                HStack(spacing: 4) {
                    if handsFree {
                        Image(systemName: "lock.fill").font(.system(size: 9, weight: .semibold))
                    }
                    Text(label(command: command)).monospacedDigit()
                }
                .foregroundStyle(BarStyle.dim)
                .help(handsFree ? "Freihändig – \(model.keyName) tippen beendet" : "")
            }
        case .processing(let command):
            Text(command ? "Führt aus …" : "Schreibt …").foregroundStyle(BarStyle.text)
        case .done(let msg):
            Text(msg).foregroundStyle(BarStyle.text)
        case .error(let msg):
            Text(msg).foregroundStyle(BarStyle.text).lineLimit(2).frame(maxWidth: 420, alignment: .leading)
        }
    }

    private func label(command: Bool) -> String {
        let t = String(format: "%d:%02d", model.seconds / 60, model.seconds % 60)
        return command ? "Befehl · \(t)" : t
    }
}

/// Aufnahme-Punkt (rot, im Command Mode violett), der sanft pulsiert, sobald das Mikrofon wirklich hört.
struct RecordDot: View {
    let active: Bool
    var color: Color = BarStyle.record
    @State private var pulse = false

    var body: some View {
        ZStack {
            Circle().fill(color.opacity(active ? 0.28 : 0)).frame(width: 18, height: 18)
                .scaleEffect(pulse ? 1.0 : 0.45)
                .opacity(pulse ? 0 : 1)
            Circle().fill(active ? color : BarStyle.dim).frame(width: 8, height: 8)
        }
        .onAppear {
            withAnimation(.easeOut(duration: 1.1).repeatForever(autoreverses: false)) { pulse = true }
        }
    }
}

/// Drei hüpfende Punkte beim Schreiben.
struct ProcessingDots: View {
    var tint: Color = .white

    var body: some View {
        TimelineView(.animation) { context in
            let t = context.date.timeIntervalSinceReferenceDate
            HStack(spacing: 2.5) {
                ForEach(0..<3) { i in
                    let phase = sin(t * 7 - Double(i) * 0.9)
                    Circle()
                        .fill(tint.opacity(0.55 + 0.45 * max(0, phase)))
                        .frame(width: 4, height: 4)
                        .offset(y: -2.5 * max(0, phase))
                }
            }
        }
    }
}

/// Runder Knopf auf der Leiste (■ / ✕), unter der Maus heller.
struct BarButton: View {
    let symbol: String
    let help: String
    var prominent = false
    let action: () -> Void
    @State private var hover = false

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: prominent ? 8 : 9, weight: .bold))
                .foregroundStyle(Color.white.opacity(prominent ? 0.95 : 0.85))
                .frame(width: 26, height: 26)
                // Dezent: weiß 12 %, unter der Maus heller – nicht knallrot
                .background(Circle().fill(Color.white.opacity(hover ? 0.22 : 0.12)))
                .contentShape(Circle())
                .scaleEffect(hover ? 1.06 : 1)
                .animation(.easeOut(duration: 0.12), value: hover)
        }
        .buttonStyle(.plain)
        .help(help)
        .onHover { hover = $0 }
    }
}

/// Live-Wellenform: breite, runde Balken (Höhen berechnet `FlowBarModel.step`, 60-mal pro Sekunde).
struct Waveform: View {
    let heights: [CGFloat]
    var tint: Color = .white

    var body: some View {
        HStack(alignment: .center, spacing: 2.5) {
            ForEach(heights.indices, id: \.self) { i in
                Capsule(style: .continuous)
                    .fill(tint.opacity(0.9))
                    .frame(width: 3, height: heights[i])
            }
        }
        .frame(height: CGFloat(FlowBarModel.maxHeight))
    }
}

/// Nimmt den ersten Klick an, ohne dass das Fenster vorher aktiv sein muss (die Leiste wird nie aktiv).
final class FirstClickHostingView<Content: View>: NSHostingView<Content> {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}

/// Fenster für die Leiste: schwebt über allem und nimmt nie den Fokus (sonst landet der Text nicht in der App).
/// Klicks nimmt es nur an, solange ■/✕ zu sehen sind.
@MainActor
final class FlowBarController {
    let model = FlowBarModel()
    private let panel: NSPanel
    private var hideWork: DispatchWorkItem?
    var showWhenIdle = false { didSet { if model.phase == .idle { showWhenIdle ? show() : hide() } } }

    init() {
        panel = NSPanel(contentRect: NSRect(x: 0, y: 0, width: 520, height: 64),
                        styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.isFloatingPanel = true
        panel.level = .statusBar
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.ignoresMouseEvents = true
        panel.hidesOnDeactivate = false
        panel.isReleasedWhenClosed = false
        panel.becomesKeyOnlyIfNeeded = true
        let host = FirstClickHostingView(rootView: FlowBarView(model: model))
        host.frame = NSRect(x: 0, y: 0, width: 520, height: 64)
        panel.contentView = host
    }

    func set(_ phase: FlowBarModel.Phase, autoHide: Double? = nil) {
        hideWork?.cancel()
        let wasListening: Bool
        if case .listening = model.phase { wasListening = true } else { wasListening = false }
        model.phase = phase
        // Pegel nur bei einer neuen Aufnahme leeren, nicht beim Wechsel auf freihändig oder Command Mode
        if case .listening = phase, !wasListening { model.resetLevels() }
        if case .listening = phase { model.startAnimating() } else { model.stopAnimating() }
        switch phase {
        case .listening, .processing: panel.ignoresMouseEvents = false
        default: panel.ignoresMouseEvents = true
        }
        show()
        if let delay = autoHide {
            let work = DispatchWorkItem { [weak self] in
                MainActor.assumeIsolated {
                    guard let self = self else { return }
                    self.model.stopAnimating()
                    self.model.phase = .idle
                    self.panel.ignoresMouseEvents = true
                    if !self.showWhenIdle { self.hide() }
                }
            }
            hideWork = work
            DispatchQueue.main.asyncAfter(deadline: .now() + delay, execute: work)
        }
    }

    func idle() {
        hideWork?.cancel()
        model.stopAnimating()
        model.phase = .idle
        panel.ignoresMouseEvents = true
        if showWhenIdle { show() } else { hide() }
    }

    func show() {
        position()
        panel.orderFrontRegardless()
    }

    func hide() { panel.orderOut(nil) }

    private func position() {
        let mouse = NSEvent.mouseLocation
        let screen = NSScreen.screens.first { NSMouseInRect(mouse, $0.frame, false) } ?? NSScreen.main ?? NSScreen.screens.first
        guard let vf = screen?.visibleFrame else { return }
        panel.setFrameOrigin(NSPoint(x: vf.midX - panel.frame.width / 2, y: vf.minY + 14))
    }
}
