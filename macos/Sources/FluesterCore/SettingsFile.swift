import Foundation

/// Einstellungen als Datei `settings.json` – gemeinsam mit der Oberfläche (fluester-ui), die dieselbe Datei liest und
/// schreibt. Reine Logik ohne Dateizugriff, damit sie testbar ist.
public enum SettingsFile {
    /// Früherer Speicherort in den UserDefaults (bleibt nach der Übernahme als Sicherung stehen).
    public static let legacyDefaultsKey = "fluester.settings.v1"

    public enum Loaded: Equatable {
        /// Aus der Datei gelesen
        case file(Settings)
        /// Datei fehlt, aus den UserDefaults übernommen – sofort als Datei speichern
        case migrated(Settings)
        /// Weder Datei noch alte Einstellungen – Standardwerte
        case fresh
        /// Datei da, aber kein gültiges JSON – sichern, dann mit Standardwerten weiter
        case broken
    }

    /// Entscheidet, woher die Einstellungen kommen. `file` = Inhalt von settings.json (nil = fehlt),
    /// `legacy` = Daten aus den UserDefaults (nil = keine).
    public static func load(file: Data?, legacy: Data?) -> Loaded {
        if let file {
            if let s = decode(file) { return .file(s) }
            return .broken
        }
        if let legacy, let s = decode(legacy) { return .migrated(s) }
        return .fresh
    }

    /// Nur ein JSON-Objekt zählt; einzelne unlesbare Felder bekommen ihren Standardwert (siehe `Settings.init(from:)`).
    public static func decode(_ data: Data) -> Settings? {
        guard (try? JSONSerialization.jsonObject(with: data)) is [String: Any] else { return nil }
        return try? JSONDecoder().decode(Settings.self, from: data)
    }

    /// Neue Datei: die Einstellungen über den alten Inhalt legen. Felder, die diese Version nicht kennt (z. B. von einer
    /// neueren Oberfläche), bleiben erhalten. Ist der alte Inhalt kein JSON-Objekt, gilt nur das Neue.
    public static func merged(existing: Data?, settings: Settings) throws -> Data {
        let encoded = try JSONEncoder().encode(settings)
        guard let fresh = try JSONSerialization.jsonObject(with: encoded) as? [String: Any] else {
            throw CocoaError(.coderInvalidValue)
        }
        var out: [String: Any] = [:]
        if let existing, let old = (try? JSONSerialization.jsonObject(with: existing)) as? [String: Any] {
            out = old
        }
        for (k, v) in fresh { out[k] = v }
        return try JSONSerialization.data(withJSONObject: out, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])
    }
}
