//! Versioned install layout, atomic update state, launcher/helper modes and
//! startup rollback.
//!
//! Layout (Windows `%LOCALAPPDATA%\Lumon`, override `LUMON_UPDATE_INSTALL_ROOT`
//! for development/tests):
//!
//! ```text
//! lumon-desktop.exe            stable launcher (reads update-state.json)
//! update-state.json            current / previous / pending / health
//! versions/<version>/          lumon-desktop.exe + fleet-node.exe
//! staging/                     verified downloads before activation
//! ```
//!
//! The running app lives in `versions/<version>/`. On next launch the launcher
//! reads `update-state.json`; a pending version that exited before confirming
//! setup is rolled back to `previous`.

use std::env;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::manifest::{Artifact, UpdateInfo, Version};
use super::state::UpdaterStatus;
use super::verify::sha256_file;
use crate::State;

pub const DESKTOP_FILE: &str = if cfg!(windows) {
    "lumon-desktop.exe"
} else {
    "lumon-desktop"
};
pub const FLEET_FILE: &str = if cfg!(windows) {
    "fleet-node.exe"
} else {
    "fleet-node"
};

const STATE_FILE: &str = "update-state.json";
const HELPER_FLAG: &str = "--update-helper";
const LOG_FILE: &str = "update.log";

static STAGING_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug)]
pub struct PreparedUpdate {
    pub info: UpdateInfo,
    pub root: String,
    pub staging: String,
}

#[derive(Clone, Debug)]
pub struct CommitResult {
    pub version: String,
    pub version_exe: PathBuf,
    pub root: PathBuf,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct InstallState {
    schema: u32,
    current: Option<String>,
    previous: Option<String>,
    pending: Option<String>,
    attempts: u32,
    confirmed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lifecycle {
    Continue,
    Exit,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

pub(super) fn log_line(root: &Path, message: &str) {
    let _ = fs::create_dir_all(root);
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(root.join(LOG_FILE))
    {
        let _ = writeln!(file, "{} {}", now_unix(), message);
    }
}

/// Root directory for versioned installs.
pub(super) fn install_root() -> Result<PathBuf, String> {
    if let Some(raw) = crate::dev_env::var("LUMON_UPDATE_INSTALL_ROOT") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }
    #[cfg(windows)]
    if let Some(local) = env::var_os("LOCALAPPDATA").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(local).join("Lumon"));
    }
    if let Some(xdg) = env::var_os("XDG_DATA_HOME").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(xdg).join("lumon"));
    }
    if let Some(home) = env::var_os("HOME").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(home).join(".local").join("share").join("lumon"));
    }
    Err("No se pudo ubicar la carpeta de instalación de LUMON.".to_string())
}

fn state_path(root: &Path) -> PathBuf {
    root.join(STATE_FILE)
}

fn version_dir(root: &Path, version: &str) -> Result<PathBuf, String> {
    let parsed = Version::parse(version)?;
    Ok(root.join("versions").join(parsed.to_string()))
}

fn read_state(root: &Path) -> Result<InstallState, String> {
    let path = state_path(root);
    if !path.is_file() {
        return Ok(InstallState::default());
    }
    let text = fs::read_to_string(&path)
        .map_err(|_| "No se pudo leer el estado de actualizaciones.".to_string())?;
    let mut state: InstallState = serde_json::from_str(&text)
        .map_err(|_| "El estado de actualizaciones está dañado.".to_string())?;
    state.schema = 1;
    for field in [&mut state.current, &mut state.previous, &mut state.pending] {
        if let Some(value) = field.as_deref()
            && Version::parse(value).is_err()
        {
            *field = None;
        }
    }
    Ok(state)
}

fn write_state(root: &Path, state: &InstallState) -> Result<(), String> {
    fs::create_dir_all(root)
        .map_err(|_| "No se pudo preparar la carpeta de instalación.".to_string())?;
    let text = serde_json::to_string_pretty(state)
        .map_err(|_| "No se pudo preparar el estado de actualizaciones.".to_string())?;
    let path = state_path(root);
    let temp = root.join(format!("{STATE_FILE}.tmp-{}", std::process::id()));
    {
        let mut file = fs::File::create(&temp)
            .map_err(|_| "No se pudo guardar el estado de actualizaciones.".to_string())?;
        file.write_all(text.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|_| "No se pudo guardar el estado de actualizaciones.".to_string())?;
    }
    #[cfg(windows)]
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&temp, &path).or_else(|_| {
        let _ = fs::remove_file(&temp);
        fs::write(&path, text.as_bytes())
    })
    .map_err(|_| "No se pudo guardar el estado de actualizaciones.".to_string())
}

/// Validated path to the executable that the root launcher should start.
/// Applies pending-update rollback when the previous launch never confirmed.
/// True when this executable is the machine-wide MSI installation, which owns
/// its files, upgrades and protocol registration instead of the desktop updater.
pub(super) fn managed_executable() -> bool {
    #[cfg(windows)]
    {
        if let Some(program_files) = env::var_os("ProgramFiles").filter(|value| !value.is_empty()) {
            let dir = PathBuf::from(program_files).join("Lumon");
            if dir.join("managed.install").is_file() {
                return true;
            }
            if let Ok(exe) = env::current_exe()
                && exe.starts_with(&dir)
            {
                return true;
            }
        }
    }
    false
}

/// Whether an installed copy already owns the `pymeshub` URI handler. Portable
/// execution never overwrites an installer-registered handler.
pub(super) fn has_installed_handler() -> bool {
    #[cfg(windows)]
    {
        if let Some(local) = env::var_os("LOCALAPPDATA").filter(|value| !value.is_empty()) {
            let installed = PathBuf::from(local).join("Lumon").join("lumon-desktop.exe");
            if installed.is_file()
                && env::current_exe()
                    .ok()
                    .is_some_and(|exe| exe != installed && !exe.starts_with(installed.parent().unwrap_or(Path::new(""))))
            {
                return true;
            }
        }
    }
    false
}

pub(super) fn launcher_target(root: &Path) -> Result<Option<PathBuf>, String> {
    let mut state = read_state(root)?;
    if let (Some(current), Some(pending), Some(previous)) = (
        state.current.clone(),
        state.pending.clone(),
        state.previous.clone(),
    ) && current == pending
        && !state.confirmed
        && state.attempts >= 1
        && previous != current
        && let Ok(previous_exe) = version_dir(root, &previous).map(|dir| dir.join(DESKTOP_FILE))
        && previous_exe.is_file()
    {
        state.current = Some(previous.clone());
        state.pending = None;
        state.confirmed = true;
        state.attempts = 0;
        if let Err(error) = write_state(root, &state) {
            log_line(root, &format!("rollback state write failed: {error}"));
        } else {
            log_line(root, &format!("rolled back from {current} to {previous}"));
        }
        return Ok(Some(previous_exe));
    }
    if let Some(current) = state.current.as_deref() {
        let exe = version_dir(root, current)?.join(DESKTOP_FILE);
        if exe.is_file() {
            return Ok(Some(exe));
        }
    }
    Ok(latest_version_exe(root))
}

fn latest_version_exe(root: &Path) -> Option<PathBuf> {
    let versions = fs::read_dir(root.join("versions")).ok()?;
    let mut best: Option<(Version, PathBuf)> = None;
    for entry in versions.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Ok(version) = Version::parse(&name) else {
            continue;
        };
        let exe = entry.path().join(DESKTOP_FILE);
        if !exe.is_file() {
            continue;
        }
        if best.as_ref().is_none_or(|(current, _)| version > *current) {
            best = Some((version, exe));
        }
    }
    best.map(|(_, exe)| exe)
}

pub(super) fn spawn_detached(exe: &Path, args: impl IntoIterator<Item = OsString>) -> Result<Child, String> {
    let mut command = Command::new(exe);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
        .spawn()
        .map_err(|_| "No se pudo iniciar el proceso de actualización.".to_string())
}

fn running_version_under_root(root: &Path) -> Option<(String, PathBuf)> {
    let exe = env::current_exe().ok()?;
    let version_dir = exe.parent()?;
    let versions_dir = version_dir.parent()?;
    if versions_dir.file_name()? != "versions" {
        return None;
    }
    let detected_root = versions_dir.parent()?;
    if detected_root != root {
        return None;
    }
    let version = version_dir.file_name()?.to_string_lossy().to_string();
    Version::parse(&version).ok()?;
    Some((version, exe))
}

pub(super) fn version_under_any_root() -> Option<(PathBuf, String, PathBuf)> {
    let exe = env::current_exe().ok()?;
    let version_dir = exe.parent()?;
    let versions_dir = version_dir.parent()?;
    if versions_dir.file_name()? != "versions" {
        return None;
    }
    let root = versions_dir.parent()?;
    let version = version_dir.file_name()?.to_string_lossy().to_string();
    Version::parse(&version).ok()?;
    Some((root.to_path_buf(), version, exe))
}

fn parse_helper_args() -> Option<(PathBuf, PathBuf, Vec<OsString>)> {
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new(HELPER_FLAG)) {
        return None;
    }
    let mut launch: Option<PathBuf> = None;
    let mut root: Option<PathBuf> = None;
    let mut passthrough = Vec::new();
    while let Some(arg) = args.next() {
        if arg == "--launch" {
            launch = args.next().map(PathBuf::from);
        } else if arg == "--root" {
            root = args.next().map(PathBuf::from);
        } else if arg == "--" {
            passthrough.extend(args);
            break;
        }
    }
    Some((launch?, root?, passthrough))
}

fn run_update_helper(launch: PathBuf, root: PathBuf, app_args: Vec<OsString>) {
    log_line(
        &root,
        &format!("update helper starting for {}", launch.display()),
    );
    if !launch.is_file() {
        log_line(&root, "update helper target missing");
        return;
    }
    // Let the old process release Rune's single-instance lock before the first
    // attempt; retries cover slow shutdowns or a transient startup failure.
    std::thread::sleep(Duration::from_millis(250));
    for attempt in 0..40u32 {
        match spawn_detached(&launch, app_args.clone()) {
            Ok(mut child) => {
                std::thread::sleep(Duration::from_millis(450));
                match child.try_wait() {
                    Ok(None) => {
                        log_line(&root, &format!("updated app running (attempt {attempt})"));
                        return;
                    }
                    Ok(Some(status)) => {
                        log_line(
                            &root,
                            &format!("updated app exited early (attempt {attempt}): {status}"),
                        );
                    }
                    Err(error) => {
                        log_line(&root, &format!("updated app wait failed: {error}"));
                    }
                }
            }
            Err(error) => {
                log_line(&root, &format!("updated app spawn failed: {error}"));
            }
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    log_line(&root, "update helper gave up; next manual launch will roll back");
}

/// Called at the very start of `main`, before any Rune single-instance or GUI
/// initialization. Handles helper mode, root launcher mode, and launch health /
/// rollback bookkeeping for versioned executables.
pub(super) fn early_lifecycle() -> Lifecycle {
    if let Some((launch, root, app_args)) = parse_helper_args() {
        run_update_helper(launch, root, app_args);
        return Lifecycle::Exit;
    }
    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
        && super::bridge::shell_layout_ready(dir)
    {
        // New root launcher with the persistent shell layout installed.
        super::bridge::cleanup_legacy_layout(dir);
        let args: Vec<OsString> = env::args_os().skip(1).collect();
        if let Err(error) = super::bridge::spawn_shell(dir, &args) {
            log_line(dir, &format!("shell launch failed: {error}"));
        }
        return Lifecycle::Exit;
    }
    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
        && dir.join(STATE_FILE).is_file()
        && dir.join("versions").is_dir()
    {
        // This executable is the stable root launcher.
        match launcher_target(dir) {
            Ok(Some(target)) => {
                let args: Vec<OsString> = env::args_os().skip(1).collect();
                if let Err(error) = spawn_detached(&target, args) {
                    log_line(dir, &format!("launcher spawn failed: {error}"));
                }
            }
            Ok(None) => log_line(dir, "launcher found no installed version"),
            Err(error) => log_line(dir, &format!("launcher state error: {error}")),
        }
        return Lifecycle::Exit;
    }
    if let Some((root, run_version, _exe)) = version_under_any_root() {
        let mut state = match read_state(&root) {
            Ok(state) => state,
            Err(error) => {
                log_line(&root, &format!("startup state read failed: {error}"));
                return Lifecycle::Continue;
            }
        };
        if state.current.as_deref() == Some(run_version.as_str())
            && state.pending.as_deref() == Some(run_version.as_str())
            && !state.confirmed
        {
            if state.attempts >= 1 {
                let previous = state
                    .previous
                    .clone()
                    .filter(|value| value != &run_version)
                    .and_then(|value| {
                        version_dir(&root, &value)
                            .ok()
                            .map(|dir| (value, dir.join(DESKTOP_FILE)))
                            .filter(|(_, exe)| exe.is_file())
                    });
                if let Some((previous_version, previous_exe)) = previous {
                    state.current = Some(previous_version.clone());
                    state.pending = None;
                    state.confirmed = true;
                    state.attempts = 0;
                    let _ = write_state(&root, &state);
                    log_line(
                        &root,
                        &format!("startup rollback from {run_version} to {previous_version}"),
                    );
                    let args: Vec<OsString> = env::args_os().skip(1).collect();
                    if let Err(error) = spawn_detached(&previous_exe, args) {
                        log_line(&root, &format!("rollback spawn failed: {error}"));
                    }
                    return Lifecycle::Exit;
                }
            } else {
                state.attempts = 1;
                let _ = write_state(&root, &state);
            }
        }
    }
    Lifecycle::Continue
}

/// Removes every versioned directory other than `current` and clears
/// abandoned staging entries. Best effort: locked or unexpected entries are
/// logged and retried on the next confirmed launch.
fn prune_install(root: &Path, current: &str) {
    let Ok(current_version) = Version::parse(current) else {
        log_line(root, &format!("cleanup skipped: invalid current version {current}"));
        return;
    };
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
            let Ok(version) = Version::parse(&name) else {
                continue;
            };
            if version == current_version {
                continue;
            }
            match fs::remove_dir_all(entry.path()) {
                Ok(()) => log_line(root, &format!("removed old version {name}")),
                Err(error) => {
                    log_line(root, &format!("could not remove old version {name}: {error}"));
                }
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
            let result = if file_type.is_dir() {
                fs::remove_dir_all(&path)
            } else {
                fs::remove_file(&path)
            };
            if let Err(error) = result {
                log_line(
                    root,
                    &format!(
                        "could not remove staging entry {}: {error}",
                        entry.file_name().to_string_lossy()
                    ),
                );
            }
        }
    }
}

fn mark_confirmed(state: &mut InstallState, run_version: &str) -> bool {
    if state.current.as_deref() == Some(run_version)
        && state.pending.as_deref() == Some(run_version)
        && !state.confirmed
    {
        state.confirmed = true;
        state.pending = None;
        state.attempts = 0;
        true
    } else {
        false
    }
}

/// Called from setup once the new version has initialized; clears the pending
/// marker so the next launch does not roll back, then removes older installed
/// versions and abandoned staging downloads. Once the new version is confirmed,
/// `previous` is no longer retained for rollback.
pub(super) fn confirm_launch() {
    let Some((root, run_version, _exe)) = version_under_any_root() else {
        return;
    };
    let Ok(mut state) = read_state(&root) else {
        return;
    };
    if mark_confirmed(&mut state, &run_version) {
        if let Err(error) = write_state(&root, &state) {
            log_line(&root, &format!("confirm state write failed: {error}"));
            return;
        }
        log_line(&root, &format!("confirmed version {run_version}"));
    }
    if state.current.as_deref() != Some(run_version.as_str())
        || !state.confirmed
        || state.pending.is_some()
    {
        return;
    }
    if state.previous.is_some() {
        state.previous = None;
        if let Err(error) = write_state(&root, &state) {
            log_line(&root, &format!("cleanup state write failed: {error}"));
        }
    }
    prune_install(&root, &run_version);
}

pub(super) fn staging_dir(root: &Path, version: &str) -> Result<PathBuf, String> {
    let parsed = Version::parse(version)?;
    let seq = STAGING_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(seq);
    Ok(root
        .join("staging")
        .join(format!("{}-{nanos:x}-{seq:x}", parsed)))
}

fn verify_artifact(path: &Path, artifact: &Artifact, label: &str) -> Result<(), String> {
    let metadata = fs::metadata(path)
        .map_err(|_| format!("No se encontró el archivo descargado de {label}."))?;
    if !metadata.is_file() || metadata.len() != artifact.size {
        return Err(format!("El tamaño de {label} no coincide con el manifiesto."));
    }
    let hash = sha256_file(path)?;
    if hash != artifact.sha256 {
        return Err(format!("La verificación SHA-256 de {label} falló."));
    }
    Ok(())
}

fn validate_prepared(prepared: &PreparedUpdate) -> Result<PathBuf, String> {
    let root = PathBuf::from(&prepared.root);
    let staging = PathBuf::from(&prepared.staging);
    let expected_parent = root.join("staging");
    if staging.parent() != Some(expected_parent.as_path()) {
        return Err("La carpeta de la actualización preparada no es válida.".to_string());
    }
    if !staging.is_dir() {
        return Err("La actualización preparada ya no está disponible.".to_string());
    }
    verify_artifact(
        &staging.join(DESKTOP_FILE),
        &prepared.info.desktop,
        "la aplicación",
    )?;
    verify_artifact(
        &staging.join(FLEET_FILE),
        &prepared.info.fleet_node,
        "Fleet Node",
    )?;
    Ok(staging)
}

fn copy_dir_files(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to)
        .map_err(|_| "No se pudo crear la carpeta de la nueva versión.".to_string())?;
    for entry in fs::read_dir(from)
        .map_err(|_| "No se pudo leer la actualización preparada.".to_string())?
        .flatten()
    {
        let source = entry.path();
        if !source.is_file() {
            continue;
        }
        let Some(name) = source.file_name() else {
            continue;
        };
        fs::copy(&source, to.join(name))
            .map_err(|_| "No se pudo copiar la actualización preparada.".to_string())?;
    }
    Ok(())
}

/// Verify staged artifacts and activate the new version directory. Does not
/// write the install state until every file and the stable launcher are ready.
pub(super) fn commit_prepared(prepared: &PreparedUpdate) -> Result<CommitResult, String> {
    let root = PathBuf::from(&prepared.root);
    let staging = validate_prepared(prepared)?;
    let version = Version::parse(&prepared.info.version)?.to_string();
    if let Some((running, _)) = running_version_under_root(&root)
        && running == version
    {
        return Err("La actualización ya está en uso.".to_string());
    }
    let target_dir = version_dir(&root, &version)?;
    let versions_root = root.join("versions");
    fs::create_dir_all(&versions_root)
        .map_err(|_| "No se pudo preparar la carpeta de versiones.".to_string())?;
    if target_dir.exists() {
        fs::remove_dir_all(&target_dir)
            .map_err(|_| "No se pudo reemplazar la versión anterior.".to_string())?;
    }
    if fs::rename(&staging, &target_dir).is_err() {
        copy_dir_files(&staging, &target_dir)?;
        let _ = fs::remove_dir_all(&staging);
    }
    let version_exe = target_dir.join(DESKTOP_FILE);
    if !version_exe.is_file() {
        let _ = fs::remove_dir_all(&target_dir);
        return Err("La actualización preparada no incluye la aplicación.".to_string());
    }

    // Stable launcher: same binary, placed at the install root. If LUMON is
    // running from the root itself (dev/manual launch) it already has launcher
    // support; otherwise copy the running binary once.
    let root_exe = root.join(DESKTOP_FILE);
    if !root_exe.is_file()
        && let Ok(current) = env::current_exe()
        && current != root_exe
        && let Err(error) = fs::copy(&current, &root_exe)
    {
        let _ = fs::remove_dir_all(&target_dir);
        return Err(format!("No se pudo preparar el iniciador de LUMON: {error}"));
    }

    let mut state = read_state(&root)?;
    let previous = state
        .current
        .clone()
        .or_else(|| running_version_under_root(&root).map(|(version, _)| version))
        .filter(|value| value != &version);
    state.schema = 1;
    state.current = Some(version.clone());
    state.previous = previous;
    state.pending = Some(version.clone());
    state.attempts = 0;
    state.confirmed = false;
    if let Err(error) = write_state(&root, &state) {
        let _ = fs::remove_dir_all(&target_dir);
        return Err(error);
    }
    Ok(CommitResult {
        version,
        version_exe,
        root,
    })
}

/// Activate the prepared update and spawn the helper that relaunches the new
/// version after this process quits. Returns `Ok(())` when it is safe to quit.
pub(super) fn launch_prepared(state: &mut State) -> Result<(), String> {
    let prepared = state
        .updater
        .prepared
        .clone()
        .ok_or_else(|| "No hay una actualización preparada para instalar.".to_string())?;
    let commit = commit_prepared(&prepared)?;
    log_line(
        &commit.root,
        &format!("activating version {} via update helper", commit.version),
    );
    let current = env::current_exe()
        .map_err(|_| "No se pudo ubicar el ejecutable actual.".to_string())?;
    let mut args: Vec<OsString> = vec![
        OsString::from(HELPER_FLAG),
        OsString::from("--launch"),
        commit.version_exe.clone().into_os_string(),
        OsString::from("--root"),
        commit.root.clone().into_os_string(),
    ];
    let app_args: Vec<OsString> = env::args_os().skip(1).collect();
    if !app_args.is_empty() {
        args.push(OsString::from("--"));
        args.extend(app_args);
    }
    if let Err(error) = spawn_detached(&current, args) {
        // Installation is already committed; a manual reopen will pick the new
        // version through the root launcher.
        log_line(&commit.root, &format!("helper spawn failed: {error}"));
    }
    state.updater.prepared = None;
    state.updater.status = UpdaterStatus::Idle;
    Ok(())
}

/// Used by the worker to report a verified-and-staged update. Keeps the root
/// path and staging directory together so activation never guesses paths.
pub(super) fn make_prepared(
    info: UpdateInfo,
    root: &Path,
    staging: &Path,
) -> PreparedUpdate {
    PreparedUpdate {
        info,
        root: root.to_string_lossy().to_string(),
        staging: staging.to_string_lossy().to_string(),
    }
}

/// Clean the staging directory after a failed download/verification.
pub(super) fn discard_staging(staging: &Path) {
    let _ = fs::remove_dir_all(staging);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    static TEST_SEQ: AtomicU64 = AtomicU64::new(1);

    fn temp_root(name: &str) -> PathBuf {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let root = env::temp_dir().join(format!(
            "lumon-updater-{name}-{}-{seq}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create temp root");
        root
    }

    fn artifact_for(path: &Path, url: &str) -> Artifact {
        let size = fs::metadata(path).expect("metadata").len();
        let sha256 = sha256_file(path).expect("hash");
        Artifact {
            url: url.to_string(),
            sha256,
            size,
        }
    }

    fn prepared_fixture(root: &Path, version: &str) -> PreparedUpdate {
        let staging = staging_dir(root, version).expect("staging");
        fs::create_dir_all(&staging).expect("create staging");
        fs::write(staging.join(DESKTOP_FILE), b"desktop-new").expect("write desktop");
        fs::write(staging.join(FLEET_FILE), b"fleet-new").expect("write fleet");
        let desktop = artifact_for(
            &staging.join(DESKTOP_FILE),
            "https://example.com/lumon-desktop.exe",
        );
        let fleet_node = artifact_for(
            &staging.join(FLEET_FILE),
            "https://example.com/fleet-node.exe",
        );
        PreparedUpdate {
            info: UpdateInfo {
                version: version.to_string(),
                notes_url: None,
                desktop,
                fleet_node,
            },
            root: root.to_string_lossy().to_string(),
            staging: staging.to_string_lossy().to_string(),
        }
    }

    #[test]
    fn commit_installs_version_and_records_pending_state() {
        let root = temp_root("commit");
        fs::write(root.join(DESKTOP_FILE), b"launcher").expect("write launcher");
        let prepared = prepared_fixture(&root, "0.2.0");
        let result = commit_prepared(&prepared).expect("commit");
        assert_eq!(result.version, "0.2.0");
        assert!(result.version_exe.is_file());
        assert!(
            root.join("versions")
                .join("0.2.0")
                .join(FLEET_FILE)
                .is_file()
        );
        assert!(!Path::new(&prepared.staging).exists());
        let state = read_state(&root).expect("state");
        assert_eq!(state.current.as_deref(), Some("0.2.0"));
        assert_eq!(state.pending.as_deref(), Some("0.2.0"));
        assert!(!state.confirmed);
        assert_eq!(state.attempts, 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tampered_artifact_is_rejected_without_changing_state() {
        let root = temp_root("tamper");
        fs::write(root.join(DESKTOP_FILE), b"launcher").expect("write launcher");
        let prepared = prepared_fixture(&root, "0.2.0");
        fs::write(Path::new(&prepared.staging).join(DESKTOP_FILE), b"evil")
            .expect("tamper");
        assert!(commit_prepared(&prepared).is_err());
        assert!(!root.join("versions").join("0.2.0").exists());
        assert!(!state_path(&root).exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn launcher_rolls_back_unconfirmed_pending_version() {
        let root = temp_root("rollback");
        let old_dir = root.join("versions").join("0.1.0");
        let new_dir = root.join("versions").join("0.2.0");
        fs::create_dir_all(&old_dir).expect("old dir");
        fs::create_dir_all(&new_dir).expect("new dir");
        fs::write(old_dir.join(DESKTOP_FILE), b"old").expect("old exe");
        fs::write(new_dir.join(DESKTOP_FILE), b"new").expect("new exe");
        let state = InstallState {
            schema: 1,
            current: Some("0.2.0".to_string()),
            previous: Some("0.1.0".to_string()),
            pending: Some("0.2.0".to_string()),
            attempts: 1,
            confirmed: false,
        };
        write_state(&root, &state).expect("write state");
        let target = launcher_target(&root).expect("target").expect("some");
        assert_eq!(target, old_dir.join(DESKTOP_FILE));
        let after = read_state(&root).expect("state after");
        assert_eq!(after.current.as_deref(), Some("0.1.0"));
        assert_eq!(after.pending, None);
        assert!(after.confirmed);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn cleanup_removes_other_versions_and_staging_entries() {
        let root = temp_root("cleanup");
        let current = root.join("versions").join("0.3.1");
        let old = root.join("versions").join("0.3.0");
        let older = root.join("versions").join("0.2.2");
        let unrelated = root.join("versions").join("keep-me");
        for dir in [&current, &old, &older, &unrelated] {
            fs::create_dir_all(dir).expect("version dir");
            fs::write(dir.join(DESKTOP_FILE), b"exe").expect("exe");
        }
        let staging = root.join("staging");
        fs::create_dir_all(staging.join("0.3.1-dead")).expect("staging dir");
        fs::write(staging.join("0.3.1-dead").join(DESKTOP_FILE), b"partial").expect("partial");
        fs::write(staging.join("stray.bin"), b"stray").expect("stray");

        prune_install(&root, "0.3.1");

        assert!(current.join(DESKTOP_FILE).is_file());
        assert!(!old.exists());
        assert!(!older.exists());
        assert!(unrelated.is_dir(), "non-version directories are left alone");
        assert_eq!(
            fs::read_dir(&staging).expect("staging dir").count(),
            0,
            "abandoned staging entries are removed"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn mark_confirmed_clears_pending_only_for_the_pending_current_version() {
        let mut state = InstallState {
            schema: 1,
            current: Some("0.3.1".to_string()),
            previous: Some("0.3.0".to_string()),
            pending: Some("0.3.1".to_string()),
            attempts: 1,
            confirmed: false,
        };
        assert!(!mark_confirmed(&mut state, "0.3.0"));
        assert!(mark_confirmed(&mut state, "0.3.1"));
        assert!(state.confirmed);
        assert_eq!(state.pending, None);
        assert_eq!(state.attempts, 0);
        assert!(!mark_confirmed(&mut state, "0.3.1"), "second confirm is a no-op");
    }

    #[test]
    fn launcher_prefers_confirmed_current_version() {
        let root = temp_root("launcher-current");
        let current_dir = root.join("versions").join("0.2.0");
        fs::create_dir_all(&current_dir).expect("dir");
        fs::write(current_dir.join(DESKTOP_FILE), b"new").expect("exe");
        let state = InstallState {
            schema: 1,
            current: Some("0.2.0".to_string()),
            previous: Some("0.1.0".to_string()),
            pending: Some("0.2.0".to_string()),
            attempts: 0,
            confirmed: true,
        };
        write_state(&root, &state).expect("state");
        let target = launcher_target(&root).expect("target").expect("some");
        assert_eq!(target, current_dir.join(DESKTOP_FILE));
        let _ = fs::remove_dir_all(&root);
    }
}
