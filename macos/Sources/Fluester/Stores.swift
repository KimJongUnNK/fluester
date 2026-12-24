import Foundation
import Combine
import FluesterCore

/// Einstellungen als ObservableObject für SwiftUI, gespeichert in `settings.json` im Support-Ordner – dieselbe Datei
/// liest und schreibt die Oberfläche (fluester-ui). Änderungen von dort kommen über die Dateibeobachtung sofort an.
/// Früher lagen die Einstellungen in den UserDefaults; die werden beim ersten Start einmal übernommen.
final class SettingsStore: ObservableObject {
    static let shared = SettingsStore()

    static var fileURL: URL { AppPaths.support.appendingPathComponent("settings.json") }

    @Published var s: Settings {
        didSet { if s != oldValue && !applyingExternal { save() } }
    }

    /// Gerade wird ein Stand aus der Datei übernommen – nicht gleich zurückschreiben.
    private var applyingExternal = false
    /// Änderungszeit und Größe der Datei nach dem letzten eigenen Lesen/Schreiben.
    private var seen: (date: Date, size: Int)?
    private var watcher: Timer?

    private init() {
        let url = Self.fileURL
        let file = try? Data(contentsOf: url)
        let legacy = UserDefaults.standard.data(forKey: SettingsFile.legacyDefaultsKey)
        switch SettingsFile.load(file: file, legacy: legacy) {
        case .file(let loaded):
            s = loaded
        case .migrated(let loaded):
            s = loaded
            NSLog("Flüster: Einstellungen aus den UserDefaults nach %@ übernommen", url.path)
        case .fresh:
            if legacy != nil {
                // Alte Einstellungen nicht lesbar: sichern, bevor Standardwerte darüber gespeichert werden
                UserDefaults.standard.set(legacy, forKey: SettingsFile.legacyDefaultsKey + ".kaputt")
                NSLog("Flüster: alte Einstellungen nicht lesbar – gesichert unter %@", SettingsFile.legacyDefaultsKey + ".kaputt")
            }
            s = Settings()
        case .broken:
            // Kaputte Datei sichern, bevor das nächste Speichern Wörterbuch und Textbausteine mit Standardwerten überschreibt
            let backup = url.deletingLastPathComponent().appendingPathComponent("settings.json.kaputt-\(Int(Date().timeIntervalSince1970))")
            try? file?.write(to: backup)
            NSLog("Flüster: Einstellungen nicht lesbar – gesichert als %@", backup.lastPathComponent)
            s = Settings()
        }
        if file == nil || SettingsFile.decode(file ?? Data()) == nil { save() }
        seen = Self.stamp()
        startWatching()
    }

    func save() {
        let url = Self.fileURL
        do {
            let data = try SettingsFile.merged(existing: try? Data(contentsOf: url), settings: s)
            try data.write(to: url, options: [.atomic])
            seen = Self.stamp()
        } catch {
            NSLog("Flüster: Einstellungen nicht gespeichert – %@", error.localizedDescription)
        }
    }

    /// Datei neu lesen (Oberfläche hat gespeichert oder `reload-settings` kam). Kaputte oder halbe Datei: alten Stand behalten.
    func reloadFromDisk() {
        let url = Self.fileURL
        seen = Self.stamp()
        guard let data = try? Data(contentsOf: url), let loaded = SettingsFile.decode(data) else { return }
        guard loaded != s else { return }
        applyingExternal = true
        s = loaded
        applyingExternal = false
    }

    /// Alle 0,5 s Änderungszeit und Größe vergleichen – billig, und klappt auch, wenn die Datei per Umbenennen ersetzt wird
    /// (dann würde eine Dateiquelle auf die alte Datei schauen).
    private func startWatching() {
        let t = Timer(timeInterval: 0.5, repeats: true) { [weak self] _ in
            guard let self else { return }
            let now = SettingsStore.stamp()
            guard let now, now.date != self.seen?.date || now.size != self.seen?.size else { return }
            self.reloadFromDisk()
        }
        t.tolerance = 0.2
        RunLoop.main.add(t, forMode: .common)
        watcher = t
    }

    private static func stamp() -> (date: Date, size: Int)? {
        guard let a = try? FileManager.default.attributesOfItem(atPath: fileURL.path),
              let d = a[.modificationDate] as? Date else { return nil }
        return (d, (a[.size] as? NSNumber)?.intValue ?? 0)
    }

    /// Schlüssel für die aktuelle Erkennung/Bereinigung
    var transcriptionKey: String? { Keychain.apiKey(for: s.cloudTranscription.providerID) }
    var chatKey: String? { Keychain.apiKey(for: s.cloudChat.providerID) }
}

/// Verlauf der Diktate (JSON-Datei, lokal).
final class HistoryStore: ObservableObject {
    @Published private(set) var items: [HistoryItem] = []
    private let url = AppPaths.support.appendingPathComponent("history.json")
    private let maxItems = 2000
    /// Änderungszeit der Datei beim letzten Lesen/Schreiben – die Oberfläche (fluester-ui) löscht auch Einträge.
    private var seenDate: Date?

    init() { load() }

    /// Neu lesen, wenn die Datei inzwischen von außen geändert wurde (vor jeder Änderung, sonst kämen dort
    /// gelöschte Einträge mit dem nächsten Speichern zurück).
    func refresh() {
        let date = (try? FileManager.default.attributesOfItem(atPath: url.path))?[.modificationDate] as? Date
        if date != seenDate { load() }
    }

    func add(_ item: HistoryItem) {
        refresh()
        items.insert(item, at: 0)
        if items.count > maxItems { items.removeLast(items.count - maxItems) }
        save()
    }

    func delete(_ id: UUID) {
        refresh()
        items.removeAll { $0.id == id }
        save()
    }

    func clear() {
        items = []
        save()
    }

    var summary: StatsSummary { Stats.summary(items) }
    var last: HistoryItem? { items.first }

    private func load() {
        seenDate = (try? FileManager.default.attributesOfItem(atPath: url.path))?[.modificationDate] as? Date
        guard let data = try? Data(contentsOf: url) else { items = []; return }
        let dec = JSONDecoder()
        dec.dateDecodingStrategy = .iso8601
        do {
            items = try dec.decode([HistoryItem].self, from: data)
        } catch {
            // Nicht lesbar: sichern, bevor das nächste Diktat den Verlauf überschreibt
            let backup = url.deletingLastPathComponent().appendingPathComponent("history.json.kaputt-\(Int(Date().timeIntervalSince1970))")
            try? data.write(to: backup)
            NSLog("Flüster: Verlauf nicht lesbar – gesichert als %@", backup.lastPathComponent)
            items = []
        }
    }

    private func save() {
        let enc = JSONEncoder()
        enc.dateEncodingStrategy = .iso8601
        guard let data = try? enc.encode(items) else { return }
        try? data.write(to: url, options: [.atomic])
        seenDate = (try? FileManager.default.attributesOfItem(atPath: url.path))?[.modificationDate] as? Date
    }
}
