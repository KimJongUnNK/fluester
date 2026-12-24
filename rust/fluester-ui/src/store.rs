//! settings.json lesen und schreiben, ohne fremde Felder anzufassen.
//!
//! Die Diktier-Apps (Swift, C#) besitzen das Schema. Die UI liest das rohe JSON, ändert nur die Felder, die man in
//! ihr bedient, und schreibt alles andere unverändert zurück – auch Felder aus neueren App-Versionen.
//! Geschrieben wird atomar (temporäre Datei + Umbenennen), damit die App nie eine halbe Datei liest.
//! Ändert die App die Datei (z. B. Mikrofon umgesteckt), lädt die UI sie neu, solange man nichts ungespeichert hat.

use serde_json::{Map, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

pub struct Store {
    path: PathBuf,
    doc: Map<String, Value>,
    /// Änderungsdatum der Datei beim letzten Laden/Speichern – zum Erkennen von Änderungen durch die App.
    seen: Option<SystemTime>,
    /// Ungespeicherte Änderung: wird kurz gesammelt (Tippen in Feldern) und dann geschrieben.
    pending_since: Option<Instant>,
    /// Fehler beim Lesen oder Schreiben, für die Anzeige.
    pub problem: Option<String>,
    /// Zählt erfolgreiche Speichervorgänge – danach bekommt die App `reload-settings`.
    pub saves: u64,
}

/// So lange sammeln, bevor geschrieben wird – sonst schriebe jedes getippte Zeichen die Datei neu.
const SAVE_DELAY: Duration = Duration::from_millis(350);

impl Store {
    pub fn open(path: PathBuf) -> Store {
        let mut s = Store { path, doc: Map::new(), seen: None, pending_since: None, problem: None, saves: 0 };
        s.load();
        s
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn modified(&self) -> Option<SystemTime> {
        fs::metadata(&self.path).and_then(|m| m.modified()).ok()
    }

    fn load(&mut self) {
        self.seen = self.modified();
        match fs::read_to_string(&self.path) {
            Ok(text) if text.trim().is_empty() => self.doc = Map::new(),
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(Value::Object(m)) => {
                    self.doc = m;
                    self.problem = None;
                }
                // Kaputte Datei: nichts überschreiben, nur melden (die App sichert sie selbst als .kaputt-…)
                _ => self.problem = Some(format!("{} ist nicht lesbar – Änderungen werden nicht gespeichert", self.path.display())),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => self.doc = Map::new(),
            Err(e) => self.problem = Some(format!("{}: {e}", self.path.display())),
        }
    }

    /// Jedes Bild aufrufen: speichert gesammelte Änderungen und lädt neu, wenn die App die Datei geändert hat.
    /// Liefert true, wenn neu geladen wurde.
    pub fn tick(&mut self) -> bool {
        if let Some(t) = self.pending_since {
            if t.elapsed() >= SAVE_DELAY {
                self.save_now();
            }
            return false;
        }
        let now = self.modified();
        if now.is_some() && now != self.seen {
            self.load();
            return true;
        }
        false
    }

    /// Sofort speichern (z. B. beim Schließen des Fensters).
    pub fn flush(&mut self) {
        if self.pending_since.is_some() {
            self.save_now();
        }
    }

    pub fn has_pending(&self) -> bool {
        self.pending_since.is_some()
    }

    fn save_now(&mut self) {
        self.pending_since = None;
        if self.problem.as_deref().is_some_and(|p| p.contains("nicht lesbar")) {
            return;
        }
        match write_atomic(&self.path, &serde_json::to_vec_pretty(&Value::Object(self.doc.clone())).unwrap_or_default()) {
            Ok(()) => {
                self.seen = self.modified();
                self.problem = None;
                self.saves += 1;
            }
            Err(e) => self.problem = Some(format!("Speichern fehlgeschlagen: {e}")),
        }
    }

    fn changed(&mut self) {
        if self.pending_since.is_none() {
            self.pending_since = Some(Instant::now());
        }
    }

    // ── Werte lesen

    pub fn raw(&self, key: &str) -> Option<&Value> {
        self.doc.get(key)
    }

    pub fn bool(&self, key: &str, default: bool) -> bool {
        self.doc.get(key).and_then(Value::as_bool).unwrap_or(default)
    }

    pub fn str(&self, key: &str, default: &str) -> String {
        self.doc.get(key).and_then(Value::as_str).unwrap_or(default).to_string()
    }

    pub fn int(&self, key: &str, default: i64) -> i64 {
        self.doc.get(key).and_then(Value::as_i64).unwrap_or(default)
    }

    /// Feld eines Unterobjekts, z. B. `cloudChat.model`.
    #[cfg(test)]
    pub fn nested_str(&self, obj: &str, key: &str, default: &str) -> String {
        self.doc.get(obj).and_then(|o| o.get(key)).and_then(Value::as_str).unwrap_or(default).to_string()
    }

    // ── Werte setzen (nur bei echter Änderung – sonst würde jedes Bild speichern)

    pub fn set(&mut self, key: &str, value: Value) {
        if self.doc.get(key) != Some(&value) {
            self.doc.insert(key.to_string(), value);
            self.changed();
        }
    }

    pub fn set_bool(&mut self, key: &str, v: bool) {
        self.set(key, Value::Bool(v));
    }

    pub fn set_str(&mut self, key: &str, v: &str) {
        self.set(key, Value::String(v.to_string()));
    }

    pub fn set_int(&mut self, key: &str, v: i64) {
        self.set(key, Value::from(v));
    }

    #[cfg(test)]
    pub fn set_nested_str(&mut self, obj: &str, key: &str, v: &str) {
        let entry = self.doc.entry(obj.to_string()).or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        let o = entry.as_object_mut().expect("eben angelegt");
        if o.get(key).and_then(Value::as_str) != Some(v) {
            o.insert(key.to_string(), Value::String(v.to_string()));
            self.changed();
        }
    }

    /// Liste (Wörterbuch, Textbausteine) als JSON-Werte.
    pub fn list(&self, key: &str) -> Vec<Value> {
        self.doc.get(key).and_then(Value::as_array).cloned().unwrap_or_default()
    }

    pub fn set_list(&mut self, key: &str, items: Vec<Value>) {
        self.set(key, Value::Array(items));
    }
}

/// Erst in eine temporäre Datei daneben, dann umbenennen – die App liest so nie eine halbe Datei.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.ui-tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fluester-ui-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("settings.json")
    }

    #[test]
    fn unknown_fields_survive_a_save() {
        let p = temp("unknown");
        fs::write(&p, r#"{ "hotkey": "capsLock", "zukunftsFeld": { "a": [1, 2] }, "sounds": true }"#).unwrap();
        let mut s = Store::open(p.clone());
        s.set_bool("sounds", false);
        s.flush();
        let v: Value = serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v["sounds"], Value::Bool(false));
        assert_eq!(v["hotkey"], "capsLock");
        assert_eq!(v["zukunftsFeld"]["a"][1], 2);
    }

    #[test]
    fn unchanged_values_do_not_mark_dirty() {
        let p = temp("dirty");
        fs::write(&p, r#"{ "sounds": true }"#).unwrap();
        let mut s = Store::open(p);
        s.set_bool("sounds", true);
        assert!(!s.has_pending());
        s.set_bool("sounds", false);
        assert!(s.has_pending());
    }

    #[test]
    fn broken_file_is_never_overwritten() {
        let p = temp("broken");
        fs::write(&p, "{ kaputt").unwrap();
        let mut s = Store::open(p.clone());
        assert!(s.problem.is_some());
        s.set_bool("sounds", false);
        s.flush();
        assert_eq!(fs::read_to_string(&p).unwrap(), "{ kaputt");
    }

    #[test]
    fn nested_values_and_missing_file() {
        let p = temp("nested");
        let mut s = Store::open(p.clone());
        assert_eq!(s.str("hotkey", "rightCtrl"), "rightCtrl");
        s.set_nested_str("cloudChat", "model", "claude-haiku-5-5");
        s.flush();
        let s2 = Store::open(p);
        assert_eq!(s2.nested_str("cloudChat", "model", ""), "claude-haiku-5-5");
    }

    #[test]
    fn reloads_when_the_app_writes() {
        let p = temp("reload");
        fs::write(&p, r#"{ "sounds": true }"#).unwrap();
        let mut s = Store::open(p.clone());
        std::thread::sleep(Duration::from_millis(20));
        // App schreibt (andere Zeit, damit die Änderung sicher erkannt wird)
        write_atomic(&p, br#"{ "sounds": false }"#).unwrap();
        let f = fs::File::options().write(true).open(&p).unwrap();
        f.set_modified(SystemTime::now() + Duration::from_secs(2)).unwrap();
        assert!(s.tick());
        assert!(!s.bool("sounds", true));
    }
}
