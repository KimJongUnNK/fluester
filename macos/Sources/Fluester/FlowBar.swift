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
    @Published var levels: [Float] = Array(repeating: 0, count: 30)
    @Published var seconds: Int = 0
    /// Name der Diktat-Taste für die Hinweise („Fn“, „⌥ rechts“, eigene Taste …)
    @Published var keyName = "Fn"
    /// Mikrofon öffnet noch (AirPods schalten um) – statt Wellenform „Mikro startet …“
    @Published var micWarming = false

    /// ■ auf der Leiste: Aufnahme beenden und Text einfügen.
    var onStop: (() -> Void)?
    /// ✕ auf der Leiste: Aufnahme bzw. Verarbeitung verwerfen.
    var onCancel: (() -> Void)?

    func push(_ level: Float) {
        var l = levels
        l.removeFirst()
        // etwas glätten, damit es nicht flackert
        let prev = l.last ?? 0
        l.append(max(level, prev * 0.6))
        levels = l
    }

    func resetLevels() { levels = Array(repeating: 0, count: 30) }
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
        .font(.system(size: 13, weight: .medium, design: .rounded))
        .padding(.leading, 14)
        .padding(.trailing, hasButtons ? 6 : 14)
        .frame(height: 40)
        .background(
            ZStack {
                Capsule(style: .continuous).fill(.ultraThinMaterial)
                Capsule(style: .continuous).fill(Color.black.opacity(0.72))
                Capsule(style: .continuous)
                    .strokeBorder(LinearGradient(colors: [Color.white.opacity(0.22), Color.white.opacity(0.05)],
                                                 startPoint: .top, endPoint: .bottom), lineWidth: 0.75)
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
        case .listening(let handsFree, let command):
            if command {
                Image(systemName: "sparkles").font(.system(size: 12, weight: .semibold)).foregroundStyle(BarStyle.accentLight)
            } else if handsFree {
                Image(systemName: "lock.fill").font(.system(size: 11, weight: .semibold)).foregroundStyle(BarStyle.text)
            } else {
                RecordDot(active: !model.micWarming)
            }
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
            HStack(spacing: 10) {
                Waveform(levels: model.levels, tint: command ? BarStyle.accentLight : .white)
                Text(label(handsFree: handsFree, command: command))
                    .foregroundStyle(BarStyle.dim)
                    .monospacedDigit()
                    .help(handsFree ? "\(model.keyName) tippen beendet" : "")
            }
        case .processing(let command):
            Text(command ? "Führt aus …" : "Schreibt …").foregroundStyle(BarStyle.text)
        case .done(let msg):
            Text(msg).foregroundStyle(BarStyle.text)
        case .error(let msg):
            Text(msg).foregroundStyle(BarStyle.text).lineLimit(2).frame(maxWidth: 420, alignment: .leading)
        }
    }

    private func label(handsFree: Bool, command: Bool) -> String {
        let t = String(format: "%d:%02d", model.seconds / 60, model.seconds % 60)
        if command { return "Befehl · \(t)" }
        if handsFree { return "Freihändig · \(t)" }
        return t
    }
}

/// Roter Aufnahme-Punkt, der sanft pulsiert, sobald das Mikrofon wirklich hört.
struct RecordDot: View {
    let active: Bool
    @State private var pulse = false

    var body: some View {
        ZStack {
            Circle().fill(BarStyle.record.opacity(active ? 0.35 : 0)).frame(width: 14, height: 14)
                .scaleEffect(pulse ? 1.0 : 0.55)
                .opacity(pulse ? 0 : 1)
            Circle().fill(active ? BarStyle.record : BarStyle.dim).frame(width: 8, height: 8)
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
                .font(.system(size: prominent ? 9 : 10, weight: .bold))
                .foregroundStyle(.white)
                .frame(width: 28, height: 28)
                .background(Circle().fill(prominent ? AnyShapeStyle(BarStyle.record.opacity(hover ? 1 : 0.85))
                                                    : AnyShapeStyle(Color.white.opacity(hover ? 0.24 : 0.12))))
                .contentShape(Circle())
                .scaleEffect(hover ? 1.06 : 1)
                .animation(.easeOut(duration: 0.12), value: hover)
        }
        .buttonStyle(.plain)
        .help(help)
        .onHover { hover = $0 }
    }
}

/// Live-Wellenform aus den letzten Pegeln: symmetrische, abgerundete Balken, die zur Mitte hin wachsen.
struct Waveform: View {
    let levels: [Float]
    var tint: Color = .white

    var body: some View {
        HStack(alignment: .center, spacing: 2) {
            ForEach(Array(levels.suffix(24).enumerated()), id: \.offset) { _, l in
                let v = CGFloat(min(1, max(0, l)))
                Capsule()
                    .fill(tint.opacity(0.45 + Double(v) * 0.55))
                    .frame(width: 2.5, height: 3 + pow(v, 0.8) * 19)
            }
        }
        .frame(height: 22)
        .animation(.easeOut(duration: 0.09), value: levels)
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
        switch phase {
        case .listening, .processing: panel.ignoresMouseEvents = false
        default: panel.ignoresMouseEvents = true
        }
        show()
        if let delay = autoHide {
            let work = DispatchWorkItem { [weak self] in
                MainActor.assumeIsolated {
                    guard let self = self else { return }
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
