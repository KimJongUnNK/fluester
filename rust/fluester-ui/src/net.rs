//! Netz: Modelle eines Anbieters laden, Verbindung testen, Whisper-Modelle herunterladen.
//! Gleiches Verhalten wie OpenAICompatibleClient in den Apps (Bearer, bei Anthropic zusätzlich x-api-key,
//! keine eigene Temperatur bei Claude/GPT-5/o-Reihe). Alles läuft auf eigenen Threads – die Oberfläche hängt nie.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn agent(timeout: Duration) -> ureq::Agent {
    let config = ureq::Agent::config_builder();
    #[cfg(windows)]
    let config = config.tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build());
    config
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .user_agent("Fluester-UI")
        .build()
        .into()
}

fn is_anthropic(base: &str) -> bool {
    base.split("://").nth(1).and_then(|r| r.split('/').next()).is_some_and(|h| h.ends_with("anthropic.com"))
}

pub fn accepts_temperature(model: &str) -> bool {
    let m = model.trim().to_lowercase();
    let m = m.rsplit('/').next().unwrap_or(&m).to_string();
    !["claude", "gpt-5", "o1", "o3", "o4"].iter().any(|p| m.starts_with(p))
}

fn url(base: &str, path: &str) -> Result<String, String> {
    let b = base.trim().trim_end_matches('/');
    if !(b.starts_with("http://") || b.starts_with("https://")) {
        return Err(format!("Ungültige Server-Adresse: {base}"));
    }
    Ok(format!("{b}{path}"))
}

/// Fehlertext wie in den Apps.
pub fn describe(status: u16, body: &str) -> String {
    let detail = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| {
            // Gemini antwortet mit einer Liste: [{"error": …}]
            let v = v.get(0).cloned().unwrap_or(v);
            v.get("error")
                .and_then(|e| e.get("message").or(Some(e)))
                .and_then(Value::as_str)
                .or_else(|| v.get("message").and_then(Value::as_str))
                .map(str::to_string)
        })
        .unwrap_or_default();
    let d = |sep: &str| if detail.is_empty() { String::new() } else { format!("{sep}{detail}") };
    match status {
        401 | 403 => format!("API-Schlüssel ungültig oder fehlt{}", if detail.is_empty() { String::new() } else { format!(" ({detail})") }),
        404 => format!("Modell oder Adresse nicht gefunden{}", if detail.is_empty() { String::new() } else { format!(" ({detail})") }),
        413 => "Aufnahme zu groß für den Server".into(),
        429 => format!("Limit erreicht – kurz warten oder anderes Modell wählen{}", if detail.is_empty() { String::new() } else { format!(" ({detail})") }),
        _ => format!("Server-Fehler {status}{}", d(": ")),
    }
}

fn auth(req: ureq::RequestBuilder<ureq::typestate::WithoutBody>, base: &str, key: &str) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
    if key.is_empty() {
        return req;
    }
    let r = req.header("Authorization", &format!("Bearer {key}"));
    if is_anthropic(base) { r.header("x-api-key", key).header("anthropic-version", "2023-06-01") } else { r }
}

fn auth_body(req: ureq::RequestBuilder<ureq::typestate::WithBody>, base: &str, key: &str) -> ureq::RequestBuilder<ureq::typestate::WithBody> {
    if key.is_empty() {
        return req;
    }
    let r = req.header("Authorization", &format!("Bearer {key}"));
    if is_anthropic(base) { r.header("x-api-key", key).header("anthropic-version", "2023-06-01") } else { r }
}

fn read(resp: ureq::http::Response<ureq::Body>) -> Result<String, String> {
    let status = resp.status().as_u16();
    let body = resp.into_body().read_to_string().unwrap_or_default();
    if (200..300).contains(&status) { Ok(body) } else { Err(describe(status, &body)) }
}

fn net_err(e: ureq::Error) -> String {
    match e {
        ureq::Error::Timeout(_) => "Zeitüberschreitung".into(),
        other => format!("Server nicht erreichbar: {other}"),
    }
}

/// Modell-IDs aus /models, sortiert; „models/…“ (Gemini) ohne Präfix.
pub fn parse_models(body: &str) -> Result<Vec<String>, String> {
    let v: Value = serde_json::from_str(body).map_err(|_| "Unerwartete Antwort beim Laden der Modelle".to_string())?;
    let arr = v.get("data").or_else(|| v.get("models")).and_then(Value::as_array).ok_or("Unerwartete Antwort beim Laden der Modelle")?;
    let mut out: Vec<String> = arr
        .iter()
        .filter_map(|m| ["id", "name", "model"].iter().find_map(|k| m.get(*k).and_then(Value::as_str)))
        .map(|id| id.trim().trim_start_matches("models/").to_string())
        .filter(|id| !id.is_empty())
        .collect();
    out.sort_by_key(|s| s.to_lowercase());
    out.dedup();
    Ok(out)
}

pub fn list_models(base: &str, key: &str, transcription: bool) -> Result<Vec<String>, String> {
    let resp = auth(agent(Duration::from_secs(20)).get(&url(base, "/models")?), base, key).call().map_err(net_err)?;
    let all = parse_models(&read(resp)?)?;
    if !transcription {
        return Ok(all);
    }
    let speech: Vec<String> = all.iter().filter(|m| ["whisper", "transcribe", "voxtral"].iter().any(|k| m.to_lowercase().contains(k))).cloned().collect();
    Ok(if speech.is_empty() { all } else { speech })
}

/// Chat-Test: kurze Anfrage, Antwort muss lesbar sein.
pub fn test_chat(base: &str, key: &str, model: &str) -> Result<String, String> {
    match chat(base, key, model, accepts_temperature(model)) {
        // Modell kennt keine eigene Temperatur – ohne nochmal, wie die App
        Err(e) if e.to_lowercase().contains("temperature") => chat(base, key, model, false),
        r => r,
    }
}

fn chat(base: &str, key: &str, model: &str, temperature: bool) -> Result<String, String> {
    let mut body = json!({ "model": model, "messages": [{ "role": "system", "content": "Antworte nur mit: ok" }, { "role": "user", "content": "Test" }] });
    if temperature {
        body["temperature"] = json!(0.2);
    }
    if is_anthropic(base) {
        body["max_tokens"] = json!(64);
    }
    let req = auth_body(agent(Duration::from_secs(30)).post(&url(base, "/chat/completions")?), base, key).header("Content-Type", "application/json");
    let resp = req.send(body.to_string().as_bytes()).map_err(net_err)?;
    let text = read(resp)?;
    let v: Value = serde_json::from_str(&text).map_err(|_| "Unerwartete Antwort des Sprachmodells".to_string())?;
    v.pointer("/choices/0/message/content").and_then(Value::as_str).map(|_| "Verbindung steht".to_string()).ok_or("Unerwartete Antwort des Sprachmodells".into())
}

/// 16-kHz-WAV mit 1 s Stille.
fn silent_wav() -> Vec<u8> {
    let samples = 16_000u32;
    let data_len = samples * 2;
    let mut w = Vec::with_capacity(44 + data_len as usize);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data_len).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&16_000u32.to_le_bytes());
    w.extend_from_slice(&32_000u32.to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data_len.to_le_bytes());
    w.resize(44 + data_len as usize, 0);
    w
}

/// Erkennungs-Test: 1 s Stille an /audio/transcriptions.
pub fn test_transcription(base: &str, key: &str, model: &str) -> Result<String, String> {
    let boundary = format!("fluester-{}", uuid::Uuid::new_v4().simple());
    let mut body = Vec::new();
    let field = |body: &mut Vec<u8>, name: &str, value: &str| {
        body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes());
    };
    body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"diktat.wav\"\r\nContent-Type: audio/wav\r\n\r\n").as_bytes());
    body.extend_from_slice(&silent_wav());
    body.extend_from_slice(b"\r\n");
    field(&mut body, "model", model);
    field(&mut body, "response_format", "json");
    field(&mut body, "language", "de");
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    let req = auth_body(agent(Duration::from_secs(30)).post(&url(base, "/audio/transcriptions")?), base, key)
        .header("Content-Type", &format!("multipart/form-data; boundary={boundary}"));
    let text = read(req.send(&body[..]).map_err(net_err)?)?;
    if is_transcription(&text) { Ok("Verbindung steht".into()) } else { Err("Unerwartete Antwort der Spracherkennung".into()) }
}

/// Antwort einer Spracherkennung: JSON mit `text` oder reiner Text – keine Webseite (falsche Adresse, WLAN-Anmeldung).
fn is_transcription(body: &str) -> bool {
    let b = body.trim_start();
    if b.starts_with('{') {
        return serde_json::from_str::<Value>(b).is_ok_and(|v| v.get("text").is_some_and(Value::is_string));
    }
    let start: String = b.chars().take(5).collect::<String>().to_lowercase();
    !start.starts_with("<!") && start != "<html"
}

/// Zustand einer Hintergrund-Aufgabe für die Oberfläche.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Job<T> {
    #[default]
    Idle,
    Running(f32),
    Done(T),
    Failed(String),
}

pub type Shared<T> = Arc<Mutex<Job<T>>>;

/// Arbeit auf eigenem Thread; Ergebnis landet in `slot`, die Oberfläche wird neu gezeichnet.
pub fn spawn<T: Send + 'static>(ctx: &egui::Context, slot: &Shared<T>, work: impl FnOnce() -> Result<T, String> + Send + 'static) {
    *slot.lock().unwrap() = Job::Running(0.0);
    let slot = slot.clone();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let r = work();
        *slot.lock().unwrap() = match r {
            Ok(v) => Job::Done(v),
            Err(e) => Job::Failed(e),
        };
        ctx.request_repaint();
    });
}

/// Ist das Modell vollständig da (wie ModelStore.IsInstalled: > 10 MB)?
pub fn model_installed(dir: &Path, file: &str) -> bool {
    std::fs::metadata(dir.join(file)).map(|m| m.len() > 10_000_000).unwrap_or(false)
}

/// Was der Lese-Thread eines Downloads meldet.
enum Part {
    Size(Option<u64>),
    Data(Vec<u8>),
    End,
}

/// Ergebnis, wenn der Nutzer selbst „Abbrechen“ geklickt hat – kein Fehler zum Anzeigen.
pub const CANCELLED: &str = "Abgebrochen";

/// So lange darf ein Download ohne neue Daten hängen.
const STALL: Duration = Duration::from_secs(60);

/// Adresse abrufen und stückweise weitergeben. Blockiert – eigener Thread; endet, wenn niemand mehr zuhört.
fn fetch(url: &str, tx: &std::sync::mpsc::SyncSender<Result<Part, String>>) -> Result<(), String> {
    let resp = agent(Duration::from_secs(24 * 60 * 60)).get(url).call().map_err(net_err)?;
    let status = resp.status().as_u16();
    if status != 200 {
        return Err(format!("Download fehlgeschlagen (HTTP {status})"));
    }
    let size = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|s| s.parse().ok());
    let mut reader = resp.into_body().into_reader();
    let mut buf = vec![0u8; 1 << 16];
    let mut part = Part::Size(size);
    while tx.send(Ok(part)).is_ok() {
        let n = reader.read(&mut buf).map_err(|e| format!("Download abgebrochen: {e}"))?;
        if n == 0 {
            let _ = tx.send(Ok(Part::End));
            break;
        }
        part = Part::Data(buf[..n].to_vec());
    }
    Ok(())
}

/// Download mit Fortschritt; erst `.download`, dann umbenennen – nie halbe Modelle. `cancel` bricht ab.
pub fn download(url_: &str, dest: PathBuf, size_hint: u64, progress: Shared<()>, cancel: Arc<AtomicBool>, ctx: egui::Context) -> Result<(), String> {
    let tmp = dest.with_extension("bin.download");
    let result = (|| {
        if let Some(d) = dest.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        // Gelesen wird auf einem eigenen Thread: Steht die Verbindung, wirkt „Abbrechen“ trotzdem sofort.
        let (tx, rx) = std::sync::mpsc::sync_channel(8);
        let address = url_.to_string();
        std::thread::spawn(move || {
            if let Err(e) = fetch(&address, &tx) {
                let _ = tx.send(Err(e));
            }
        });
        let mut expected: Option<u64> = None;
        let mut total = size_hint.max(1);
        let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut done: u64 = 0;
        let mut last = std::time::Instant::now();
        let mut alive = last;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(CANCELLED.into());
            }
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(part) => match part? {
                    Part::Size(size) => {
                        expected = size;
                        total = size.unwrap_or(size_hint).max(1);
                    }
                    Part::Data(data) => {
                        file.write_all(&data).map_err(|e| e.to_string())?;
                        done += data.len() as u64;
                    }
                    Part::End => break,
                },
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) if alive.elapsed() < STALL => continue,
                Err(_) => return Err("Download abgebrochen: keine Daten mehr vom Server".into()),
            }
            alive = std::time::Instant::now();
            if last.elapsed() > Duration::from_millis(150) {
                *progress.lock().unwrap() = Job::Running((done as f32 / total as f32).min(1.0));
                ctx.request_repaint();
                last = std::time::Instant::now();
            }
        }
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        if done < 10_000_000 || expected.is_some_and(|e| e != done) {
            return Err("Download unvollständig – bitte erneut versuchen".into());
        }
        std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_transcription_counts_as_connected() {
        assert!(is_transcription(r#"{"text":""}"#) && is_transcription("") && is_transcription("Hallo"));
        assert!(!is_transcription("<!DOCTYPE html><html>") && !is_transcription("\n<HTML>") && !is_transcription(r#"{"status":"ok"}"#));
    }

    #[test]
    fn list_shaped_errors_are_readable() {
        assert_eq!(describe(400, r#"[{"error":{"code":400,"message":"API key not valid"}}]"#), "Server-Fehler 400: API key not valid");
    }

    /// Echtes HTTPS mit den Zertifikaten des Systems: `cargo test -- --ignored`
    #[test]
    #[ignore = "braucht Internet"]
    fn https_with_system_certificates() {
        assert!(list_models("https://api.groq.com/openai/v1", "", false).unwrap_err().starts_with("API-Schlüssel ungültig"));
        assert!(list_models("https://self-signed.badssl.com", "", false).unwrap_err().starts_with("Server nicht erreichbar"));
    }

    #[test]
    fn parses_model_lists() {
        assert_eq!(parse_models(r#"{"data":[{"id":"whisper-1"},{"id":"gpt-4o-mini"},{"id":"whisper-1"},{}]}"#).unwrap(), ["gpt-4o-mini", "whisper-1"]);
        assert_eq!(parse_models(r#"{"data":[{"id":"models/gemini-2.5-flash"}]}"#).unwrap(), ["gemini-2.5-flash"]);
        assert_eq!(parse_models(r#"{"models":[{"name":"qwen2.5:7b"}]}"#).unwrap(), ["qwen2.5:7b"]);
        assert!(parse_models("<html>").is_err());
    }

    #[test]
    fn temperature_and_hosts() {
        assert!(!accepts_temperature("claude-haiku-5-5"));
        assert!(!accepts_temperature("openai/gpt-5-mini"));
        assert!(accepts_temperature("gemini-2.5-flash"));
        assert!(is_anthropic("https://api.anthropic.com/v1"));
        assert!(!is_anthropic("https://api.groq.com/openai/v1"));
        assert!(url("ftp://x", "/models").is_err());
        assert_eq!(url("https://api.x.ai/v1/", "/models").unwrap(), "https://api.x.ai/v1/models");
    }

    #[test]
    fn error_texts_match_the_apps() {
        assert_eq!(describe(401, r#"{"error":{"message":"bad key"}}"#), "API-Schlüssel ungültig oder fehlt (bad key)");
        assert_eq!(describe(500, ""), "Server-Fehler 500");
        assert_eq!(silent_wav().len(), 44 + 32_000);
    }

    /// Test-Server für einen Download: Kopf mit `len`, dann `sent` Bytes, dann `wait` lang nichts.
    fn file_server(len: usize, sent: usize, wait: Duration) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/m.bin", l.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let _ = s.read(&mut [0u8; 4096]);
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {len}\r\n\r\n").as_bytes());
            let _ = s.write_all(&vec![7u8; sent]);
            std::thread::sleep(wait);
        });
        url
    }

    fn model_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fluester-ui-dl-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("ggml-test.bin")
    }

    #[test]
    fn stalled_download_can_be_cancelled() {
        let url = file_server(20_000_000, 100_000, Duration::from_secs(8));
        let dest = model_file("steht");
        let cancel = Arc::new(AtomicBool::new(false));
        let c = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            c.store(true, Ordering::Relaxed);
        });
        let start = std::time::Instant::now();
        let r = download(&url, dest.clone(), 20_000_000, Default::default(), cancel, egui::Context::default());
        assert_eq!(r, Err("Abgebrochen".into()));
        assert!(start.elapsed() < Duration::from_secs(4), "{:?}", start.elapsed());
        assert!(!dest.exists() && !dest.with_extension("bin.download").exists());
    }

    #[test]
    fn download_is_complete_or_not_there() {
        let dest = model_file("ganz");
        let url = file_server(10_500_000, 10_500_000, Duration::ZERO);
        download(&url, dest.clone(), 1, Default::default(), Default::default(), egui::Context::default()).unwrap();
        assert_eq!(std::fs::metadata(&dest).unwrap().len(), 10_500_000);
        // Verbindung bricht mittendrin ab → keine halbe Datei
        let half = model_file("halb");
        let url = file_server(20_000_000, 11_000_000, Duration::ZERO);
        assert!(download(&url, half.clone(), 1, Default::default(), Default::default(), egui::Context::default()).is_err());
        assert!(!half.exists() && !half.with_extension("bin.download").exists());
    }
}
