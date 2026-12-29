//! Background sync of the persistent shell binary from the signed
//! `manifest-v2` release. This lets an in-window runtime update replace an
//! older `lumon-shell.exe` for the next natural launch (renaming the running
//! executable aside) without closing the current window.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ring::digest::{Context, SHA256};
use serde::Deserialize;

const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/otnel/lumon-desktop/releases/latest/download/manifest-v2.json";
const MAX_MANIFEST_BYTES: usize = 512 * 1024;
const MAX_SIGNATURE_BYTES: usize = 4 * 1024;
const MAX_SHELL_BYTES: usize = 512 * 1024 * 1024;

#[derive(Deserialize)]
struct Artifact {
    url: String,
    sha256: String,
    size: u64,
}

#[derive(Deserialize)]
struct PlatformFiles {
    shell: Artifact,
}

#[derive(Deserialize)]
struct ManifestFiles {
    #[serde(rename = "windows-x64")]
    windows_x64: PlatformFiles,
}

#[derive(Deserialize)]
struct ManifestV2 {
    schema: u32,
    version: String,
    #[serde(default)]
    channel: Option<String>,
    files: ManifestFiles,
}

fn shell_file_name() -> &'static str {
    if cfg!(windows) {
        "lumon-shell.exe"
    } else {
        "lumon-shell"
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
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

fn fetch_limited(
    client: &reqwest::blocking::Client,
    url: &str,
    limit: usize,
    timeout: Duration,
) -> Result<Vec<u8>, String> {
    let response = client
        .get(url)
        .timeout(timeout)
        .send()
        .map_err(|_| "No se pudo consultar el manifiesto v2.".to_string())?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("El manifiesto v2 respondió HTTP {status}."));
    }
    if let Some(length) = response.content_length()
        && length > limit as u64
    {
        return Err("La respuesta del manifiesto v2 es demasiado grande.".to_string());
    }
    let mut bytes = Vec::new();
    response
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "No se pudo leer el manifiesto v2.".to_string())?;
    if bytes.len() > limit {
        return Err("La respuesta del manifiesto v2 es demasiado grande.".to_string());
    }
    Ok(bytes)
}

fn sha256_file(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut context = Context::new(&SHA256);
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        context.update(&buffer[..read]);
    }
    Some(hex_encode(context.finish().as_ref()))
}

fn install_root_for_runtime() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let version_dir = exe.parent()?;
    let versions_dir = version_dir.parent()?;
    if versions_dir.file_name()? != "versions" {
        return None;
    }
    let runtimes_dir = versions_dir.parent()?;
    if runtimes_dir.file_name()? != "runtimes" {
        return None;
    }
    Some(runtimes_dir.parent()?.to_path_buf())
}

/// Replaces the stable shell executable with the signed artifact for this
/// runtime version when needed. Never touches a running window; the new binary
/// is used on the next normal launch.
pub fn sync_shell_binary() {
    let _ = try_sync();
}

fn try_sync() -> Result<(), String> {
    let Some(install_root) = install_root_for_runtime() else {
        return Ok(());
    };
    let target = install_root.join(shell_file_name());
    if !target.is_file() {
        return Ok(());
    }
    let manifest_url = crate::dev_env::var("LUMON_SHELL_MANIFEST_URL")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_MANIFEST_URL.to_string());
    if !valid_url(&manifest_url) {
        return Err("La URL del manifiesto v2 no es válida.".to_string());
    }
    let signature_url = if let Some(prefix) = manifest_url.strip_suffix("manifest-v2.json") {
        format!("{prefix}manifest-v2.sig")
    } else {
        format!("{manifest_url}.sig")
    };
    static TLS_ONCE: std::sync::Once = std::sync::Once::new();
    TLS_ONCE.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|_| "No se pudo iniciar el cliente de sincronización.".to_string())?;
    let manifest_bytes = fetch_limited(
        &client,
        &manifest_url,
        MAX_MANIFEST_BYTES,
        Duration::from_secs(20),
    )?;
    let signature_bytes = fetch_limited(
        &client,
        &signature_url,
        MAX_SIGNATURE_BYTES,
        Duration::from_secs(15),
    )?;
    let signature = std::str::from_utf8(&signature_bytes)
        .map_err(|_| "La firma del manifiesto v2 no es UTF-8.".to_string())?;
    crate::updater::verify_shell_manifest_signature(&manifest_bytes, signature)?;
    let manifest: ManifestV2 = serde_json::from_slice(&manifest_bytes)
        .map_err(|_| "El manifiesto v2 tiene un formato inválido.".to_string())?;
    if manifest.schema != 2 {
        return Err("El manifiesto no usa el esquema 2.".to_string());
    }
    if let Some(channel) = &manifest.channel
        && channel != "stable"
    {
        return Err("El manifiesto pertenece a un canal no compatible.".to_string());
    }
    // Only sync the shell matching this runtime version; newer shell code is
    // handled by the shell updater itself once the new shell is active.
    if manifest.version != env!("CARGO_PKG_VERSION") {
        return Ok(());
    }
    let artifact = manifest.files.windows_x64.shell;
    if !valid_url(&artifact.url)
        || artifact.size == 0
        || artifact.size as usize > MAX_SHELL_BYTES
        || artifact.sha256.len() != 64
        || !artifact.sha256.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("El artefacto shell del manifiesto v2 no es válido.".to_string());
    }
    let expected = artifact.sha256.to_ascii_lowercase();
    if sha256_file(&target).as_deref() == Some(expected.as_str()) {
        return Ok(());
    }
    let bytes = fetch_limited(
        &client,
        &artifact.url,
        artifact.size as usize,
        Duration::from_secs(300),
    )?;
    if bytes.len() as u64 != artifact.size {
        return Err("El tamaño de la shell descargada no coincide.".to_string());
    }
    let mut context = Context::new(&SHA256);
    context.update(&bytes);
    if hex_encode(context.finish().as_ref()) != expected {
        return Err("El hash SHA-256 de la shell descargada no coincide.".to_string());
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let temp = install_root.join(format!(".lumon-shell-sync-{}-{nanos}.tmp", std::process::id()));
    {
        let mut file = File::create(&temp)
            .map_err(|_| "No se pudo escribir la shell descargada.".to_string())?;
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|_| "No se pudo escribir la shell descargada.".to_string())?;
    }
    let backup = install_root.join(format!(
        "{}.old-{}-{nanos}",
        shell_file_name(),
        std::process::id()
    ));
    if fs::rename(&target, &backup).is_err() {
        let _ = fs::remove_file(&temp);
        return Err("No se pudo apartar la shell en ejecución.".to_string());
    }
    if fs::rename(&temp, &target).is_err() {
        let _ = fs::rename(&backup, &target);
        let _ = fs::remove_file(&temp);
        return Err("No se pudo instalar la shell nueva.".to_string());
    }
    eprintln!(
        "[runtime] shell {} preparada para el próximo inicio",
        manifest.version
    );
    Ok(())
}
