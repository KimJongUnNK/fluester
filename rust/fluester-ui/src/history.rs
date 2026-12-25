//! Verlauf: history.json der Diktier-App lesen, Einträge löschen, Statistik.
//! Swift und C# schreiben dasselbe Format (camelCase, Datum ISO 8601); nur die App-Kennung heißt `bundleID`
//! (Mac) bzw. `appId`. Gelöscht wird auf dem aktuellen Dateistand, damit ein gerade hinzugekommenes Diktat bleibt.

use crate::store::write_atomic;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    /// ISO 8601 wie gespeichert, z. B. „2026-12-24T10:15:00+01:00“
    pub date: String,
    pub text: String,
    pub raw: String,
    pub app: String,
    pub seconds: f64,
    pub command: bool,
}

impl Item {
    fn from(v: &Value) -> Option<Item> {
        let o = v.as_object()?;
        let s = |k: &str| o.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        Some(Item {
            id: s("id"),
            date: s("date"),
            text: s("text"),
            raw: s("raw"),
            app: s("appName"),
            seconds: o.get("seconds").and_then(Value::as_f64).unwrap_or(0.0),
            command: o.get("isCommand").and_then(Value::as_bool).unwrap_or(false),
        })
    }

    /// „24.12. 10:15“ aus dem ISO-Datum. Die Mac-App speichert UTC („…Z“) – das in Ortszeit umrechnen.
    pub fn when(&self) -> String {
        let d = &self.date;
        if d.ends_with('Z')
            && let Ok(t) = chrono::DateTime::parse_from_rfc3339(d)
        {
            return t.with_timezone(&chrono::Local).format("%d.%m. %H:%M").to_string();
        }
        if d.len() >= 16 && d.as_bytes()[10] == b'T' {
            format!("{}.{}. {}", &d[8..10], &d[5..7], &d[11..16])
        } else {
            d.clone()
        }
    }

    /// Tag „JJJJ-MM-TT“ (wie gespeichert).
    #[cfg(test)]
    pub fn day(&self) -> &str {
        self.date.get(..10).unwrap_or("")
    }

    /// Kalendertag in Ortszeit (Datum mit Zeitzone oder „Z“ wird umgerechnet, ohne Angabe gilt es als Ortszeit).
    pub fn local_day(&self) -> Option<chrono::NaiveDate> {
        use chrono::{DateTime, Local, NaiveDateTime};
        if let Ok(dt) = DateTime::parse_from_rfc3339(&self.date) {
            return Some(dt.with_timezone(&Local).date_naive());
        }
        NaiveDateTime::parse_from_str(self.date.get(..19)?, "%Y-%m-%dT%H:%M:%S").ok().map(|d| d.date())
    }

    pub fn words(&self) -> usize {
        word_count(&self.text)
    }
}

/// Wörter wie in den Apps: nur Teile mit mindestens einem Buchstaben oder einer Ziffer.
pub fn word_count(text: &str) -> usize {
    text.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count()
}

#[derive(Default, Debug, PartialEq)]
pub struct Summary {
    pub words: usize,
    pub today_words: usize,
    pub dictations: usize,
    pub wpm: usize,
    pub minutes_saved: usize,
    pub streak_days: usize,
}

/// Wie `Stats.Summary` in den Apps: nur Diktate (keine Befehle), WPM ab 5 s Sprechzeit, gesparte Zeit gegenüber
/// Tippen mit 40 WPM, Tage in Folge bis heute.
pub fn summary(items: &[Item], today: chrono::NaiveDate) -> Summary {
    let dictations: Vec<&Item> = items.iter().filter(|i| !i.command).collect();
    let words: usize = dictations.iter().map(|i| i.words()).sum();
    let secs: f64 = dictations.iter().map(|i| i.seconds).sum();
    let wpm = if secs > 5.0 { (words as f64 / (secs / 60.0)).round() as usize } else { 0 };
    let saved = (words as f64 / 40.0 - secs / 60.0).round().max(0.0) as usize;
    let days: std::collections::HashSet<chrono::NaiveDate> = dictations.iter().filter_map(|i| i.local_day()).collect();
    let today_words = dictations.iter().filter(|i| i.local_day() == Some(today)).map(|i| i.words()).sum();
    let mut streak = 0;
    let mut d = today;
    while days.contains(&d) {
        streak += 1;
        d = d.pred_opt().unwrap_or(d);
        if streak > 3660 {
            break;
        }
    }
    Summary { words, today_words, dictations: dictations.len(), wpm, minutes_saved: saved, streak_days: streak }
}

pub struct History {
    path: PathBuf,
    seen: Option<SystemTime>,
    pub items: Vec<Item>,
    pub problem: Option<String>,
}

impl History {
    pub fn open(path: PathBuf) -> History {
        let mut h = History { path, seen: None, items: Vec::new(), problem: None };
        h.reload();
        h
    }

    fn read(path: &Path) -> Result<Vec<Value>, String> {
        match std::fs::read_to_string(path) {
            Ok(t) if t.trim().is_empty() => Ok(Vec::new()),
            Ok(t) => match serde_json::from_str::<Value>(&t) {
                Ok(Value::Array(a)) => Ok(a),
                _ => Err("Verlauf nicht lesbar".into()),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn reload(&mut self) {
        self.seen = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        match Self::read(&self.path) {
            Ok(a) => {
                self.items = a.iter().filter_map(Item::from).collect();
                self.problem = None;
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// Neu laden, wenn die App inzwischen ein Diktat hinzugefügt hat.
    pub fn tick(&mut self) {
        let now = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        if now.is_some() && now != self.seen {
            self.reload();
        }
    }

    fn rewrite(&mut self, keep: impl Fn(&Value) -> bool) {
        let result = Self::read(&self.path).and_then(|all| {
            let kept: Vec<Value> = all.into_iter().filter(|v| keep(v)).collect();
            write_atomic(&self.path, &serde_json::to_vec_pretty(&kept).unwrap_or_default()).map_err(|e| e.to_string())
        });
        self.reload();
        // Erst nach dem Neuladen melden – das setzt `problem` zurück
        if let Err(e) = result {
            self.problem = Some(format!("Löschen fehlgeschlagen: {e}"));
        }
    }

    pub fn delete(&mut self, id: &str) {
        let id = id.to_lowercase();
        self.rewrite(|v| v.get("id").and_then(Value::as_str).map(str::to_lowercase).as_deref() != Some(id.as_str()));
    }

    pub fn clear(&mut self) {
        self.rewrite(|_| false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC: &str = r#"[{"id":"0B6A0C5E-1111-4C33-9A3B-000000000001","date":"2026-12-24T09:15:02Z","raw":"hallo","text":"Hallo Welt.","appName":"Mail","bundleID":"com.apple.mail","seconds":3.0,"isCommand":false,"engine":"Apple"}]"#;
    const WIN: &str = r#"[{"id":"0b6a0c5e-1111-4c33-9a3b-000000000002","date":"2026-12-23T18:01:00.1234567+01:00","raw":"x","text":"Ein, zwei – drei 4","appName":"Outlook","appId":"outlook","seconds":6,"isCommand":true,"engine":"Whisper"}]"#;

    #[test]
    fn reads_both_formats() {
        let mac: Vec<Item> = serde_json::from_str::<Value>(MAC).unwrap().as_array().unwrap().iter().filter_map(Item::from).collect();
        assert_eq!(mac[0].app, "Mail");
        // UTC in der Datei, Ortszeit in der Anzeige
        let local = chrono::DateTime::parse_from_rfc3339("2026-12-24T09:15:02Z").unwrap().with_timezone(&chrono::Local);
        assert_eq!(mac[0].when(), local.format("%d.%m. %H:%M").to_string());
        assert_eq!(mac[0].day(), "2026-12-24");
        let win: Vec<Item> = serde_json::from_str::<Value>(WIN).unwrap().as_array().unwrap().iter().filter_map(Item::from).collect();
        assert!(win[0].command);
        assert_eq!(win[0].words(), 4);
        assert_eq!(win[0].when(), "23.12. 18:01");
    }

    fn item(date: &str, text: &str, seconds: f64, command: bool) -> Item {
        Item { id: "x".into(), date: date.into(), text: text.into(), raw: "".into(), app: "".into(), seconds, command }
    }

    #[test]
    fn summary_counts_like_the_apps() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        let items = vec![
            item("2026-12-24T10:00:00", "eins zwei drei vier", 3.0, false),
            item("2026-12-23T10:00:00", "fünf sechs", 3.0, false),
            item("2026-12-24T11:00:00", "mach das förmlicher", 2.0, true), // Befehl zählt nicht
            item("2026-12-20T10:00:00", "alt", 0.0, false),
        ];
        let s = summary(&items, today);
        assert_eq!(s.words, 7);
        assert_eq!(s.today_words, 4);
        assert_eq!(s.dictations, 3);
        assert_eq!(s.wpm, 70);
        assert_eq!(s.streak_days, 2);
        assert_eq!(summary(&[], today), Summary::default());
        // Unter 5 s Sprechzeit keine WPM
        assert_eq!(summary(&[item("2026-12-24T10:00:00", "a b", 2.0, false)], today).wpm, 0);
    }

    #[test]
    fn delete_keeps_entries_added_meanwhile() {
        let dir = std::env::temp_dir().join(format!("fluester-ui-hist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("history.json");
        std::fs::write(&p, MAC).unwrap();
        let mut h = History::open(p.clone());
        // App fügt währenddessen ein Diktat hinzu
        let mut both: Vec<Value> = serde_json::from_str(WIN).unwrap();
        both.extend(serde_json::from_str::<Vec<Value>>(MAC).unwrap());
        std::fs::write(&p, serde_json::to_string(&both).unwrap()).unwrap();
        h.delete("0b6a0c5e-1111-4c33-9a3b-000000000001");
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.items[0].app, "Outlook");
        h.clear();
        assert!(h.items.is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn failed_delete_is_reported() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("fluester-ui-hist-sperre-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("history.json");
        std::fs::write(&p, MAC).unwrap();
        let mut h = History::open(p.clone());
        // Lesen erlaubt, Ersetzen nicht
        let f = std::fs::OpenOptions::new().read(true).share_mode(1).open(&p).unwrap();
        h.clear();
        assert_eq!(h.items.len(), 1);
        assert!(h.problem.as_deref().is_some_and(|e| e.starts_with("Löschen fehlgeschlagen")), "{:?}", h.problem);
        drop(f);
        h.clear();
        assert_eq!((h.items.len(), h.problem.clone()), (0, None));
    }
}
