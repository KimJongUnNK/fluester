//! API-Schlüssel – genau dort, wo die Diktier-App sie liest:
//! - macOS: Schlüsselbund, Dienst `app.fluester.api-keys`, Konto `key.<anbieter>` (über `security`).
//! - Windows: `keys.dat`, JSON `{ id: schlüssel }`, mit DPAPI (CurrentUser, Entropie `Fluester.v1`) verschlüsselt –
//!   wie `ProtectedData.Protect` in der C#-App.
//! - Linux: `keys.json`, JSON, Rechte 600.
//!
//! Läuft die App, geht alles über den Kanal (`secret-get`/`secret-set`) – sie besitzt den Speicher, und auf dem Mac
//! fragt der Schlüsselbund so nicht nach, weil die Diktier-App selbst zugreift. Nur ohne laufende App direkt.

use crate::platform::{Os, Paths};
use serde_json::{Map, Value};
use std::path::Path;

/// Kurz halten: wird beim Wechsel des Anbieters im Bild-Thread aufgerufen.
const IPC_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(1500);

pub struct Secrets {
    os: Os,
    file: Option<std::path::PathBuf>,
}

impl Secrets {
    pub fn new(os: Os, paths: &Paths) -> Secrets {
        Secrets { os, file: paths.keys.clone() }
    }

    pub fn get(&self, provider: &str) -> String {
        match crate::ipc::request_at(&crate::ipc::address(self.os), "secret-get", serde_json::json!({ "provider": provider }), IPC_TIMEOUT) {
            Ok(v) => return v.get("key").and_then(Value::as_str).unwrap_or("").to_string(),
            // App läuft, antwortet aber nicht sauber: auf dem Mac nicht am Schlüsselbund vorbei (der würde nachfragen)
            Err(e) if self.os == Os::Mac && !matches!(e, crate::ipc::Error::NotRunning | crate::ipc::Error::Unknown) => return String::new(),
            Err(_) => {}
        }
        self.get_direct(provider)
    }

    fn get_direct(&self, provider: &str) -> String {
        match (self.os, &self.file) {
            (Os::Mac, _) => keychain::get(provider).unwrap_or_default(),
            (_, Some(f)) => load(f, self.os).get(provider).and_then(Value::as_str).unwrap_or("").to_string(),
            _ => String::new(),
        }
    }

    pub fn set(&self, provider: &str, key: &str) -> Result<(), String> {
        let key = key.trim();
        match crate::ipc::request_at(&crate::ipc::address(self.os), "secret-set", serde_json::json!({ "provider": provider, "key": key }), IPC_TIMEOUT) {
            Ok(_) => return Ok(()),
            Err(e @ crate::ipc::Error::Failed(_)) => return Err(e.to_string()),
            // Läuft nicht / ältere App: direkt speichern
            Err(_) => {}
        }
        self.set_direct(provider, key)
    }

    fn set_direct(&self, provider: &str, key: &str) -> Result<(), String> {
        match (self.os, &self.file) {
            (Os::Mac, _) => keychain::set(provider, key),
            (_, Some(f)) => {
                let mut all = load(f, self.os);
                if key.is_empty() {
                    all.remove(provider);
                } else {
                    all.insert(provider.to_string(), Value::String(key.to_string()));
                }
                let json = serde_json::to_vec(&Value::Object(all)).map_err(|e| e.to_string())?;
                let bytes = if self.os == Os::Windows { dpapi::protect(&json)? } else { json };
                write_private(f, &bytes).map_err(|e| e.to_string())
            }
            _ => Err("Kein Schlüsselspeicher".into()),
        }
    }
}

fn load(file: &Path, os: Os) -> Map<String, Value> {
    let Ok(raw) = std::fs::read(file) else { return Map::new() };
    let plain = if os == Os::Windows { dpapi::unprotect(&raw).unwrap_or_default() } else { raw };
    match serde_json::from_slice::<Value>(&plain) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    }
}

/// Von Anfang an nur für den Nutzer lesbar (Linux), dann atomar umbenennen.
fn write_private(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("ui-tmp");
    let _ = std::fs::remove_file(&tmp);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, file)
}

mod keychain {
    //! Wie KeychainSecretStore in der Swift-App: Dienst `app.fluester.api-keys`, Konto `key.<anbieter>`.
    const SERVICE: &str = "app.fluester.api-keys";

    pub fn get(provider: &str) -> Option<String> {
        let account = format!("key.{provider}");
        let account = account.as_str();
        let out = std::process::Command::new("/usr/bin/security")
            .args(["find-generic-password", "-s", SERVICE, "-a", account, "-w"])
            .output()
            .ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    pub fn set(provider: &str, key: &str) -> Result<(), String> {
        let account = format!("key.{provider}");
        let account = account.as_str();
        let status = if key.is_empty() {
            std::process::Command::new("/usr/bin/security")
                .args(["delete-generic-password", "-s", SERVICE, "-a", account])
                .output()
                .map(|_| ())
                .map_err(|e| e.to_string())?;
            return Ok(());
        } else {
            // -U: vorhandenen Eintrag aktualisieren
            std::process::Command::new("/usr/bin/security")
                .args(["add-generic-password", "-U", "-s", SERVICE, "-a", account, "-w", key])
                .status()
                .map_err(|e| e.to_string())?
        };
        if status.success() { Ok(()) } else { Err("Schlüsselbund hat den Schlüssel nicht angenommen".into()) }
    }
}

#[cfg(windows)]
mod dpapi {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CryptProtectData, CryptUnprotectData};

    const ENTROPY: &[u8] = b"Fluester.v1";

    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 }
    }

    pub fn protect(data: &[u8]) -> Result<Vec<u8>, String> {
        let input = blob(data);
        let entropy = blob(ENTROPY);
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        // SAFETY: Zeiger gelten für die Dauer des Aufrufs; out wird von Windows angelegt und unten freigegeben.
        let ok = unsafe { CryptProtectData(&input, std::ptr::null(), &entropy, std::ptr::null(), std::ptr::null(), 0, &mut out) };
        if ok == 0 {
            return Err("Verschlüsseln fehlgeschlagen".into());
        }
        let v = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
        unsafe { LocalFree(out.pbData as _) };
        Ok(v)
    }

    pub fn unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
        let input = blob(data);
        let entropy = blob(ENTROPY);
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        // SAFETY: wie oben.
        let ok = unsafe { CryptUnprotectData(&input, std::ptr::null_mut(), &entropy, std::ptr::null(), std::ptr::null(), 0, &mut out) };
        if ok == 0 {
            return Err("Entschlüsseln fehlgeschlagen".into());
        }
        let v = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
        unsafe { LocalFree(out.pbData as _) };
        Ok(v)
    }
}

#[cfg(not(windows))]
mod dpapi {
    // Nur unter Windows verfügbar; auf anderen Systemen wird nie Os::Windows mit echtem Speicher benutzt
    // (FLUESTER_UI_OS=windows dient nur Bildschirmfotos).
    pub fn protect(data: &[u8]) -> Result<Vec<u8>, String> {
        Ok(data.to_vec())
    }
    pub fn unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
        Ok(data.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_file_roundtrip_and_permissions() {
        let dir = std::env::temp_dir().join(format!("fluester-ui-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = Paths { settings: dir.join("s.json"), history: dir.join("h.json"), keys: Some(dir.join("keys.json")), models: dir.join("m") };
        let s = Secrets::new(Os::Linux, &paths);
        assert_eq!(s.get_direct("groq"), "");
        s.set_direct("groq", "geheim").unwrap();
        s.set_direct("openai", "zwei").unwrap();
        assert_eq!(s.get_direct("groq"), "geheim");
        // Gleiches Format wie FileSecretStore in C#
        let v: Value = serde_json::from_slice(&std::fs::read(dir.join("keys.json")).unwrap()).unwrap();
        assert_eq!(v["openai"], "zwei");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dir.join("keys.json")).unwrap().permissions().mode() & 0o777, 0o600);
        }
        s.set_direct("groq", "").unwrap();
        assert_eq!(s.get_direct("groq"), "");
        assert_eq!(s.get_direct("openai"), "zwei");
    }
}
