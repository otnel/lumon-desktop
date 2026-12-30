//! One-click managed local Fleet Node.
//!
//! Non-technical Courier admins never set env vars. The desktop auto-creates a
//! local node identity (admin token + ids + loopback port + SQLite path), asks
//! LUMON API for the Fleet issuer metadata/JWKS, starts the bundled `fleet-node`
//! sidecar with that config, and connects the existing REST/WebSocket bridge.

use std::fs::{self, OpenOptions};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

use super::client::http_client;
use super::config::FleetConfig;
use super::model::FleetStatus;
use crate::State;

#[cfg(feature = "bundled-sidecar")]
mod bundled_sidecar {
    include!(concat!(env!("OUT_DIR"), "/bundled_sidecar.rs"));
}

/// Child handle for the managed sidecar started in this app session, used to
/// wait for its exact exit before restarting after a protection change.
static MANAGED_CHILD: Mutex<Option<std::process::Child>> = Mutex::new(None);

fn default_transport() -> String {
    "opentunnel".to_string()
}

fn default_tunnel_profile() -> String {
    "default".to_string()
}

fn default_tunnel_route() -> String {
    "fleet".to_string()
}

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
    /// Exposure used by the sidecar. Older configs lack this field and are
    /// migrated to OpenTunnel before the node is started.
    #[serde(default)]
    pub transport: String,
    #[serde(default = "default_tunnel_profile")]
    pub opentunnel_profile: String,
    #[serde(default = "default_tunnel_route")]
    pub opentunnel_route: String,
    /// Per-node bearer token for LUMON report ingestion. Optional: older
    /// configs and offline enrollments still run, reporting stays pending.
    #[serde(default)]
    pub core_token: Option<String>,
}

pub(super) fn config_dir() -> Option<PathBuf> {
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

pub(super) fn random_hex(len: usize) -> Result<String, String> {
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NodeRegisterResponse {
    ingest_token: String,
}

fn register_with_core(
    cloud_token: &str,
    node_id: &str,
    agency_id: &str,
) -> Result<String, String> {
    let base = crate::cloud::api_base_url();
    let client = http_client()?;
    let response = client
        .post(format!("{base}/fleet/v1/nodes/register"))
        .bearer_auth(cloud_token)
        .json(&serde_json::json!({
            "nodeId": node_id,
            "agencyId": agency_id,
        }))
        .send()
        .map_err(|_| "No se pudo registrar el Fleet Node con LUMON.".to_string())?;
    if !response.status().is_success() {
        return Err("LUMON rechazó el registro del Fleet Node.".to_string());
    }
    let parsed: NodeRegisterResponse = response
        .json()
        .map_err(|_| "LUMON devolvió un registro de Fleet Node inválido.".to_string())?;
    if parsed.ingest_token.trim().is_empty() {
        return Err("LUMON no devolvió un token de reportes.".to_string());
    }
    Ok(parsed.ingest_token)
}

fn create_managed_config(cloud_token: Option<&str>) -> Result<ManagedConfig, String> {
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
    let core_token = cloud_token
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .and_then(|token| register_with_core(token, &node_id, &agency_id).ok());
    Ok(ManagedConfig {
        base_url,
        admin_token,
        agency_id,
        node_id,
        issuer: metadata.issuer,
        jwks_url: metadata.jwks_url,
        bind_addr,
        db_path: db_path.to_string_lossy().to_string(),
        transport: default_transport(),
        opentunnel_profile: default_tunnel_profile(),
        opentunnel_route: default_tunnel_route(),
        core_token,
    })
}

/// Keep existing one-click installations reachable from phones. Configs
/// created before OpenTunnel was the default were loopback-only; move them to
/// a fresh loopback port + the tunnel instead of reusing the old direct node.
fn migrate_transport(mut config: ManagedConfig) -> Result<ManagedConfig, String> {
    if config.transport == "opentunnel"
        && !config.opentunnel_profile.trim().is_empty()
        && !config.opentunnel_route.trim().is_empty()
    {
        return Ok(config);
    }
    let port = free_loopback_port()?;
    config.bind_addr = format!("127.0.0.1:{port}");
    config.base_url = format!("http://{}", config.bind_addr);
    config.transport = default_transport();
    if config.opentunnel_profile.trim().is_empty() {
        config.opentunnel_profile = default_tunnel_profile();
    }
    if config.opentunnel_route.trim().is_empty() {
        config.opentunnel_route = default_tunnel_route();
    }
    save_managed_config(&config)?;
    Ok(config)
}

fn node_binary() -> Option<PathBuf> {
    // Managed deployments run only the MSI-owned companion binary.
    if crate::updater::is_managed_install() {
        let binary = std::env::current_exe().ok()?.parent()?.join("fleet-node.exe");
        return binary.is_file().then_some(binary);
    }
    if let Some(configured) = crate::dev_env::var("LUMON_FLEET_NODE_BIN") {
        let candidate = PathBuf::from(configured);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    #[cfg(feature = "bundled-sidecar")]
    if let Some(extracted) = materialize_bundled_sidecar() {
        return Some(extracted);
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

#[cfg(any(feature = "bundled-sidecar", test))]
fn sidecar_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

#[cfg(any(feature = "bundled-sidecar", test))]
fn materialize_sidecar_bytes(dir: &Path, bytes: &[u8]) -> Option<PathBuf> {
    if bytes.is_empty() {
        return None;
    }
    let expected = ring::digest::digest(&ring::digest::SHA256, bytes);
    let digest = sidecar_hex(expected.as_ref());
    let short = &digest[..16];
    let file_name = if cfg!(windows) {
        format!("fleet-node-{short}.exe")
    } else {
        format!("fleet-node-{short}")
    };
    fs::create_dir_all(dir).ok()?;
    let target = dir.join(file_name);
    let matches = fs::read(&target).ok().is_some_and(|existing| {
        ring::digest::digest(&ring::digest::SHA256, &existing).as_ref() == expected.as_ref()
    });
    if matches {
        return Some(target);
    }
    let temp = dir.join(format!(".fleet-node-{short}-{}.tmp", std::process::id()));
    fs::write(&temp, bytes).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&temp, fs::Permissions::from_mode(0o700));
    }
    if fs::rename(&temp, &target).is_err() {
        let _ = fs::remove_file(&target);
        if fs::rename(&temp, &target).is_err() {
            let _ = fs::remove_file(&temp);
            return None;
        }
    }
    Some(target)
}

#[cfg(feature = "bundled-sidecar")]
fn materialize_bundled_sidecar() -> Option<PathBuf> {
    let dir = config_dir()?.join("sidecar");
    materialize_sidecar_bytes(&dir, bundled_sidecar::FLEET_NODE)
}

/// Legacy OpenTunnel data roots that earlier builds used implicitly. The
/// OpenTunnel SDK resolves `$XDG_DATA_HOME` (falling back to `$HOME`, and on
/// Windows to the process temp directory when `HOME` is absent). Launching
/// Desktop from a different shell therefore produced a different identity and
/// a different tunnel hostname. These candidates let the first managed start
/// adopt the most recently used identity once and keep it under the app's
/// stable config directory forever after.
fn legacy_opentunnel_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let home = std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .or_else(|| std::env::var_os("USERPROFILE").filter(|value| !value.is_empty()));
    if let Some(home) = home {
        roots.push(
            PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("opentunnel"),
        );
    }
    roots.push(
        std::env::temp_dir()
            .join(".local")
            .join("share")
            .join("opentunnel"),
    );
    #[cfg(windows)]
    if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|value| !value.is_empty()) {
        roots.push(
            PathBuf::from(local)
                .join("Temp")
                .join(".local")
                .join("share")
                .join("opentunnel"),
        );
    }
    roots.sort();
    roots.dedup();
    roots
}

fn copy_dir_contents(source: &Path, target: &Path) -> std::io::Result<()> {
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let destination = target.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_contents(&entry.path(), &destination)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), &destination)?;
        }
    }
    Ok(())
}

/// Pick the most recently modified legacy root that actually contains a
/// provisioned OpenTunnel identity.
fn newest_legacy_opentunnel_root(candidates: &[PathBuf]) -> Option<PathBuf> {
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for root in candidates {
        let tunnel = root.join("default").join("tunnel.json");
        if !tunnel.is_file() {
            continue;
        }
        let modified = fs::metadata(&tunnel)
            .and_then(|meta| meta.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        if best
            .as_ref()
            .is_none_or(|(latest, _)| modified > *latest)
        {
            best = Some((modified, root.clone()));
        }
    }
    best.map(|(_, root)| root)
}

fn ensure_stable_opentunnel_env() -> Option<PathBuf> {
    let base = config_dir()?.join("opentunnel-data");
    let open_tunnel_root = base.join("opentunnel");
    let identity = open_tunnel_root.join("default").join("tunnel.json");
    if !identity.is_file() {
        if let Some(legacy) = newest_legacy_opentunnel_root(&legacy_opentunnel_roots()) {
            let _ = copy_dir_contents(&legacy, &open_tunnel_root);
        }
    }
    fs::create_dir_all(&base).ok()?;
    Some(base)
}

fn stable_xdg_dir(base: &Path, name: &str) -> Option<PathBuf> {
    let dir = base.join(name);
    fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn node_healthy(base_url: &str) -> bool {
    super::client::install_tls();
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

pub(super) fn spawn_node(config: &ManagedConfig, db_key: Option<&str>) -> Result<(), String> {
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
        .env("FLEET_TRANSPORT", &config.transport)
        .env("FLEET_OPENTUNNEL_PROFILE", &config.opentunnel_profile)
        .env("FLEET_OPENTUNNEL_ROUTE", &config.opentunnel_route)
        .env("FLEET_CORE_URL", crate::cloud::api_base_url())
        .stdout(Stdio::from(log_out))
        .stderr(Stdio::from(log_err));
    if db_key.is_some() {
        command
            .env("FLEET_DB_KEY_STDIN", "1")
            .stdin(Stdio::piped());
    } else {
        command.stdin(Stdio::null());
    }
    // Pin the tunnel identity and its auxiliary XDG state under the app's own
    // config directory so a restart, crash, different shell or cleaned temp
    // folder can never rotate the public hostname.
    if let Some(data_home) = ensure_stable_opentunnel_env() {
        command.env("XDG_DATA_HOME", &data_home);
        if let Some(config_home) = stable_xdg_dir(&data_home, "config") {
            command.env("XDG_CONFIG_HOME", config_home);
        }
        if let Some(state_home) = stable_xdg_dir(&data_home, "state") {
            command.env("XDG_STATE_HOME", state_home);
        }
    }
    if let Some(core_token) = &config.core_token {
        command.env("FLEET_CORE_TOKEN", core_token);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = command
        .spawn()
        .map_err(|_| "No se pudo iniciar el Fleet Node local.".to_string())?;
    if let Some(key) = db_key {
        use std::io::Write as _;
        let write_result = child.stdin.take().map_or(Err(()), |mut stdin| {
            let result = stdin
                .write_all(key.as_bytes())
                .and_then(|_| stdin.write_all(b"\n"));
            result.map_err(|_| ())
        });
        if write_result.is_err() {
            let _ = child.kill();
            return Err("No se pudo iniciar el Fleet Node local.".to_string());
        }
    }
    if let Ok(mut slot) = MANAGED_CHILD.lock() {
        *slot = Some(child);
    }
    Ok(())
}

fn wait_child_exit(child: &mut std::process::Child, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return true,
            Ok(None) => {}
            Err(_) => return false,
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}

pub(super) fn connect_config(state: &mut State, config: &ManagedConfig) -> Result<(), String> {
    let fleet = FleetConfig::from_parts(Some(&config.base_url), Some(&config.admin_token))?
        .ok_or_else(|| "No se pudo preparar la conexión con el Fleet Node.".to_string())?;
    super::actions::connect(state, fleet);
    state.fleet.action_error = None;
    state.fleet.config_error = None;
    Ok(())
}

pub(super) fn load_config_for_security() -> Result<Option<ManagedConfig>, String> {
    load_managed_config()
}

/// Ask the managed node to shut down gracefully and wait until it stops
/// answering health checks. A node that is already down is treated as stopped.
pub(super) fn shutdown_node(config: &ManagedConfig) -> Result<(), String> {
    let mut child = MANAGED_CHILD.lock().ok().and_then(|mut slot| slot.take());
    if !node_healthy(&config.base_url) {
        if let Some(child) = child.as_mut() {
            if !wait_child_exit(child, Duration::from_secs(3)) {
                return Err("No se pudo reiniciar el servicio de tu agencia.".to_string());
            }
        }
        return Ok(());
    }
    let fleet = FleetConfig::from_parts(Some(&config.base_url), Some(&config.admin_token))?
        .ok_or_else(|| "No se pudo preparar la conexión con el Fleet Node.".to_string())?;
    super::client::install_tls();
    let client = super::client::http_client()?;
    let _ = client
        .post(format!(
            "{}/fleet/v1/admin/shutdown",
            config.base_url.trim_end_matches('/')
        ))
        .header(reqwest::header::AUTHORIZATION, fleet.bearer())
        .timeout(Duration::from_secs(5))
        .send();
    if let Some(child) = child.as_mut() {
        // Wait for the exact process we started so its SQLite handles and
        // tunnel are released before the replacement node starts.
        return if wait_child_exit(child, Duration::from_secs(8)) {
            Ok(())
        } else {
            Err("No se pudo reiniciar el servicio de tu agencia.".to_string())
        };
    }
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        if !node_healthy(&config.base_url) {
            // Node from a previous app session: give it a moment to finish
            // graceful shutdown and close its SQLite handles.
            std::thread::sleep(Duration::from_millis(500));
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    Err("No se pudo reiniciar el servicio de tu agencia.".to_string())
}

pub(super) fn restart_node_with_key(
    config: &ManagedConfig,
    db_key: Option<&str>,
) -> Result<(), String> {
    spawn_node(config, db_key)?;
    wait_for_node(&config.base_url)
}

/// Spawn the sidecar's maintenance mode to decrypt the database in place.
pub(super) fn decrypt_node_db(config: &ManagedConfig, key: &str) -> Result<(), String> {
    let binary = node_binary().ok_or_else(|| {
        "No se encontró el componente Fleet Node. Reinstala LUMON Desktop.".to_string()
    })?;
    let mut command = Command::new(&binary);
    command
        .arg("decrypt-db")
        .env("FLEET_DB_PATH", &config.db_path)
        .env("FLEET_DB_KEY_STDIN", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = command
        .spawn()
        .map_err(|_| "No se pudieron desproteger los datos.".to_string())?;
    {
        use std::io::Write as _;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin
                .write_all(key.as_bytes())
                .and_then(|_| stdin.write_all(b"\n"));
        }
    }
    let status = child
        .wait()
        .map_err(|_| "No se pudieron desproteger los datos.".to_string())?;
    if !status.success() {
        return Err("No se pudieron desproteger los datos.".to_string());
    }
    Ok(())
}

fn wait_for_node(base_url: &str) -> Result<(), String> {
    // OpenTunnel has to provision/renew its identity and attach the bridge
    // before the node starts listening; allow more than the old direct path.
    let deadline = Instant::now() + Duration::from_secs(30);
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
    let key = super::security::load_db_key()?;
    if key.is_none() && super::security::db_looks_encrypted(Path::new(&config.db_path)) {
        return Err("Windows ya no tiene la llave de estos datos.".to_string());
    }
    spawn_node(config, key.as_deref().map(String::as_str))?;
    wait_for_node(&config.base_url)
}

/// Only check for an existing installation on launch. Network and sidecar
/// startup can take tens of seconds and must not stall Rune's event loop.
pub(super) fn start_on_launch(state: &mut State) -> bool {
    match load_managed_config() {
        Ok(None) => return false,
        Ok(Some(config)) => begin_activation(state, Some(config)),
        Err(message) => activation_failed(state, message),
    }
    true
}

pub fn activate_local(state: &mut State) {
    if state.role != crate::Role::CourierAdmin
        || !crate::agency_ops::can(state.agency.role_view, crate::agency_ops::FleetAction::ManageAgency)
        || state.fleet.activating()
        || state.fleet.config.is_some()
        || state.agency.admin_security_pending
    {
        return;
    }
    if !matches!(FleetConfig::from_env(), Ok(None)) {
        state.fleet.action_error = Some("Revisa la configuración del servicio en Administración.".into());
        return;
    }
    match load_managed_config() {
        Ok(existing) => begin_activation(state, existing),
        Err(message) => activation_failed(state, message),
    }
}

fn begin_activation(state: &mut State, existing: Option<ManagedConfig>) {
    let token = state.cloud.token.clone();
    let (sender, receiver) = std::sync::mpsc::channel();
    state.fleet.activation = Some(receiver);
    state.fleet.action_error = None;
    state.fleet.config_error = None;
    state.fleet.status = FleetStatus::Connecting;
    std::thread::spawn(move || {
        let _ = sender.send(prepare_service(existing, token.as_deref()));
    });
}

fn prepare_service(
    existing: Option<ManagedConfig>,
    cloud_token: Option<&str>,
) -> Result<ManagedConfig, String> {
    if let Some(existing) = existing {
        let mut config = migrate_transport(existing)?;
        if config.core_token.is_none()
            && let Some(token) = cloud_token
            && let Ok(registered) = register_with_core(token, &config.node_id, &config.agency_id)
        {
            config.core_token = Some(registered);
            let _ = save_managed_config(&config);
        }
        if super::security::db_looks_encrypted(Path::new(&config.db_path))
            && super::security::load_db_key()?.is_none()
        {
            return Err("Windows ya no tiene la llave de estos datos.".into());
        }
        ensure_running(&config)?;
        return Ok(config);
    }
    let config = create_managed_config(cloud_token)?;
    let key = super::security::load_db_key()?;
    spawn_node(&config, key.as_deref().map(String::as_str))?;
    wait_for_node(&config.base_url)?;
    save_managed_config(&config)?;
    Ok(config)
}

fn activation_failed(state: &mut State, message: String) {
    state.fleet.config_error = Some(message.clone());
    state.fleet.status = FleetStatus::Error(message);
}

pub(super) fn poll_activation(state: &mut State) -> bool {
    use std::sync::mpsc::TryRecvError;
    let Some(receiver) = &state.fleet.activation else { return false };
    let result = match receiver.try_recv() {
        Err(TryRecvError::Empty) => return false,
        Err(TryRecvError::Disconnected) => Err("Se interrumpió el inicio del servicio.".into()),
        Ok(result) => result,
    };
    state.fleet.activation = None;
    match result.and_then(|config| connect_config(state, &config)) {
        Ok(()) => state.agency.admin_security_key_missing = false,
        Err(message) => {
            state.agency.admin_security_key_missing = message == "Windows ya no tiene la llave de estos datos.";
            activation_failed(state, message);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_legacy_root_prefers_the_most_recent_identity() {
        let root = std::env::temp_dir().join(format!(
            "lumon-ot-legacy-test-{}",
            random_hex(6).expect("random")
        ));
        let old = root.join("old");
        let newer = root.join("newer");
        let empty = root.join("empty");
        for (dir, stamp) in [(&old, 1u64), (&newer, 2u64)] {
            let profile = dir.join("default");
            fs::create_dir_all(&profile).expect("mkdir");
            let file = profile.join("tunnel.json");
            fs::write(&file, b"{}").expect("write");
            let handle = OpenOptions::new().write(true).open(&file).expect("open");
            let _ = handle.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(stamp * 60));
        }
        fs::create_dir_all(&empty).expect("mkdir empty");
        let picked = newest_legacy_opentunnel_root(&[empty, old, newer.clone()]);
        assert_eq!(picked, Some(newer));
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(feature = "bundled-sidecar")]
    #[test]
    fn bundled_sidecar_contains_a_windows_fleet_node_binary() {
        let bytes = bundled_sidecar::FLEET_NODE;
        assert!(bytes.len() > 1_000_000, "embedded sidecar is too small");
        assert_eq!(&bytes[..2], b"MZ", "embedded sidecar is not a PE binary");
    }

    #[test]
    fn bundled_sidecar_extracts_once_and_repairs_tampering() {
        let root = std::env::temp_dir().join(format!(
            "lumon-sidecar-test-{}",
            random_hex(6).expect("random")
        ));
        let payload = b"embedded-fleet-node-payload";
        let path = materialize_sidecar_bytes(&root, payload).expect("extract sidecar");
        assert_eq!(fs::read(&path).expect("read sidecar"), payload);
        assert_eq!(
            materialize_sidecar_bytes(&root, payload).expect("cache sidecar"),
            path
        );
        fs::write(&path, b"tampered").expect("tamper sidecar");
        let repaired = materialize_sidecar_bytes(&root, payload).expect("repair sidecar");
        assert_eq!(repaired, path);
        assert_eq!(fs::read(&repaired).expect("read repaired sidecar"), payload);
        assert!(materialize_sidecar_bytes(&root, b"").is_none());
        let _ = fs::remove_dir_all(&root);
    }
}
