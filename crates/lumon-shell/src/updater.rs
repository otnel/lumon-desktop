//! Signed runtime updater for the persistent shell (manifest schema 2).
//!
//! The shell checks `manifest-v2.json` + `manifest-v2.sig` (Ed25519, same key as
//! the legacy updater), downloads the `runtime` artifact, verifies its SHA-256
//! and size, and stages it under the install root. The legacy `manifest.json`
//! schema 1 stays untouched for existing `lumon-desktop.exe` clients.

use std::cmp::Ordering;
use std::env;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::Duration;

use ring::digest::{Context, SHA256};
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::{Deserialize, Serialize};

const UPDATE_PUBLIC_KEY_HEX: &str =
    "fb8aefdf7b4fabe9935e73ee01cd84ce71b0321577c947a579c2f5d59eb31380";
const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/otnel/lumon-desktop/releases/latest/download/manifest-v2.json";
const MAX_MANIFEST_BYTES: usize = 512 * 1024;
const MAX_SIGNATURE_BYTES: usize = 4 * 1024;
const MAX_RUNTIME_BYTES: u64 = 512 * 1024 * 1024;
const MAX_FLEET_BYTES: u64 = 256 * 1024 * 1024;
const MAX_SHELL_BYTES: u64 = 512 * 1024 * 1024;
const STATE_FILE: &str = "runtime-state.json";
const SHELL_FILE: &str = if cfg!(windows) {
    "lumon-shell.exe"
} else {
    "lumon-shell"
};

#[derive(Clone, Debug)]
pub struct PreparedRuntime {
    pub version: String,
    pub path: PathBuf,
    pub sha256: String,
    pub size: u64,
    pub fleet_path: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub enum UpdaterEvent {
    Prepared(PreparedRuntime),
    NoUpdate,
    Error(String),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Artifact {
    url: String,
    sha256: String,
    size: u64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlatformFiles {
    runtime: Artifact,
    #[serde(default)]
    desktop: Option<Artifact>,
    #[serde(default)]
    fleet_node: Option<Artifact>,
    #[serde(default)]
    shell: Option<Artifact>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifestFiles {
    #[serde(rename = "windows-x64")]
    windows_x64: PlatformFiles,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    schema: u32,
    version: String,
    #[serde(default)]
    channel: Option<String>,
    #[serde(default)]
    notes_url: Option<String>,
    files: ManifestFiles,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RuntimeState {
    schema: u32,
    current: Option<String>,
    previous: Option<String>,
    pending: Option<String>,
}

fn hex_nibble(byte: u8) -> Result<u8, String> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err("La firma de actualización no es hexadecimal.".to_string()),
    }
}

fn decode_hex_fixed<const N: usize>(raw: &str) -> Result<[u8; N], String> {
    let value = raw.trim();
    if value.len() != N * 2 {
        return Err("La firma de actualización tiene un tamaño inválido.".to_string());
    }
    let bytes = value.as_bytes();
    let mut out = [0u8; N];
    for index in 0..N {
        let hi = hex_nibble(bytes[index * 2])?;
        let lo = hex_nibble(bytes[index * 2 + 1])?;
        out[index] = (hi << 4) | lo;
    }
    Ok(out)
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn verify_manifest_signature_with_key(
    public_key: &[u8; 32],
    manifest: &[u8],
    signature_hex: &str,
) -> Result<(), String> {
    let signature = decode_hex_fixed::<64>(signature_hex)?;
    UnparsedPublicKey::new(&ED25519, public_key.as_slice())
        .verify(manifest, &signature)
        .map_err(|_| "La firma del manifiesto de actualización no es válida.".to_string())
}

pub fn verify_manifest_signature(manifest: &[u8], signature_hex: &str) -> Result<(), String> {
    let public_key = decode_hex_fixed::<32>(UPDATE_PUBLIC_KEY_HEX)
        .map_err(|_| "La clave pública de actualización no es válida.".to_string())?;
    verify_manifest_signature_with_key(&public_key, manifest, signature_hex)
}

fn valid_url(raw: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(raw) else {
        return false;
    };
    if !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    match url.scheme() {
        "https" => url.host_str().is_some(),
        "http" => matches!(
            url.host_str(),
            Some("127.0.0.1") | Some("localhost") | Some("[::1]")
        ),
        _ => false,
    }
}

fn validate_sha256(raw: &str) -> Result<String, String> {
    let value = raw.trim().to_ascii_lowercase();
    if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("El manifiesto contiene un hash SHA-256 inválido.".to_string());
    }
    Ok(value)
}

fn validate_artifact(artifact: Artifact, label: &str, max: u64) -> Result<Artifact, String> {
    if !valid_url(&artifact.url) {
        return Err(format!("La URL de {label} no es válida."));
    }
    if artifact.size == 0 || artifact.size > max {
        return Err(format!("El tamaño de {label} no es válido."));
    }
    Ok(Artifact {
        url: artifact.url,
        sha256: validate_sha256(&artifact.sha256)?,
        size: artifact.size,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Version {
    major: u64,
    minor: u64,
    patch: u64,
}

impl Version {
    fn parse(raw: &str) -> Result<Self, String> {
        let core = raw.trim().trim_start_matches('v');
        let core = core.split(['-', '+']).next().unwrap_or(core);
        let mut parts = core.split('.');
        let major = parts
            .next()
            .and_then(|p| p.parse().ok())
            .ok_or_else(|| "Versión de manifiesto inválida.".to_string())?;
        let minor = parts
            .next()
            .and_then(|p| p.parse().ok())
            .ok_or_else(|| "Versión de manifiesto inválida.".to_string())?;
        let patch = parts
            .next()
            .and_then(|p| p.parse().ok())
            .ok_or_else(|| "Versión de manifiesto inválida.".to_string())?;
        if parts.next().is_some() {
            return Err("Versión de manifiesto inválida.".to_string());
        }
        Ok(Self {
            major,
            minor,
            patch,
        })
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn parse_v2_manifest(
    bytes: &[u8],
) -> Result<(Version, String, Artifact, Option<Artifact>, Option<Artifact>), String> {
    let manifest: Manifest = serde_json::from_slice(bytes)
        .map_err(|_| "El manifiesto v2 tiene un formato inválido.".to_string())?;
    if manifest.schema != 2 {
        return Err("El manifiesto no usa el esquema 2.".to_string());
    }
    if let Some(channel) = &manifest.channel
        && channel != "stable"
    {
        return Err("El manifiesto pertenece a un canal no compatible.".to_string());
    }
    let version = Version::parse(&manifest.version)?;
    if let Some(notes) = &manifest.notes_url
        && !valid_url(notes)
    {
        return Err("La URL de notas de la versión no es válida.".to_string());
    }
    let runtime = validate_artifact(
        manifest.files.windows_x64.runtime,
        "la runtime",
        MAX_RUNTIME_BYTES,
    )?;
    let fleet_node = manifest
        .files
        .windows_x64
        .fleet_node
        .map(|artifact| validate_artifact(artifact, "Fleet Node", MAX_FLEET_BYTES))
        .transpose()?;
    let shell = manifest
        .files
        .windows_x64
        .shell
        .map(|artifact| validate_artifact(artifact, "la shell", MAX_SHELL_BYTES))
        .transpose()?;
    Ok((version, manifest.version, runtime, fleet_node, shell))
}

fn valid_runtime_version(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= 64
        && version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
        && !version.contains("..")
}

fn install_root() -> Result<PathBuf, String> {
    if let Some(raw) = env::var_os("LUMON_RUNTIME_INSTALL_ROOT") {
        let trimmed = PathBuf::from(raw);
        if !trimmed.as_os_str().is_empty() {
            return Ok(trimmed);
        }
    }
    #[cfg(windows)]
    if let Some(local) = env::var_os("LOCALAPPDATA").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(local).join("Lumon").join("runtimes"));
    }
    if let Some(home) = env::var_os("HOME").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(home).join(".local/share/lumon/runtimes"));
    }
    Err("No se pudo ubicar la carpeta de runtimes.".to_string())
}

fn state_path(root: &Path) -> PathBuf {
    root.join(STATE_FILE)
}

fn read_state(root: &Path) -> RuntimeState {
    fs::read_to_string(state_path(root))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .filter(|state: &RuntimeState| state.schema == 0 || state.schema == 1)
        .map(|mut state| {
            state.schema = 1;
            state
        })
        .unwrap_or_default()
}

fn write_state(root: &Path, state: &RuntimeState) -> Result<(), String> {
    fs::create_dir_all(root)
        .map_err(|e| format!("No se pudo preparar la carpeta de runtimes: {e}"))?;
    let text = serde_json::to_string_pretty(state)
        .map_err(|e| format!("No se pudo serializar el estado de runtimes: {e}"))?;
    let path = state_path(root);
    let temp = root.join(format!("{STATE_FILE}.tmp-{}", std::process::id()));
    {
        let mut file = File::create(&temp)
            .map_err(|e| format!("No se pudo guardar el estado de runtimes: {e}"))?;
        file.write_all(text.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|e| format!("No se pudo guardar el estado de runtimes: {e}"))?;
    }
    #[cfg(windows)]
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&temp, &path)
        .or_else(|_| {
            let _ = fs::remove_file(&temp);
            fs::write(&path, text.as_bytes()).map(|_| ())
        })
        .map_err(|e| format!("No se pudo guardar el estado de runtimes: {e}"))
}

/// Records a successfully committed runtime version (called after the lens completes),
/// clears the previous pointer and removes older runtime versions.
pub fn commit_version(version: &str) -> Result<(), String> {
    let root = install_root()?;
    commit_version_in(&root, version)
}

fn commit_version_in(root: &Path, version: &str) -> Result<(), String> {
    if !valid_runtime_version(version) {
        return Err("Versión de runtime inválida.".to_string());
    }
    let mut state = read_state(root);
    if state.current.as_deref() == Some(version) {
        return Ok(());
    }
    state.current = Some(version.to_string());
    state.previous = None;
    state.pending = None;
    write_state(root, &state)?;
    if let Err(error) = apply_staged_shell(root, version) {
        eprintln!("[shell] no se pudo actualizar lumon-shell.exe para el próximo inicio: {error}");
    }
    prune_old_runtimes(root, version);
    Ok(())
}

/// Installs a verified staged shell binary over the stable `lumon-shell.exe`
/// for the next natural launch. On Windows the running shell executable can be
/// renamed aside, so the update stays in the same window and takes effect when
/// the user next opens the app.
fn apply_staged_shell(root: &Path, version: &str) -> Result<(), String> {
    let source = root.join("versions").join(version).join(SHELL_FILE);
    if !source.is_file() {
        return Ok(());
    }
    let parent = root
        .parent()
        .ok_or_else(|| "No se pudo ubicar la carpeta de instalación.".to_string())?;
    let target = parent.join(SHELL_FILE);
    if target.exists() {
        let backup = parent.join(format!("{SHELL_FILE}.old-{}", std::process::id()));
        let _ = fs::remove_file(&backup);
        fs::rename(&target, &backup)
            .map_err(|e| format!("No se pudo apartar la shell anterior: {e}"))?;
        if let Err(error) = fs::rename(&source, &target) {
            let _ = fs::rename(&backup, &target);
            return Err(format!("No se pudo instalar la shell nueva: {error}"));
        }
        Ok(())
    } else {
        fs::rename(&source, &target)
            .map_err(|e| format!("No se pudo instalar la shell nueva: {e}"))
    }
}

/// Best-effort removal of runtime version directories older than `current`.
/// Newer/staged versions and the active version are preserved. Running
/// executables are locked on Windows; the cleanup is retried on the next
/// startup.
pub fn prune_old_runtimes(root: &Path, current: &str) {
    let Ok(current_version) = Version::parse(current) else {
        return;
    };
    let versions = root.join("versions");
    let Ok(entries) = fs::read_dir(&versions) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() || file_type.is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !valid_runtime_version(&name) {
            continue;
        }
        let Ok(version) = Version::parse(&name) else {
            continue;
        };
        if version >= current_version {
            continue;
        }
        let _ = fs::remove_dir_all(entry.path());
    }
}

/// Verifies runtime (and optional Fleet Node / shell) artifacts and places
/// them in `runtimes/<version>/`.
fn stage_runtime_bytes(
    root: &Path,
    version: &str,
    bytes: &[u8],
    artifact: &Artifact,
    fleet_bytes: Option<&[u8]>,
    fleet_artifact: Option<&Artifact>,
    shell_bytes: Option<&[u8]>,
    shell_artifact: Option<&Artifact>,
) -> Result<PreparedRuntime, String> {
    if !valid_runtime_version(version) {
        return Err("Versión de runtime inválida.".to_string());
    }
    if bytes.len() as u64 != artifact.size {
        return Err("El tamaño del runtime descargado no coincide con el manifiesto.".to_string());
    }
    let mut context = Context::new(&SHA256);
    context.update(bytes);
    let digest = hex_encode(context.finish().as_ref());
    if digest != artifact.sha256 {
        return Err("El hash SHA-256 del runtime no coincide con el manifiesto.".to_string());
    }
    let dir = root.join("versions").join(version);
    fs::create_dir_all(&dir)
        .map_err(|e| format!("No se pudo crear la carpeta del runtime: {e}"))?;
    let file_name = if cfg!(windows) {
        "lumon-runtime.exe"
    } else {
        "lumon-runtime"
    };
    let final_path = write_verified_artifact(&dir, file_name, bytes)?;
    let fleet_path = match (fleet_bytes, fleet_artifact) {
        (Some(bytes), Some(artifact)) => {
            if bytes.len() as u64 != artifact.size {
                return Err(
                    "El tamaño del Fleet Node descargado no coincide con el manifiesto."
                        .to_string(),
                );
            }
            let mut context = Context::new(&SHA256);
            context.update(bytes);
            if hex_encode(context.finish().as_ref()) != artifact.sha256 {
                return Err(
                    "El hash SHA-256 del Fleet Node no coincide con el manifiesto.".to_string(),
                );
            }
            let fleet_name = if cfg!(windows) {
                "fleet-node.exe"
            } else {
                "fleet-node"
            };
            Some(write_verified_artifact(&dir, fleet_name, bytes)?)
        }
        _ => None,
    };
    if let (Some(bytes), Some(artifact)) = (shell_bytes, shell_artifact) {
        if bytes.len() as u64 != artifact.size {
            return Err(
                "El tamaño de la shell descargada no coincide con el manifiesto.".to_string(),
            );
        }
        let mut context = Context::new(&SHA256);
        context.update(bytes);
        if hex_encode(context.finish().as_ref()) != artifact.sha256 {
            return Err(
                "El hash SHA-256 de la shell no coincide con el manifiesto.".to_string(),
            );
        }
        write_verified_artifact(&dir, SHELL_FILE, bytes)?;
    }
    let mut state = read_state(root);
    state.pending = Some(version.to_string());
    write_state(root, &state)?;
    Ok(PreparedRuntime {
        version: version.to_string(),
        path: final_path,
        sha256: digest,
        size: artifact.size,
        fleet_path,
    })
}

fn write_verified_artifact(dir: &Path, file_name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let final_path = dir.join(file_name);
    let temp_path = dir.join(format!("{file_name}.tmp-{}", std::process::id()));
    {
        let mut file = File::create(&temp_path)
            .map_err(|e| format!("No se pudo escribir el artefacto descargado: {e}"))?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| format!("No se pudo escribir el artefacto descargado: {e}"))?;
    }
    #[cfg(windows)]
    if final_path.exists() {
        let _ = fs::remove_file(&final_path);
    }
    fs::rename(&temp_path, &final_path)
        .map_err(|e| format!("No se pudo instalar el artefacto descargado: {e}"))?;
    Ok(final_path)
}

fn fetch_bytes(
    client: &reqwest::blocking::Client,
    url: &str,
    max: usize,
) -> Result<Vec<u8>, String> {
    let response = client
        .get(url)
        .send()
        .map_err(|e| format!("No se pudo descargar {url}: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "HTTP {} al descargar {url}",
            response.status().as_u16()
        ));
    }
    if let Some(len) = response.content_length()
        && len > max as u64
    {
        return Err("La descarga excede el tamaño permitido.".to_string());
    }
    let mut bytes = Vec::new();
    response
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("No se pudo leer {url}: {e}"))?;
    if bytes.len() > max {
        return Err("La descarga excede el tamaño permitido.".to_string());
    }
    Ok(bytes)
}

/// Runs one synchronous signed update check and stages a newer runtime.
/// Intended to run on a background thread owned by the shell.
pub fn check_and_prepare(current_version: &str) -> Result<Option<PreparedRuntime>, String> {
    static TLS_ONCE: std::sync::Once = std::sync::Once::new();
    TLS_ONCE.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
    let manifest_url = env::var("LUMON_SHELL_MANIFEST_URL")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_MANIFEST_URL.to_string());
    if !valid_url(&manifest_url) {
        return Err("La URL del manifiesto no es válida.".to_string());
    }
    let signature_url = if let Some(prefix) = manifest_url.strip_suffix("manifest-v2.json") {
        format!("{prefix}manifest-v2.sig")
    } else {
        format!("{manifest_url}.sig")
    };
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|e| format!("No se pudo crear el cliente HTTP: {e}"))?;
    let manifest_bytes = fetch_bytes(&client, &manifest_url, MAX_MANIFEST_BYTES)?;
    let signature_bytes = fetch_bytes(&client, &signature_url, MAX_SIGNATURE_BYTES)?;
    let signature = std::str::from_utf8(&signature_bytes)
        .map_err(|_| "La firma del manifiesto no es UTF-8.".to_string())?;
    verify_manifest_signature(&manifest_bytes, signature)?;
    let (remote_version, version_text, runtime, fleet_node, shell) =
        parse_v2_manifest(&manifest_bytes)?;
    let root = install_root()?;
    let installed = read_state(&root)
        .current
        .as_deref()
        .and_then(|version| Version::parse(version).ok());
    let mut current = Version::parse(current_version)?;
    if let Some(installed) = installed
        && installed > current
    {
        current = installed;
    }
    if remote_version <= current {
        return Ok(None);
    }
    let bytes = fetch_bytes(&client, &runtime.url, runtime.size as usize)?;
    let fleet_bytes = match &fleet_node {
        Some(artifact) => Some(fetch_bytes(&client, &artifact.url, artifact.size as usize)?),
        None => None,
    };
    let shell_target = root.parent().map(|parent| parent.join(SHELL_FILE));
    let shell_needs_update = match (&shell, &shell_target) {
        (Some(artifact), Some(target)) => !file_matches_sha256(target, &artifact.sha256),
        _ => false,
    };
    let shell_bytes = match (&shell, shell_needs_update) {
        (Some(artifact), true) => Some(fetch_bytes(
            &client,
            &artifact.url,
            artifact.size as usize,
        )?),
        _ => None,
    };
    let staged_shell = if shell_needs_update { shell.as_ref() } else { None };
    stage_runtime_bytes(
        &root,
        &version_text,
        &bytes,
        &runtime,
        fleet_bytes.as_deref(),
        fleet_node.as_ref(),
        shell_bytes.as_deref(),
        staged_shell,
    )
    .map(Some)
}

fn file_matches_sha256(path: &Path, expected: &str) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut context = Context::new(&SHA256);
    let mut buffer = [0u8; 64 * 1024];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => context.update(&buffer[..read]),
            Err(_) => return false,
        }
    }
    hex_encode(context.finish().as_ref()) == expected
}

/// Path of the last committed runtime version, if installed.
pub fn active_runtime_path() -> Option<PathBuf> {
    let root = install_root().ok()?;
    let state = read_state(&root);
    let version = state.current?;
    if !valid_runtime_version(&version) {
        return None;
    }
    prune_old_runtimes(&root, &version);
    let file_name = if cfg!(windows) {
        "lumon-runtime.exe"
    } else {
        "lumon-runtime"
    };
    let path = root.join("versions").join(version).join(file_name);
    path.is_file().then_some(path)
}

/// Spawns the updater check on a background thread and reports through `tx`.
pub fn start_check(current_version: &'static str, tx: Sender<UpdaterEvent>) {
    let _ = std::thread::Builder::new()
        .name("lumon-shell-updater".to_string())
        .spawn(move || {
            let event = match check_and_prepare(current_version) {
                Ok(Some(prepared)) => UpdaterEvent::Prepared(prepared),
                Ok(None) => UpdaterEvent::NoUpdate,
                Err(error) => UpdaterEvent::Error(error),
            };
            let _ = tx.send(event);
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    fn test_key() -> (Ed25519KeyPair, [u8; 32]) {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).expect("pkcs8");
        let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).expect("keypair");
        let public: [u8; 32] = pair.public_key().as_ref().try_into().expect("32-byte key");
        (pair, public)
    }

    fn manifest_v2(version: &str, bytes: &[u8]) -> Vec<u8> {
        let mut ctx = Context::new(&SHA256);
        ctx.update(bytes);
        let sha = hex_encode(ctx.finish().as_ref());
        serde_json::to_vec(&serde_json::json!({
            "schema": 2,
            "version": version,
            "channel": "stable",
            "files": {
                "windows-x64": {
                    "runtime": {
                        "url": "http://127.0.0.1:9/lumon-runtime.exe",
                        "sha256": sha,
                        "size": bytes.len(),
                    }
                }
            }
        }))
        .expect("manifest json")
    }

    #[test]
    fn signature_verification_accepts_only_matching_key_and_bytes() {
        let (pair, public) = test_key();
        let bytes = manifest_v2("0.3.0", b"runtime-bytes");
        let signature = hex_encode(pair.sign(&bytes).as_ref());
        verify_manifest_signature_with_key(&public, &bytes, &signature).expect("valid signature");
        assert!(verify_manifest_signature_with_key(&public, b"tampered", &signature).is_err());
        let (_, other_public) = test_key();
        assert!(verify_manifest_signature_with_key(&other_public, &bytes, &signature).is_err());
        assert!(verify_manifest_signature(&bytes, &signature).is_err());
    }

    #[test]
    fn v2_manifest_requires_runtime_and_compares_versions() {
        let bytes = manifest_v2("0.3.0", b"runtime");
        let (version, text, artifact, fleet, shell) =
            parse_v2_manifest(&bytes).expect("valid v2 manifest");
        assert_eq!(version, Version::parse("0.3.0").unwrap());
        assert_eq!(text, "0.3.0");
        assert_eq!(artifact.size, 7);
        assert!(fleet.is_none());
        assert!(shell.is_none());
        assert!(version > Version::parse("0.2.2").unwrap());
        assert!(Version::parse("0.2.2").unwrap() < version);
        let schema_one = br#"{"schema":1,"version":"0.3.0","files":{"windows-x64":{"desktop":{"url":"https://example.test/a","sha256":"00","size":1},"fleetNode":{"url":"https://example.test/b","sha256":"00","size":1}}}}"#;
        assert!(parse_v2_manifest(schema_one).is_err());
    }

    #[test]
    fn staging_verifies_hash_and_size_and_writes_version_dir() {
        let (pair, public) = test_key();
        let _ = public;
        let _ = pair;
        let root = env::temp_dir().join(format!(
            "lumon-shell-updater-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let bytes = b"runtime-payload";
        let manifest_bytes = manifest_v2("0.3.0", bytes);
        let (_, version, artifact, fleet, shell) = parse_v2_manifest(&manifest_bytes).unwrap();
        assert!(fleet.is_none());
        assert!(shell.is_none());
        let prepared =
            stage_runtime_bytes(&root, &version, bytes, &artifact, None, None, None, None)
                .expect("staged");
        assert!(prepared.path.is_file());
        assert_eq!(prepared.sha256, artifact.sha256);
        assert_eq!(read_state(&root).pending.as_deref(), Some("0.3.0"));
        // Wrong size and wrong hash are rejected without touching the installed file.
        assert!(stage_runtime_bytes(
            &root,
            &version,
            b"short",
            &artifact,
            None,
            None,
            None,
            None
        )
        .is_err());
        let mut bad = artifact.clone();
        bad.sha256 = "0".repeat(64);
        assert!(stage_runtime_bytes(
            &root, &version, bytes, &bad, None, None, None, None
        )
        .is_err());
        // Committing prunes older runtime versions and clears previous, while
        // preserving staged newer generations.
        let old_dir = root.join("versions").join("0.2.2");
        let newer_dir = root.join("versions").join("0.4.0");
        fs::create_dir_all(&old_dir).unwrap();
        fs::create_dir_all(&newer_dir).unwrap();
        commit_version_in(&root, &version).unwrap();
        assert!(!old_dir.exists());
        assert!(newer_dir.is_dir());
        let state = read_state(&root);
        assert_eq!(state.current.as_deref(), Some("0.3.0"));
        assert_eq!(state.previous, None);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn committed_shell_artifact_replaces_launcher_for_next_start() {
        let base = env::temp_dir().join(format!(
            "lumon-shell-self-update-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let root = base.join("runtimes");
        fs::create_dir_all(&root).unwrap();
        let old_shell = base.join(SHELL_FILE);
        fs::write(&old_shell, b"old-shell").unwrap();
        let runtime_bytes = b"runtime";
        let shell_bytes = b"new-shell";
        let mut runtime_ctx = Context::new(&SHA256);
        runtime_ctx.update(runtime_bytes);
        let runtime_digest = runtime_ctx.finish();
        let artifact = Artifact {
            url: "https://example.test/lumon-runtime.exe".to_string(),
            sha256: hex_encode(runtime_digest.as_ref()),
            size: runtime_bytes.len() as u64,
        };
        let mut shell_ctx = Context::new(&SHA256);
        shell_ctx.update(shell_bytes);
        let shell_digest = shell_ctx.finish();
        let shell_artifact = Artifact {
            url: "https://example.test/lumon-shell.exe".to_string(),
            sha256: hex_encode(shell_digest.as_ref()),
            size: shell_bytes.len() as u64,
        };
        stage_runtime_bytes(
            &root,
            "0.3.4",
            runtime_bytes,
            &artifact,
            None,
            None,
            Some(shell_bytes),
            Some(&shell_artifact),
        )
        .unwrap();
        assert_eq!(fs::read(&old_shell).unwrap(), b"old-shell");
        commit_version_in(&root, "0.3.4").unwrap();
        assert_eq!(fs::read(&old_shell).unwrap(), b"new-shell");
        let backups: Vec<_> = fs::read_dir(&base)
            .unwrap()
            .flatten()
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(&format!("{SHELL_FILE}.old-"))
            })
            .collect();
        assert_eq!(backups.len(), 1);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn version_validation_rejects_path_traversal() {
        assert!(valid_runtime_version("0.3.0"));
        assert!(!valid_runtime_version("../0.3.0"));
        assert!(!valid_runtime_version("a/b"));
        assert!(!valid_runtime_version(""));
    }
}
