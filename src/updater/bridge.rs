//! Persistent-shell bridge and launcher helpers.
//!
//! Existing installations run the full desktop app from `versions/<version>/`.
//! The bridge release installs the stable `lumon-shell.exe` plus the initial
//! versioned runtime from the signed `manifest-v2`, replaces the root launcher
//! and hands off to the persistent shell once. After that, updates hot-swap
//! runtimes inside the same shell window.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::blocking::Client;
use ring::digest::{Context, SHA256};
use serde::Deserialize;

use super::manifest::{MAX_MANIFEST_BYTES, MAX_SIGNATURE_BYTES, Version};
use super::verify::{hex_encode, verify_manifest_signature};
use super::install;

const DEFAULT_V2_MANIFEST_URL: &str =
    "https://github.com/otnel/lumon-desktop/releases/latest/download/manifest-v2.json";
const MAX_SHELL_BYTES: u64 = 512 * 1024 * 1024;
const MAX_RUNTIME_BYTES: u64 = 512 * 1024 * 1024;
const MAX_FLEET_BYTES: u64 = 256 * 1024 * 1024;
const SHELL_FILE: &str = if cfg!(windows) {
    "lumon-shell.exe"
} else {
    "lumon-shell"
};
const RUNTIME_FILE: &str = if cfg!(windows) {
    "lumon-runtime.exe"
} else {
    "lumon-runtime"
};
const FLEET_FILE: &str = if cfg!(windows) {
    "fleet-node.exe"
} else {
    "fleet-node"
};
const RUNTIME_STATE_FILE: &str = "runtime-state.json";
const RUNTIMES_DIR: &str = "runtimes";

#[derive(Clone, Debug, Deserialize)]
struct Artifact {
    url: String,
    sha256: String,
    size: u64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlatformFiles {
    shell: Artifact,
    runtime: Artifact,
    #[serde(default)]
    fleet_node: Option<Artifact>,
}

#[derive(Clone, Debug, Deserialize)]
struct ManifestFiles {
    #[serde(rename = "windows-x64")]
    windows_x64: PlatformFiles,
}

#[derive(Clone, Debug, Deserialize)]
struct ManifestV2 {
    schema: u32,
    version: String,
    #[serde(default)]
    channel: Option<String>,
    files: ManifestFiles,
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

fn validate_artifact(artifact: &mut Artifact, label: &str, max: u64) -> Result<(), String> {
    if !valid_url(&artifact.url) {
        return Err(format!("La URL de {label} no es válida."));
    }
    if artifact.size == 0 || artifact.size > max {
        return Err(format!("El tamaño de {label} no es válido."));
    }
    artifact.sha256 = validate_sha256(&artifact.sha256)?;
    Ok(())
}

fn install_tls() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

fn fetch_limited(client: &Client, url: &str, limit: usize, timeout: Duration) -> Result<Vec<u8>, String> {
    let response = client
        .get(url)
        .timeout(timeout)
        .send()
        .map_err(|_| "No se pudo consultar el manifiesto de actualización.".to_string())?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("El servidor de actualizaciones respondió HTTP {status}."));
    }
    if let Some(length) = response.content_length()
        && length > limit as u64
    {
        return Err("La respuesta del manifiesto es demasiado grande.".to_string());
    }
    let mut buffer = Vec::new();
    response
        .take(limit as u64 + 1)
        .read_to_end(&mut buffer)
        .map_err(|_| "No se pudo leer el manifiesto de actualización.".to_string())?;
    if buffer.len() > limit {
        return Err("La respuesta del manifiesto es demasiado grande.".to_string());
    }
    Ok(buffer)
}

fn download_verified(client: &Client, artifact: &Artifact, destination: &Path, label: &str) -> Result<(), String> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|_| format!("No se pudo crear la carpeta de {label}."))?;
    }
    let temp = destination.with_file_name(format!(
        "{}.tmp-{}",
        destination
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "download".to_string()),
        std::process::id()
    ));
    let mut response = client
        .get(&artifact.url)
        .timeout(Duration::from_secs(300))
        .send()
        .map_err(|_| format!("No se pudo descargar {label}."))?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        let _ = fs::remove_file(&temp);
        return Err(format!("La descarga de {label} respondió HTTP {status}."));
    }
    let mut file = File::create(&temp).map_err(|_| format!("No se pudo preparar {label}."))?;
    let mut hasher = Context::new(&SHA256);
    let mut buffer = [0u8; 64 * 1024];
    let mut size = 0u64;
    loop {
        let read = match response.read(&mut buffer) {
            Ok(read) => read,
            Err(_) => {
                let _ = fs::remove_file(&temp);
                return Err(format!("Se interrumpió la descarga de {label}."));
            }
        };
        if read == 0 {
            break;
        }
        size = size.saturating_add(read as u64);
        if size > artifact.size {
            let _ = fs::remove_file(&temp);
            return Err(format!("La descarga de {label} excede el tamaño del manifiesto."));
        }
        hasher.update(&buffer[..read]);
        if file.write_all(&buffer[..read]).is_err() {
            let _ = fs::remove_file(&temp);
            return Err(format!("No se pudo guardar {label}."));
        }
    }
    if file.sync_all().is_err() || size != artifact.size {
        let _ = fs::remove_file(&temp);
        return Err(format!("El tamaño de {label} no coincide con el manifiesto."));
    }
    if hex_encode(hasher.finish().as_ref()) != artifact.sha256 {
        let _ = fs::remove_file(&temp);
        return Err(format!("La verificación SHA-256 de {label} falló."));
    }
    #[cfg(windows)]
    if destination.exists() {
        let _ = fs::remove_file(destination);
    }
    fs::rename(&temp, destination).map_err(|_| {
        let _ = fs::remove_file(&temp);
        format!("No se pudo instalar {label}.")
    })
}

/// Whether the install root already contains a complete persistent shell
/// layout (`lumon-shell.exe` plus the committed runtime).
pub(super) fn shell_layout_ready(root: &Path) -> bool {
    if !root.join(SHELL_FILE).is_file() {
        return false;
    }
    let runtime_root = root.join(RUNTIMES_DIR);
    let Ok(text) = fs::read_to_string(runtime_root.join(RUNTIME_STATE_FILE)) else {
        return false;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return false;
    };
    let Some(version) = value.get("current").and_then(|value| value.as_str()) else {
        return false;
    };
    if Version::parse(version).is_err() {
        return false;
    }
    runtime_root
        .join("versions")
        .join(version)
        .join(RUNTIME_FILE)
        .is_file()
}

pub(super) fn spawn_shell(root: &Path, args: &[OsString]) -> Result<(), String> {
    let exe = root.join(SHELL_FILE);
    if !exe.is_file() {
        return Err("No se encontró LUMON Shell.".to_string());
    }
    install::spawn_detached(&exe, args.iter().cloned()).map(|_| ())
}

/// Removes legacy `versions/<semver>/` directories and abandoned staging
/// downloads once the persistent shell owns the installation.
pub(super) fn cleanup_legacy_layout(root: &Path) {
    let versions = root.join("versions");
    if let Ok(entries) = fs::read_dir(&versions) {
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if !file_type.is_dir() || file_type.is_symlink() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if Version::parse(&name).is_ok() {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
    let _ = fs::remove_dir(&versions);
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("lumon-shell.exe.old-")
                || name.starts_with("lumon-shell.exe.tmp-")
            {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    let staging = root.join("staging");
    if let Ok(entries) = fs::read_dir(&staging) {
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            let path = entry.path();
            let _ = if file_type.is_dir() {
                fs::remove_dir_all(&path)
            } else {
                fs::remove_file(&path)
            };
        }
    }
    let _ = fs::remove_dir(&staging);
}

/// Called from `main` for versioned desktop launches. Returns true when this
/// process has handed off to the persistent shell and should exit.
pub(super) fn bridge_from_running_version(app_args: &[OsString]) -> bool {
    if crate::dev_env::var("LUMON_BRIDGE_DISABLE").is_some() {
        return false;
    }
    let Some((root, run_version, _exe)) = install::version_under_any_root() else {
        return false;
    };
    if !root.join("update-state.json").is_file() {
        return false;
    }
    if shell_layout_ready(&root) {
        return match spawn_shell(&root, app_args) {
            Ok(()) => true,
            Err(error) => {
                install::log_line(&root, &format!("shell launch failed: {error}"));
                false
            }
        };
    }
    match migrate_to_shell(&root, &run_version, app_args) {
        Ok(()) => true,
        Err(error) => {
            install::log_line(&root, &format!("shell migration failed: {error}"));
            false
        }
    }
}

fn migrate_to_shell(root: &Path, run_version: &str, app_args: &[OsString]) -> Result<(), String> {
    let manifest_url = crate::dev_env::var("LUMON_SHELL_MANIFEST_URL")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_V2_MANIFEST_URL.to_string());
    if !valid_url(&manifest_url) {
        return Err("La URL del manifiesto v2 no es válida.".to_string());
    }
    let signature_url = if let Some(prefix) = manifest_url.strip_suffix("manifest-v2.json") {
        format!("{prefix}manifest-v2.sig")
    } else {
        format!("{manifest_url}.sig")
    };
    install_tls();
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .map_err(|_| "No se pudo iniciar el cliente de actualizaciones.".to_string())?;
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
    verify_manifest_signature(&manifest_bytes, signature)?;
    let mut manifest: ManifestV2 = serde_json::from_slice(&manifest_bytes)
        .map_err(|_| "El manifiesto v2 tiene un formato inválido.".to_string())?;
    if manifest.schema != 2 {
        return Err("El manifiesto no usa el esquema 2.".to_string());
    }
    if let Some(channel) = &manifest.channel
        && channel != "stable"
    {
        return Err("El manifiesto pertenece a un canal no compatible.".to_string());
    }
    let remote_version = Version::parse(&manifest.version)?;
    let local_version = Version::parse(env!("CARGO_PKG_VERSION"))?;
    if remote_version < local_version {
        return Err("El manifiesto v2 es más antiguo que la aplicación.".to_string());
    }
    let version = remote_version.to_string();
    validate_artifact(&mut manifest.files.windows_x64.shell, "la shell", MAX_SHELL_BYTES)?;
    validate_artifact(
        &mut manifest.files.windows_x64.runtime,
        "el runtime",
        MAX_RUNTIME_BYTES,
    )?;
    if let Some(fleet) = manifest.files.windows_x64.fleet_node.as_mut() {
        validate_artifact(fleet, "Fleet Node", MAX_FLEET_BYTES)?;
    }

    let shell_path = root.join(SHELL_FILE);
    download_verified(
        &client,
        &manifest.files.windows_x64.shell,
        &shell_path,
        "la shell",
    )?;
    let runtime_dir = root.join("runtimes").join("versions").join(&version);
    download_verified(
        &client,
        &manifest.files.windows_x64.runtime,
        &runtime_dir.join(RUNTIME_FILE),
        "el runtime",
    )?;
    if let Some(fleet) = &manifest.files.windows_x64.fleet_node {
        download_verified(&client, fleet, &runtime_dir.join(FLEET_FILE), "Fleet Node")?;
    }
    write_runtime_state(root, &version)?;

    // Replace the stable root launcher with this bridge-capable binary so future
    // launches go straight to the persistent shell. Failure here is not fatal:
    // the old launcher will run this bridge again on the next launch and it
    // forwards to the now-installed shell.
    if let Ok(current) = std::env::current_exe() {
        let target = root.join(install::DESKTOP_FILE);
        let temp = root.join(format!(
            "{}.tmp-{}",
            install::DESKTOP_FILE,
            std::process::id()
        ));
        if fs::copy(&current, &temp).is_ok() {
            #[cfg(windows)]
            if target.exists() {
                let _ = fs::remove_file(&target);
            }
            if fs::rename(&temp, &target).is_err() {
                let _ = fs::remove_file(&temp);
                install::log_line(root, "could not replace the root launcher; retrying next launch");
            }
        }
    }

    // Mark this bridge release as confirmed so the legacy state cannot roll it
    // back, then remove older legacy version directories.
    install::confirm_launch();
    let _ = run_version;
    spawn_shell(root, app_args)?;
    install::log_line(root, &format!("migrated install to persistent shell with runtime {version}"));
    Ok(())
}

fn write_runtime_state(root: &Path, version: &str) -> Result<(), String> {
    let runtime_root = root.join(RUNTIMES_DIR);
    fs::create_dir_all(&runtime_root)
        .map_err(|_| "No se pudo preparar la carpeta de runtimes.".to_string())?;
    let state = serde_json::json!({
        "schema": 1,
        "current": version,
        "previous": null,
        "pending": null,
    });
    let text = serde_json::to_string_pretty(&state)
        .map_err(|_| "No se pudo preparar el estado del runtime.".to_string())?;
    let path = runtime_root.join(RUNTIME_STATE_FILE);
    let temp = runtime_root.join(format!(
        "{RUNTIME_STATE_FILE}.tmp-{}",
        std::process::id()
    ));
    {
        let mut file = File::create(&temp)
            .map_err(|_| "No se pudo guardar el estado del runtime.".to_string())?;
        file.write_all(text.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|_| "No se pudo guardar el estado del runtime.".to_string())?;
    }
    #[cfg(windows)]
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&temp, &path).map_err(|_| "No se pudo guardar el estado del runtime.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_layout_requires_shell_and_committed_runtime() {
        let root = std::env::temp_dir().join(format!(
            "lumon-bridge-layout-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        assert!(!shell_layout_ready(&root));
        fs::write(root.join(SHELL_FILE), b"shell").unwrap();
        assert!(!shell_layout_ready(&root));
        let runtime_root = root.join("runtimes");
        let runtime_dir = runtime_root.join("versions").join("0.3.2");
        fs::create_dir_all(&runtime_dir).unwrap();
        fs::write(runtime_dir.join(RUNTIME_FILE), b"runtime").unwrap();
        assert!(!shell_layout_ready(&root));
        let runtime_state = runtime_root.join(RUNTIME_STATE_FILE);
        fs::write(
            &runtime_state,
            r#"{"schema":1,"current":"0.3.2","previous":null,"pending":null}"#,
        )
        .unwrap();
        assert!(shell_layout_ready(&root));
        let legacy = root.join("versions").join("0.3.1");
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("lumon-desktop.exe"), b"old").unwrap();
        cleanup_legacy_layout(&root);
        assert!(!legacy.exists());
        assert!(shell_layout_ready(&root));
        let _ = fs::remove_dir_all(&root);
    }
}
