//! One-click database protection for the managed Fleet Node.
//!
//! The desktop generates a 256-bit SQLCipher key, stores it in Windows
//! Credential Manager (or a 0600 key file outside Windows), passes it to the
//! sidecar over stdin and orchestrates the graceful restart that encrypts or
//! decrypts the database. Non-technical users only see plain-Spanish states.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use zeroize::Zeroizing;

use super::config::FleetConfig;
use super::managed::{self, ManagedConfig};
use crate::State;

const SQLITE_HEADER: &[u8; 16] = b"SQLite format 3\0";
#[cfg(windows)]
const KEYRING_SERVICE: &str = "lat.pymeshub.desktop";
#[cfg(windows)]
const DB_KEY_ACCOUNT: &str = "fleet-db-key";

const PROTECT_ERROR: &str =
    "No se pudieron proteger los datos. Tus datos anteriores siguen intactos.";
const UNPROTECT_ERROR: &str = "No se pudo desactivar la protección. Inténtalo de nuevo.";
const FRESH_ERROR: &str = "No se pudo empezar de nuevo. Inténtalo de nuevo.";

/// Friendly state rendered by the Administración security card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProtectionView {
    Hidden,
    Plaintext,
    Checking,
    Active,
    KeyMissing,
    Pending,
    Error(String),
}

/// Read whether a database file looks encrypted (non-SQLite header) without
/// opening it. Missing/empty files are treated as plaintext.
pub(super) fn db_looks_encrypted(path: &Path) -> bool {
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut header = [0u8; 16];
    let mut filled = 0usize;
    while filled < header.len() {
        match file.read(&mut header[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return false,
        }
    }
    if filled == 0 {
        return false;
    }
    !(filled == SQLITE_HEADER.len() && &header == SQLITE_HEADER)
}

#[cfg(windows)]
fn credential_entry() -> Option<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, DB_KEY_ACCOUNT).ok()
}

#[cfg(not(windows))]
fn key_file_path() -> Option<PathBuf> {
    managed::config_dir().map(|dir| dir.join("fleet-db.key"))
}

/// Load the stored database key, if any. Never logs or returns it in errors.
pub(super) fn load_db_key() -> Result<Option<Zeroizing<String>>, String> {
    #[cfg(windows)]
    {
        let entry = credential_entry()
            .ok_or_else(|| "No se pudo abrir la protección de datos de Windows.".to_string())?;
        match entry.get_password() {
            Ok(value) => {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(Zeroizing::new(trimmed.to_string())))
                }
            }
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err("No se pudo leer la protección de datos de Windows.".to_string()),
        }
    }
    #[cfg(not(windows))]
    {
        let Some(path) = key_file_path() else {
            return Ok(None);
        };
        match fs::read_to_string(&path) {
            Ok(text) => {
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(Zeroizing::new(trimmed.to_string())))
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err("No se pudo leer la protección de datos de este equipo.".to_string()),
        }
    }
}

/// Generate, store and return a new database key.
fn store_new_db_key() -> Result<Zeroizing<String>, String> {
    let hex = managed::random_hex(32)?;
    #[cfg(windows)]
    {
        let entry = credential_entry()
            .ok_or_else(|| "No se pudo guardar la protección en Windows.".to_string())?;
        entry
            .set_password(&hex)
            .map_err(|_| "No se pudo guardar la protección en Windows.".to_string())?;
    }
    #[cfg(not(windows))]
    {
        let path = key_file_path()
            .ok_or_else(|| "No se pudo guardar la protección en este equipo.".to_string())?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|_| "No se pudo guardar la protección en este equipo.".to_string())?;
        }
        let mut options = fs::OpenOptions::new();
        options.create(true).truncate(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        use std::io::Write as _;
        let mut file = options
            .open(&path)
            .map_err(|_| "No se pudo guardar la protección en este equipo.".to_string())?;
        file.write_all(hex.as_bytes())
            .and_then(|_| file.write_all(b"\n"))
            .map_err(|_| "No se pudo guardar la protección en este equipo.".to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
    }
    Ok(Zeroizing::new(hex))
}

/// Remove the stored database key.
fn delete_db_key() -> Result<(), String> {
    #[cfg(windows)]
    {
        if let Some(entry) = credential_entry() {
            match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => {}
                Err(_) => {
                    return Err("No se pudo quitar la protección de datos de Windows.".to_string());
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        if let Some(path) = key_file_path() {
            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => {
                    return Err(
                        "No se pudo quitar la protección de datos de este equipo.".to_string()
                    );
                }
            }
        }
    }
    Ok(())
}

/// UI state for the Administración security card. Reads only cached state
/// (never the OS credential store during rendering).
pub fn protection_view(s: &State) -> ProtectionView {
    if matches!(FleetConfig::from_env(), Ok(Some(_))) {
        return ProtectionView::Hidden;
    }
    if !s.fleet.configured() || s.fleet.activating() {
        return ProtectionView::Hidden;
    }
    if s.agency.admin_security_pending {
        return ProtectionView::Pending;
    }
    if let Some(error) = &s.agency.admin_security_error {
        return ProtectionView::Error(error.clone());
    }
    if s.agency.admin_security_key_missing {
        return ProtectionView::KeyMissing;
    }
    match s.fleet.db_encrypted {
        Some(true) => ProtectionView::Active,
        Some(false) => ProtectionView::Plaintext,
        None => ProtectionView::Checking,
    }
}

fn current_config() -> Result<ManagedConfig, String> {
    if matches!(FleetConfig::from_env(), Ok(Some(_))) {
        return Err("El servicio ya está configurado por variables de entorno.".to_string());
    }
    managed::load_config_for_security()?
        .ok_or_else(|| "Primero activa el servicio de tu agencia.".to_string())
}

fn refresh_after_restart(s: &mut State, config: &ManagedConfig) -> Result<(), String> {
    if s.fleet.config.is_none() {
        managed::connect_config(s, config)?;
    } else {
        s.fleet.needs_refresh = true;
        let _ = super::request_refresh(s);
    }
    Ok(())
}

/// Rename the old database and its WAL/SHM/journal sidecars to
/// `<name>.old-<stamp>` without deleting anything.
fn rename_old_db_files(db_path: &Path) -> Result<Option<PathBuf>, String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let mut first: Option<PathBuf> = None;
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let mut src_os = db_path.as_os_str().to_os_string();
        src_os.push(suffix);
        let src = PathBuf::from(src_os);
        if !src.exists() {
            continue;
        }
        let mut dst_os = src.as_os_str().to_os_string();
        dst_os.push(format!(".old-{stamp}"));
        let dst = PathBuf::from(dst_os);
        fs::rename(&src, &dst)
            .map_err(|_| "No se pudieron conservar los datos anteriores.".to_string())?;
        if first.is_none() {
            first = Some(dst);
        }
    }
    Ok(first)
}

/// One-click opt-in: create/load the key, restart the managed node with it and
/// let the sidecar migrate a plaintext database automatically.
pub fn enable_protection(s: &mut State) -> Result<(), String> {
    let config = match current_config() {
        Ok(config) => config,
        Err(message) => {
            s.agency.admin_security_error = Some(PROTECT_ERROR.to_string());
            return Err(message);
        }
    };
    s.agency.admin_security_pending = true;
    s.agency.admin_security_error = None;
    let outcome = (|| -> Result<(), String> {
        let key = store_new_db_key()?;
        managed::shutdown_node(&config)?;
        managed::restart_node_with_key(&config, Some(key.as_str()))?;
        s.agency.admin_security_key_missing = false;
        s.fleet.db_encrypted = None;
        refresh_after_restart(s, &config)?;
        Ok(())
    })();
    s.agency.admin_security_pending = false;
    match outcome {
        Ok(()) => {
            s.agency.admin_security_error = None;
            Ok(())
        }
        Err(_) => {
            s.agency.admin_security_error = Some(PROTECT_ERROR.to_string());
            Err(PROTECT_ERROR.to_string())
        }
    }
}

/// Disable protection: stop the node, decrypt the database in place through
/// the sidecar maintenance mode, remove the stored key and restart plaintext.
pub fn disable_protection(s: &mut State) -> Result<(), String> {
    let config = match current_config() {
        Ok(config) => config,
        Err(message) => return Err(message),
    };
    s.agency.admin_security_pending = true;
    s.agency.admin_security_error = None;
    let outcome = (|| -> Result<(), String> {
        let key = load_db_key()?.ok_or_else(|| "La protección no está activada.".to_string())?;
        managed::shutdown_node(&config)?;
        managed::decrypt_node_db(&config, key.as_str())?;
        delete_db_key()?;
        managed::restart_node_with_key(&config, None)?;
        s.fleet.db_encrypted = None;
        refresh_after_restart(s, &config)?;
        Ok(())
    })();
    s.agency.admin_security_pending = false;
    match outcome {
        Ok(()) => {
            s.agency.admin_security_error = None;
            s.agency.admin_security_key_missing = false;
            Ok(())
        }
        Err(_) => {
            s.agency.admin_security_error = Some(UNPROTECT_ERROR.to_string());
            Err(UNPROTECT_ERROR.to_string())
        }
    }
}

/// Key lost: keep the old encrypted files (renamed, never deleted), create a
/// fresh key and start a new empty encrypted node.
pub fn start_fresh_after_key_loss(s: &mut State) -> Result<(), String> {
    let config = match current_config() {
        Ok(config) => config,
        Err(message) => return Err(message),
    };
    s.agency.admin_security_pending = true;
    s.agency.admin_security_error = None;
    let outcome = (|| -> Result<(), String> {
        let _ = managed::shutdown_node(&config);
        rename_old_db_files(Path::new(&config.db_path))?;
        let key = store_new_db_key()?;
        managed::restart_node_with_key(&config, Some(key.as_str()))?;
        s.agency.admin_security_key_missing = false;
        s.fleet.db_encrypted = None;
        refresh_after_restart(s, &config)?;
        Ok(())
    })();
    s.agency.admin_security_pending = false;
    match outcome {
        Ok(()) => {
            s.agency.admin_security_error = None;
            s.agency.admin_security_key_missing = false;
            Ok(())
        }
        Err(_) => {
            s.agency.admin_security_error = Some(FRESH_ERROR.to_string());
            Err(FRESH_ERROR.to_string())
        }
    }
}

/// Retry a failed protection action by inspecting the on-disk state.
pub fn retry_security_action(s: &mut State) -> Result<(), String> {
    let config = current_config()?;
    s.agency.admin_security_error = None;
    let encrypted = db_looks_encrypted(Path::new(&config.db_path));
    let key = load_db_key()?;
    match (encrypted, key) {
        (false, Some(_)) => enable_protection(s),
        (false, None) => {
            s.agency.admin_security_key_missing = false;
            let outcome = (|| -> Result<(), String> {
                managed::shutdown_node(&config)?;
                managed::restart_node_with_key(&config, None)?;
                s.fleet.db_encrypted = None;
                refresh_after_restart(s, &config)?;
                Ok(())
            })();
            match outcome {
                Ok(()) => Ok(()),
                Err(_) => {
                    let message = "No se pudo iniciar el servicio. Inténtalo de nuevo.".to_string();
                    s.agency.admin_security_error = Some(message.clone());
                    Err(message)
                }
            }
        }
        (true, Some(key)) => {
            s.agency.admin_security_key_missing = false;
            let outcome = (|| -> Result<(), String> {
                managed::shutdown_node(&config)?;
                managed::restart_node_with_key(&config, Some(key.as_str()))?;
                s.fleet.db_encrypted = None;
                refresh_after_restart(s, &config)?;
                Ok(())
            })();
            match outcome {
                Ok(()) => Ok(()),
                Err(_) => {
                    let message =
                        "No se pudo abrir la protección de datos. Inténtalo de nuevo.".to_string();
                    s.agency.admin_security_error = Some(message.clone());
                    Err(message)
                }
            }
        }
        (true, None) => {
            s.agency.admin_security_key_missing = true;
            Err("Windows sigue sin tener la llave de estos datos.".to_string())
        }
    }
}

/// Retry opening an encrypted database after a transient key-store failure.
pub fn retry_key_missing(s: &mut State) -> Result<(), String> {
    let config = match current_config() {
        Ok(config) => config,
        Err(message) => return Err(message),
    };
    s.agency.admin_security_error = None;
    let key = match load_db_key() {
        Ok(Some(key)) => key,
        Ok(None) => return Err("Windows sigue sin tener la llave de estos datos.".to_string()),
        Err(message) => return Err(message),
    };
    let outcome = (|| -> Result<(), String> {
        managed::shutdown_node(&config)?;
        managed::restart_node_with_key(&config, Some(key.as_str()))?;
        s.agency.admin_security_key_missing = false;
        s.fleet.db_encrypted = None;
        refresh_after_restart(s, &config)?;
        Ok(())
    })();
    match outcome {
        Ok(()) => Ok(()),
        Err(_) => {
            s.agency.admin_security_key_missing = true;
            Err("No se pudo abrir la protección de datos.".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lumon-security-{tag}-{}",
            managed::random_hex(6).expect("random")
        ));
        fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    #[test]
    fn detects_encrypted_header_without_opening_database() {
        let dir = temp_dir("header");
        let missing = dir.join("missing.sqlite3");
        assert!(!db_looks_encrypted(&missing));

        let empty = dir.join("empty.sqlite3");
        fs::write(&empty, b"").expect("write empty");
        assert!(!db_looks_encrypted(&empty));

        let plain = dir.join("plain.sqlite3");
        let mut bytes = SQLITE_HEADER.to_vec();
        bytes.extend_from_slice(&[0u8; 64]);
        fs::write(&plain, &bytes).expect("write plain");
        assert!(!db_looks_encrypted(&plain));

        let encrypted = dir.join("encrypted.sqlite3");
        fs::write(&encrypted, [0x42u8; 64]).expect("write encrypted");
        assert!(db_looks_encrypted(&encrypted));

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(all(windows, test))]
    fn spawn_jwks_server(
        body: String,
    ) -> (
        String,
        std::sync::Arc<std::sync::atomic::AtomicBool>,
        std::thread::JoinHandle<()>,
    ) {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind jwks server");
        listener.set_nonblocking(true).expect("nonblocking");
        let addr = listener.local_addr().expect("addr");
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let handle = std::thread::spawn(move || {
            while !stop_thread.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                        let mut buf = [0u8; 4096];
                        let _ = stream.read(&mut buf);
                        let header = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(header.as_bytes());
                        let _ = stream.write_all(body.as_bytes());
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(20));
                    }
                    Err(_) => break,
                }
            }
        });
        (format!("http://{addr}/jwks.json"), stop, handle)
    }

    #[cfg(all(windows, test))]
    fn http_storage_encrypted(port: u16) -> bool {
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(5))
            .build()
            .expect("client");
        let response = client
            .get(format!("http://127.0.0.1:{port}/fleet/v1/admin/storage"))
            .bearer_auth("e2e-admin-token")
            .send()
            .expect("storage request");
        assert!(response.status().is_success());
        let value: serde_json::Value = response.json().expect("storage json");
        value["encrypted"].as_bool().expect("encrypted bool")
    }

    /// Full managed-desktop orchestration against the real sidecar binary,
    /// real Windows Credential Manager and a temporary config dir. Gated so it
    /// only runs when explicitly requested:
    /// `LUMON_E2E_SECURITY=1 LUMON_FLEET_NODE_BIN=<fleet-node.exe> cargo test ...`.
    #[cfg(all(windows, test))]
    #[test]
    fn e2e_managed_protection_flow() {
        if std::env::var("LUMON_E2E_SECURITY").ok().as_deref() != Some("1") {
            return;
        }
        let exe = std::env::var("LUMON_FLEET_NODE_BIN").expect("LUMON_FLEET_NODE_BIN");
        assert!(Path::new(&exe).is_file(), "sidecar binary not found");
        assert!(
            matches!(load_db_key(), Ok(None)),
            "existing fleet-db-key credential found; refusing to overwrite it"
        );
        let config_dir = managed::config_dir().expect("APPDATA must point to a temp dir");
        fs::create_dir_all(&config_dir).expect("config dir");
        let root = config_dir.clone();
        let issuer_key =
            fleet_protocol::test_keys::EphemeralP256Key::generate(Some("e2e-1"));
        let (jwks_url, stop, jwks_thread) = spawn_jwks_server(issuer_key.public_jwks_json());
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .expect("probe port")
            .local_addr()
            .expect("addr")
            .port();
        let db_path = config_dir.join("fleet-node.sqlite3");
        let config_json = serde_json::json!({
            "base_url": format!("http://127.0.0.1:{port}"),
            "admin_token": "e2e-admin-token",
            "agency_id": "agency-e2e",
            "node_id": "node-e2e",
            "issuer": "https://identity.test",
            "jwks_url": jwks_url,
            "bind_addr": format!("127.0.0.1:{port}"),
            "db_path": db_path.to_string_lossy(),
            "transport": "direct",
            "opentunnel_profile": "default",
            "opentunnel_route": "fleet",
            "core_token": null
        });
        let config_file = config_dir.join("fleet-node.json");
        fs::write(
            &config_file,
            serde_json::to_string_pretty(&config_json).expect("config json"),
        )
        .expect("write config");

        let config = managed::load_config_for_security()
            .expect("load config")
            .expect("managed config");
        let mut state = State {
            role: crate::Role::CourierAdmin,
            ..State::default()
        };

        // 1. Plaintext node starts and reports encrypted=false.
        managed::restart_node_with_key(&config, None).expect("start plaintext");
        assert!(!db_looks_encrypted(&db_path));
        assert!(!http_storage_encrypted(port));

        // 2. One-click protection: key stored in Credential Manager, node
        // restarted with the key over stdin, plaintext migrated in place.
        enable_protection(&mut state).expect("enable protection");
        assert!(state.agency.admin_security_error.is_none());
        assert!(db_looks_encrypted(&db_path));
        assert!(http_storage_encrypted(port));
        let stored = load_db_key()
            .expect("load stored key")
            .expect("key must be stored");
        assert_eq!(stored.len(), 64);
        let config_text = fs::read_to_string(&config_file).expect("read config");
        assert!(
            !config_text.contains(stored.as_str()),
            "key leaked into fleet-node.json"
        );

        // 3. Disable protection: decrypt in place, key removed.
        disable_protection(&mut state).expect("disable protection");
        assert!(state.agency.admin_security_error.is_none());
        assert!(!db_looks_encrypted(&db_path));
        assert!(!http_storage_encrypted(port));
        assert!(matches!(load_db_key(), Ok(None)));

        // 4. Enable again, simulate key loss, start fresh keeping old files.
        enable_protection(&mut state).expect("enable again");
        assert!(db_looks_encrypted(&db_path));
        delete_db_key().expect("simulate key loss");
        assert!(matches!(load_db_key(), Ok(None)));
        start_fresh_after_key_loss(&mut state).expect("start fresh");
        assert!(state.agency.admin_security_error.is_none());
        assert!(db_looks_encrypted(&db_path));
        assert!(http_storage_encrypted(port));
        let mut renamed = false;
        for entry in fs::read_dir(&config_dir).expect("read config dir") {
            let name = entry.expect("entry").file_name().to_string_lossy().to_string();
            if name.contains(".old-") {
                renamed = true;
                break;
            }
        }
        assert!(renamed, "old encrypted files must be kept renamed");

        // Cleanup: stop node, remove key, stop mock JWKS and remove temp dirs.
        let _ = managed::shutdown_node(&config);
        let _ = delete_db_key();
        stop.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = jwks_thread.join();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn fresh_start_renames_old_files_without_deleting_them() {
        let dir = temp_dir("rename");
        let db = dir.join("fleet-node.sqlite3");
        let wal = dir.join("fleet-node.sqlite3-wal");
        let shm = dir.join("fleet-node.sqlite3-shm");
        fs::write(&db, b"db").expect("write db");
        fs::write(&wal, b"wal").expect("write wal");
        fs::write(&shm, b"shm").expect("write shm");
        let first = rename_old_db_files(&db)
            .expect("rename")
            .expect("renamed path");
        assert!(!db.exists());
        assert!(!wal.exists());
        assert!(!shm.exists());
        assert!(first.exists());
        assert_eq!(fs::read(&first).expect("read"), b"db");
        let entries: Vec<String> = fs::read_dir(&dir)
            .expect("read dir")
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(entries.len(), 3);
        assert!(entries.iter().all(|name| name.contains(".old-")));
        let _ = fs::remove_dir_all(&dir);
    }
}
