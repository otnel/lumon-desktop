//! One-click managed local Fleet Node.
//!
//! Non-technical Courier admins never set env vars. The desktop auto-creates a
//! local node identity (admin token + ids + loopback port + SQLite path), asks
//! LUMON API for the Fleet issuer metadata/JWKS, starts the bundled `fleet-node`
//! sidecar with that config, and connects the existing REST/WebSocket bridge.

use std::fs::{self, OpenOptions};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

use super::client::http_client;
use super::config::FleetConfig;
use super::model::FleetStatus;
use crate::State;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct ManagedConfig {
    pub base_url: String,
    pub admin_token: String,
    pub agency_id: String,
    pub node_id: String,
    pub issuer: String,
    pub jwks_url: String,
    pub bind_addr: String,
    pub db_path: String,
}

fn config_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(appdata).join("lumon-desktop"));
    }
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(xdg).join("lumon-desktop"));
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(home).join(".config").join("lumon-desktop"));
    }
    None
}

fn config_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("fleet-node.json"))
}

fn load_managed_config() -> Result<Option<ManagedConfig>, String> {
    let Some(path) = config_path() else {
        return Ok(None);
    };
    if !path.is_file() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path)
        .map_err(|_| "No se pudo leer la configuración local del Fleet Node.".to_string())?;
    let parsed: ManagedConfig = serde_json::from_str(&text)
        .map_err(|_| "La configuración local del Fleet Node está dañada.".to_string())?;
    if parsed.admin_token.trim().is_empty()
        || parsed.base_url.trim().is_empty()
        || parsed.bind_addr.trim().is_empty()
        || parsed.db_path.trim().is_empty()
    {
        return Err("La configuración local del Fleet Node está incompleta.".to_string());
    }
    Ok(Some(parsed))
}

fn save_managed_config(config: &ManagedConfig) -> Result<(), String> {
    let Some(dir) = config_dir() else {
        return Err("No se pudo ubicar la carpeta de configuración de la app.".to_string());
    };
    fs::create_dir_all(&dir)
        .map_err(|_| "No se pudo crear la carpeta de configuración de la app.".to_string())?;
    let path = dir.join("fleet-node.json");
    let text = serde_json::to_string_pretty(config)
        .map_err(|_| "No se pudo preparar la configuración del Fleet Node.".to_string())?;
    fs::write(&path, text.as_bytes())
        .map_err(|_| "No se pudo guardar la configuración del Fleet Node.".to_string())?;
    // The file holds the local admin bearer token; keep it private on Unix.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn random_bytes(len: usize) -> Result<Vec<u8>, String> {
    let rng = SystemRandom::new();
    let mut bytes = vec![0u8; len];
    rng.fill(&mut bytes)
        .map_err(|_| "No se pudo generar un secreto local seguro.".to_string())?;
    Ok(bytes)
}

fn random_hex(len: usize) -> Result<String, String> {
    let bytes = random_bytes(len)?;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    Ok(out)
}

fn free_loopback_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|_| "No se encontró un puerto local para el Fleet Node.".to_string())?;
    let port = listener
        .local_addr()
        .map_err(|_| "No se encontró un puerto local para el Fleet Node.".to_string())?
        .port();
    drop(listener);
    Ok(port)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IssuerMetadata {
    issuer: String,
    jwks_url: String,
}

fn fetch_issuer_metadata() -> Result<IssuerMetadata, String> {
    let base = crate::cloud::api_base_url();
    let client = http_client()?;
    let response = client
        .get(format!("{base}/fleet/v1/issuer"))
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .map_err(|_| "No se pudo consultar la identidad Fleet de LUMON.".to_string())?;
    let status = response.status().as_u16();
    let body = response
        .text()
        .map_err(|_| "No se pudo leer la respuesta de identidad de LUMON.".to_string())?;
    if !(200..300).contains(&status) {
        return Err(
            "La identidad Fleet de LUMON no está disponible todavía. Intenta de nuevo más tarde."
                .to_string(),
        );
    }
    let metadata: IssuerMetadata = serde_json::from_str(&body)
        .map_err(|_| "La identidad Fleet de LUMON no tiene un formato válido.".to_string())?;
    if !metadata.issuer.starts_with("https://") && !metadata.issuer.starts_with("http://") {
        return Err("El emisor Fleet de LUMON no es válido.".to_string());
    }
    if !metadata.jwks_url.starts_with("https://") && !metadata.jwks_url.starts_with("http://") {
        return Err("El JWKS Fleet de LUMON no es válido.".to_string());
    }
    Ok(metadata)
}

fn create_managed_config() -> Result<ManagedConfig, String> {
    let metadata = fetch_issuer_metadata()?;
    let dir = config_dir()
        .ok_or_else(|| "No se pudo ubicar la carpeta de configuración de la app.".to_string())?;
    fs::create_dir_all(&dir)
        .map_err(|_| "No se pudo crear la carpeta de configuración de la app.".to_string())?;
    let port = free_loopback_port()?;
    let bind_addr = format!("127.0.0.1:{port}");
    let base_url = format!("http://{bind_addr}");
    let admin_token = random_hex(32)?;
    let agency_id = format!("agency-{}", random_hex(6)?);
    let node_id = format!("node-{}", random_hex(6)?);
    let db_path = dir.join("fleet-node.sqlite3");
    Ok(ManagedConfig {
        base_url,
        admin_token,
        agency_id,
        node_id,
        issuer: metadata.issuer,
        jwks_url: metadata.jwks_url,
        bind_addr,
        db_path: db_path.to_string_lossy().to_string(),
    })
}

fn node_binary() -> Option<PathBuf> {
    if let Ok(configured) = std::env::var("LUMON_FLEET_NODE_BIN") {
        let candidate = PathBuf::from(configured);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let exe_name = if cfg!(windows) {
        "fleet-node.exe"
    } else {
        "fleet-node"
    };
    let current = std::env::current_exe().ok()?;
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(dir) = current.parent() {
        candidates.push(dir.join(exe_name));
        if let Some(parent) = dir.parent() {
            candidates.push(parent.join(exe_name));
        }
    }
    for ancestor in current.ancestors().take(5) {
        candidates.push(
            ancestor
                .join("fleet")
                .join("target")
                .join("release")
                .join(exe_name),
        );
        candidates.push(
            ancestor
                .join("fleet")
                .join("target")
                .join("debug")
                .join(exe_name),
        );
    }
    candidates.into_iter().find(|candidate| candidate.is_file())
}

fn node_healthy(base_url: &str) -> bool {
    let Ok(client) = reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(450))
        .build()
    else {
        return false;
    };
    client
        .get(format!("{base_url}/healthz"))
        .send()
        .is_ok_and(|response| response.status().is_success())
}

fn spawn_node(config: &ManagedConfig) -> Result<(), String> {
    let binary = node_binary().ok_or_else(|| {
        "No se encontró el componente Fleet Node. Reinstala LUMON Desktop.".to_string()
    })?;
    let log_path = config_dir()
        .map(|dir| dir.join("fleet-node.log"))
        .unwrap_or_else(|| PathBuf::from("fleet-node.log"));
    let _ = OpenOptions::new().create(true).append(true).open(&log_path);
    let log_out = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|_| "No se pudo preparar el registro del Fleet Node.".to_string())?;
    let log_err = log_out
        .try_clone()
        .map_err(|_| "No se pudo preparar el registro del Fleet Node.".to_string())?;
    let mut command = Command::new(&binary);
    command
        .env("FLEET_ADMIN_TOKEN", &config.admin_token)
        .env("FLEET_AGENCY_ID", &config.agency_id)
        .env("FLEET_NODE_ID", &config.node_id)
        .env("FLEET_ISSUER", &config.issuer)
        .env("FLEET_JWKS_URL", &config.jwks_url)
        .env("FLEET_BIND_ADDR", &config.bind_addr)
        .env("FLEET_DB_PATH", &config.db_path)
        .env("FLEET_TRANSPORT", "direct")
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_out))
        .stderr(Stdio::from(log_err));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
        .spawn()
        .map_err(|_| "No se pudo iniciar el Fleet Node local.".to_string())?;
    Ok(())
}

fn wait_for_node(base_url: &str) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if node_healthy(base_url) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    Err("El Fleet Node local no respondió a tiempo. Revisa el registro e intenta de nuevo.".to_string())
}

fn ensure_running(config: &ManagedConfig) -> Result<(), String> {
    if node_healthy(&config.base_url) {
        return Ok(());
    }
    spawn_node(config)?;
    wait_for_node(&config.base_url)
}

fn connect_config(state: &mut State, config: &ManagedConfig) -> Result<(), String> {
    let fleet = FleetConfig::from_parts(Some(&config.base_url), Some(&config.admin_token))?
        .ok_or_else(|| "No se pudo preparar la conexión con el Fleet Node.".to_string())?;
    super::actions::connect(state, fleet);
    state.fleet.action_error = None;
    state.fleet.config_error = None;
    Ok(())
}

/// Start a managed node on app launch when a previous one-click setup exists.
/// Returns true when a managed configuration was found (even if startup failed).
pub(super) fn start_on_launch(state: &mut State) -> bool {
    let config = match load_managed_config() {
        Ok(Some(config)) => config,
        Ok(None) => return false,
        Err(message) => {
            state.fleet.config_error = Some(message.clone());
            state.fleet.status = FleetStatus::Error(message);
            return true;
        }
    };
    match ensure_running(&config).and_then(|_| connect_config(state, &config)) {
        Ok(()) => {}
        Err(message) => {
            state.fleet.config_error = Some(message.clone());
            state.fleet.status = FleetStatus::Error(message);
        }
    }
    true
}

/// User action: one click enables the local managed Fleet Node without env vars.
pub fn activate_local(state: &mut State) -> Result<(), String> {
    let result = activate_local_inner(state);
    if let Err(message) = &result {
        state.fleet.action_error = Some(message.clone());
        state.fleet.last_error = Some(message.clone());
    }
    result
}

fn activate_local_inner(state: &mut State) -> Result<(), String> {
    if matches!(FleetConfig::from_env(), Ok(Some(_))) {
        return Err("El Fleet Node ya está configurado por variables de entorno.".to_string());
    }
    let config = match load_managed_config()? {
        Some(existing) => {
            ensure_running(&existing)?;
            existing
        }
        None => {
            let created = create_managed_config()?;
            spawn_node(&created)?;
            wait_for_node(&created.base_url)?;
            save_managed_config(&created)?;
            created
        }
    };
    connect_config(state, &config)?;
    Ok(())
}
