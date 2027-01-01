//! Kanal zur Diktier-App (Protokoll: rust/IPC.md).
//!
//! Eine Verbindung = eine Anfrage: eine Zeile JSON hin, eine Zeile JSON zurück. Alles Blockierende läuft auf eigenen
//! Threads; die Oberfläche liest nur fertige Ergebnisse aus `Shared<Job<_>>` bzw. dem `Link`-Zustand.

use crate::net::{Job, Shared};
use crate::platform::Os;
use serde_json::{Map, Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Standard-Zeitlimit; einzelne Befehle brauchen länger (IPC.md).
pub const TIMEOUT: Duration = Duration::from_secs(5);

pub fn timeout_for(cmd: &str) -> Duration {
    match cmd {
        "capture-key" => Duration::from_secs(15),
        "try-cleanup" => Duration::from_secs(60),
        // Lädt ~75 MB: Langsames Internet darf dauern, bei Stillstand meldet sich die App selbst
        "install-update" => Duration::from_secs(60 * 60),
        "check-update" => Duration::from_secs(15),
        "mic-test" => Duration::from_secs(12),
        _ => TIMEOUT,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// Keine App am anderen Ende (Socket/Pipe fehlt oder niemand hört zu).
    NotRunning,
    /// Die App hat sich in der erlaubten Zeit nicht gemeldet.
    Timeout,
    /// Die App kennt den Befehl nicht (ältere Version).
    Unknown,
    /// Verbindung abgerissen oder kaputte Antwort.
    Broken(String),
    /// Die App meldet einen Fehler (Text für den Nutzer).
    Failed(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotRunning => f.write_str("Flüster läuft nicht – bitte die App starten"),
            Error::Timeout => f.write_str("Keine Antwort von Flüster (Zeitüberschreitung)"),
            Error::Unknown => f.write_str("Bitte Flüster aktualisieren – diese Version kennt die Funktion noch nicht"),
            Error::Broken(e) => write!(f, "Keine Antwort von Flüster ({e})"),
            Error::Failed(e) => f.write_str(e),
        }
    }
}

impl From<Error> for String {
    fn from(e: Error) -> String {
        e.to_string()
    }
}

/// Wohin verbinden (IPC.md, „Transport“). `FLUESTER_UI_SOCKET` überschreibt das (Tests).
#[derive(Debug, Clone, PartialEq)]
pub enum Address {
    Unix(PathBuf),
    Pipe(String),
    None,
}

pub fn address(os: Os) -> Address {
    if let Some(p) = std::env::var_os("FLUESTER_UI_SOCKET").filter(|v| !v.is_empty()) {
        return Address::Unix(PathBuf::from(p));
    }
    // Die Transportart folgt dem echten System; FLUESTER_UI_OS (Bildschirmfotos) führt sonst ins Leere.
    if cfg!(windows) {
        return if os == Os::Windows {
            let user = std::env::var("USERNAME").unwrap_or_default();
            Address::Pipe(format!(r"\\.\pipe\fluester-ui-{user}"))
        } else {
            Address::None
        };
    }
    match os {
        Os::Mac if cfg!(target_os = "macos") => {
            let dir = std::env::var_os("FLUESTER_HOME")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join("Library/Application Support/Fluester"));
            Address::Unix(dir.join("ui.sock"))
        }
        Os::Linux if !cfg!(target_os = "macos") => {
            let dir = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
            Address::Unix(dir.join("fluester.sock"))
        }
        _ => Address::None,
    }
}

/// Anfrage als eine Zeile.
pub fn encode(cmd: &str, args: &Value) -> String {
    let mut m = Map::new();
    m.insert("cmd".into(), Value::String(cmd.into()));
    if let Value::Object(a) = args {
        for (k, v) in a {
            if k != "cmd" {
                m.insert(k.clone(), v.clone());
            }
        }
    }
    let mut s = Value::Object(m).to_string();
    s.push('\n');
    s
}

/// Antwortzeile auswerten: `{"ok":true,…}` → Inhalt, sonst Fehler.
pub fn decode(line: &str) -> Result<Value, Error> {
    let v: Value = serde_json::from_str(line.trim()).map_err(|_| Error::Broken("unlesbare Antwort".into()))?;
    match v.get("ok").and_then(Value::as_bool) {
        Some(true) => Ok(v),
        Some(false) => {
            let e = v.get("error").and_then(Value::as_str).unwrap_or("Unbekannter Fehler").to_string();
            if e == "unbekannter Befehl" { Err(Error::Unknown) } else { Err(Error::Failed(e)) }
        }
        None => Err(Error::Broken("Antwort ohne ok".into())),
    }
}

fn exchange<S: std::io::Read + Write>(mut stream: S, line: &str) -> Result<String, Error> {
    stream.write_all(line.as_bytes()).map_err(|e| Error::Broken(e.to_string()))?;
    stream.flush().map_err(|e| Error::Broken(e.to_string()))?;
    let mut reader = BufReader::new(stream);
    let mut out = String::new();
    reader.read_line(&mut out).map_err(|e| Error::Broken(e.to_string()))?;
    if out.trim().is_empty() {
        return Err(Error::Broken("leere Antwort".into()));
    }
    Ok(out)
}

fn connect_and_exchange(addr: &Address, line: &str, timeout: Duration) -> Result<String, Error> {
    match addr {
        Address::None => Err(Error::NotRunning),
        #[cfg(unix)]
        Address::Unix(path) => {
            let s = std::os::unix::net::UnixStream::connect(path).map_err(|_| Error::NotRunning)?;
            let _ = s.set_read_timeout(Some(timeout));
            let _ = s.set_write_timeout(Some(timeout));
            exchange(s, line)
        }
        #[cfg(not(unix))]
        Address::Unix(_) => {
            let _ = timeout;
            Err(Error::NotRunning)
        }
        Address::Pipe(name) => {
            // Named Pipe: wie eine Datei öffnen. Kein eigenes Zeitlimit – das übernimmt `request` per Thread.
            // Die App legt nach jeder Verbindung die nächste Pipe erst an; kommen zwei Anfragen zugleich, ist sie kurz
            // „belegt“ (ERROR_PIPE_BUSY) – das heißt nicht, dass Flüster nicht läuft.
            const PIPE_BUSY: i32 = 231;
            let start = Instant::now();
            let f = loop {
                match std::fs::OpenOptions::new().read(true).write(true).open(name) {
                    Ok(f) => break f,
                    Err(e) if e.raw_os_error() == Some(PIPE_BUSY) => {
                        if start.elapsed() >= timeout {
                            return Err(Error::Broken("Flüster ist beschäftigt".into()));
                        }
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => return Err(Error::NotRunning),
                }
            };
            exchange(f, line)
        }
    }
}

/// Eine Anfrage, blockierend (nur aus Hintergrund-Threads aufrufen – oder mit kurzem Zeitlimit).
pub fn request_at(addr: &Address, cmd: &str, args: Value, timeout: Duration) -> Result<Value, Error> {
    if *addr == Address::None {
        return Err(Error::NotRunning);
    }
    let line = encode(cmd, &args);
    let (tx, rx) = std::sync::mpsc::channel();
    let a = addr.clone();
    std::thread::spawn(move || {
        let _ = tx.send(connect_and_exchange(&a, &line, timeout));
    });
    match rx.recv_timeout(timeout + Duration::from_millis(300)) {
        Ok(r) => decode(&r?),
        Err(_) => Err(Error::Timeout),
    }
}

pub fn request(os: Os, cmd: &str, args: Value) -> Result<Value, Error> {
    request_at(&address(os), cmd, args, timeout_for(cmd))
}

/// Anfrage im Hintergrund; Ergebnis landet in `slot` (Inhalt der Antwort oder Fehlertext).
pub fn spawn(ui: &egui::Context, os: Os, slot: &Shared<Value>, cmd: &'static str, args: Value) {
    crate::net::spawn(ui, slot, move || request(os, cmd, args).map_err(String::from));
}

/// Wie `spawn`, aber ohne Ergebnis (z. B. `reload-settings`).
pub fn fire(os: Os, cmd: &'static str, args: Value) {
    std::thread::spawn(move || {
        let _ = request(os, cmd, args);
    });
}

// ── Laufende Verbindung: hello + status regelmäßig im Hintergrund

#[derive(Default, Clone, Debug)]
pub struct LinkState {
    /// None = noch nie geprüft
    pub running: Option<bool>,
    /// Antwort auf `hello` (App-Version, Protokoll)
    pub hello: Option<Value>,
    /// Letzte Antwort auf `status`
    pub status: Option<Value>,
    pub checked: Option<Instant>,
}

impl LinkState {
    pub fn app_version(&self) -> Option<&str> {
        self.hello.as_ref()?.get("app")?.as_str()
    }
    pub fn state(&self) -> &str {
        self.status.as_ref().and_then(|s| s.get("state")).and_then(Value::as_str).unwrap_or("idle")
    }
    pub fn problems(&self) -> Vec<String> {
        self.status
            .as_ref()
            .and_then(|s| s.get("problems"))
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default()
    }
    pub fn field(&self, key: &str) -> String {
        self.status.as_ref().and_then(|s| s.get(key)).and_then(Value::as_str).unwrap_or("").to_string()
    }
}

#[derive(Clone)]
pub struct Link {
    pub os: Os,
    state: Arc<Mutex<LinkState>>,
    /// Seite, die die App gezeigt haben möchte
    page: Arc<Mutex<Option<String>>>,
}

impl Link {
    /// Startet den Hintergrund-Thread (alle 1,5 s `status`, beim ersten Erfolg `hello`).
    pub fn start(os: Os, ui: &egui::Context) -> Link {
        let link = Link { os, state: Default::default(), page: Default::default() };
        let (l, ui) = (link.clone(), ui.clone());
        std::thread::spawn(move || {
            loop {
                l.poll(&ui);
                std::thread::sleep(Duration::from_millis(1500));
            }
        });
        link
    }

    /// Verbindung mit festem Stand, ohne Hintergrund-Thread.
    #[cfg(test)]
    pub fn fixed(os: Os, state: LinkState) -> Link {
        Link { os, state: Arc::new(Mutex::new(state)), page: Default::default() }
    }

    fn poll(&self, ui: &egui::Context) {
        let addr = address(self.os);
        let status = request_at(&addr, "status", json!({}), Duration::from_secs(2));
        let was = self.get();
        let mut next = was.clone();
        next.checked = Some(Instant::now());
        match status {
            Ok(s) => {
                next.running = Some(true);
                if let Some(page) = s.get("page").and_then(Value::as_str) {
                    *self.page.lock().unwrap() = Some(page.to_string());
                }
                next.status = Some(s);
                if was.hello.is_none() || was.running != Some(true) {
                    next.hello = request_at(&addr, "hello", json!({"client": "fluester-ui", "version": env!("CARGO_PKG_VERSION")}), Duration::from_secs(2)).ok();
                }
            }
            Err(Error::NotRunning) => {
                next.running = Some(false);
                next.status = None;
                next.hello = None;
            }
            // Antwortet, aber kennt `status` nicht oder hängt kurz: läuft, Stand unbekannt
            Err(_) => next.running = Some(true),
        }
        let changed = was.running != next.running || was.status != next.status;
        *self.state.lock().unwrap() = next;
        if changed {
            ui.request_repaint();
        }
    }

    pub fn get(&self) -> LinkState {
        self.state.lock().unwrap().clone()
    }

    /// Gewünschte Seite abholen (einmal).
    pub fn take_page(&self) -> Option<String> {
        self.page.lock().unwrap().take()
    }

    pub fn running(&self) -> bool {
        self.get().running == Some(true)
    }

}

/// Lesbare Kurzform eines Job-Zustands für Knöpfe.
pub fn busy<T>(slot: &Shared<T>) -> bool {
    matches!(*slot.lock().unwrap(), Job::Running(_))
}

#[cfg(all(test, unix))]
mod tests {
    /// Kurzer Ordner für Test-Sockets (macOS: temp_dir ist zu lang für Unix-Socket-Pfade).
    fn short_tmp() -> std::path::PathBuf {
        if cfg!(unix) && std::path::Path::new("/tmp").is_dir() { "/tmp".into() } else { std::env::temp_dir() }
    }

    use super::*;
    use std::os::unix::net::UnixListener;

    /// Kleiner Test-Server: beantwortet `n` Verbindungen mit `answer(anfrage)`.
    fn server(n: usize, answer: fn(&Value) -> String) -> (Address, std::thread::JoinHandle<Vec<Value>>) {
        let dir = short_tmp().join(format!("fui-{}-{}", std::process::id(), &uuid::Uuid::new_v4().simple().to_string()[..8]));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let h = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for _ in 0..n {
                let (s, _) = listener.accept().unwrap();
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                let req: Value = serde_json::from_str(&line).unwrap();
                let mut w = s;
                w.write_all(answer(&req).as_bytes()).unwrap();
                w.write_all(b"\n").unwrap();
                seen.push(req);
            }
            seen
        });
        (Address::Unix(path), h)
    }

    #[test]
    fn encode_and_decode() {
        let line = encode("secret-set", &json!({"provider": "groq", "key": "x", "cmd": "falsch"}));
        assert!(line.ends_with('\n') && !line.trim_end().contains('\n'));
        let v: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["cmd"], "secret-set");
        assert_eq!(v["provider"], "groq");
        assert_eq!(decode(r#"{"ok":true,"key":"k"}"#).unwrap()["key"], "k");
        assert_eq!(decode(r#"{"ok":false,"error":"Kein Mikrofon"}"#), Err(Error::Failed("Kein Mikrofon".into())));
        assert_eq!(decode(r#"{"ok":false,"error":"unbekannter Befehl"}"#), Err(Error::Unknown));
        assert!(matches!(decode("<html>"), Err(Error::Broken(_))));
        assert!(matches!(decode(r#"{"x":1}"#), Err(Error::Broken(_))));
    }

    #[test]
    fn roundtrip_over_unix_socket() {
        let (addr, h) = server(3, |req| match req["cmd"].as_str() {
            Some("mics") => r#"{"ok":true,"mics":[{"id":"usb","name":"Shure MV7","isDefault":false,"bluetooth":false}]}"#.into(),
            Some("secret-get") => format!(r#"{{"ok":true,"key":"k-{}"}}"#, req["provider"].as_str().unwrap()),
            _ => r#"{"ok":false,"error":"unbekannter Befehl"}"#.into(),
        });
        let t = Duration::from_secs(2);
        let mics = request_at(&addr, "mics", json!({}), t).unwrap();
        assert_eq!(mics["mics"][0]["name"], "Shure MV7");
        assert_eq!(request_at(&addr, "secret-get", json!({"provider": "groq"}), t).unwrap()["key"], "k-groq");
        assert_eq!(request_at(&addr, "gibts-nicht", json!({}), t), Err(Error::Unknown));
        let seen = h.join().unwrap();
        assert_eq!(seen[1]["provider"], "groq");
    }

    #[test]
    fn missing_socket_means_not_running() {
        let addr = Address::Unix(short_tmp().join("fluester-ui-gibts-nicht.sock"));
        assert_eq!(request_at(&addr, "status", json!({}), Duration::from_millis(500)), Err(Error::NotRunning));
        assert_eq!(request_at(&Address::None, "status", json!({}), Duration::from_millis(500)), Err(Error::NotRunning));
    }

    #[test]
    fn silent_server_times_out() {
        let dir = short_tmp().join(format!("fui-stumm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("s.sock");
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        let h = std::thread::spawn(move || {
            let (s, _) = listener.accept().unwrap();
            std::thread::sleep(Duration::from_millis(900));
            drop(s);
        });
        let r = request_at(&Address::Unix(path), "status", json!({}), Duration::from_millis(300));
        assert!(matches!(r, Err(Error::Broken(_))), "{r:?}");
        h.join().unwrap();
    }
}

#[cfg(all(test, windows))]
mod pipe_tests {
    use super::*;
    use std::os::windows::io::FromRawHandle;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateNamedPipeW(name: *const u16, open: u32, mode: u32, max: u32, out: u32, inp: u32, timeout: u32, sec: *const u8) -> isize;
        fn ConnectNamedPipe(pipe: isize, overlapped: *const u8) -> i32;
    }

    fn name(test: &str) -> String {
        format!(r"\\.\pipe\fluester-ui-test-{}-{test}", std::process::id())
    }

    /// Eine Instanz der Pipe (Duplex, Bytes, blockierend) – wie der Server der App.
    fn instance(name: &str) -> isize {
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: nullterminierter Name, keine weiteren Zeiger.
        let h = unsafe { CreateNamedPipeW(wide.as_ptr(), 3, 0, 255, 4096, 4096, 0, std::ptr::null()) };
        assert_ne!(h, -1);
        h
    }

    fn serve(pipe: isize, delay: Duration) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {
            // SAFETY: gültige Pipe aus `instance`, wird genau einmal übernommen.
            let mut f = unsafe {
                ConnectNamedPipe(pipe, std::ptr::null());
                std::fs::File::from_raw_handle(pipe as _)
            };
            let mut line = String::new();
            BufReader::new(f.try_clone().unwrap()).read_line(&mut line).unwrap();
            std::thread::sleep(delay);
            let _ = f.write_all(b"{\"ok\":true,\"state\":\"idle\"}\n");
            let _ = f.sync_all(); // warten, bis der Client gelesen hat
        })
    }

    #[test]
    fn busy_pipe_is_not_a_stopped_app() {
        let n = name("belegt");
        let first = serve(instance(&n), Duration::from_millis(300));
        let a = Address::Pipe(n.clone());
        let b = a.clone();
        let t = std::thread::spawn(move || request_at(&b, "status", json!({}), Duration::from_secs(3)));
        std::thread::sleep(Duration::from_millis(80));
        // Einzige Instanz vergeben; die nächste legt die App erst gleich an
        let n2 = n.clone();
        let next = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            serve(instance(&n2), Duration::ZERO)
        });
        let r = request_at(&a, "mics", json!({}), Duration::from_secs(3));
        assert_eq!(r.unwrap()["state"], "idle");
        assert_eq!(t.join().unwrap().unwrap()["state"], "idle");
        first.join().unwrap();
        next.join().unwrap().join().unwrap();
    }

    #[test]
    fn missing_and_silent_pipe() {
        let t = Duration::from_millis(300);
        assert_eq!(request_at(&Address::Pipe(name("fehlt")), "status", json!({}), t), Err(Error::NotRunning));
        let n = name("stumm");
        let h = serve(instance(&n), Duration::from_millis(900));
        assert_eq!(request_at(&Address::Pipe(n), "status", json!({}), t), Err(Error::Timeout));
        h.join().unwrap();
    }
}
