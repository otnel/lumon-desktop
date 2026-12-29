//! Signed GitHub Releases updater for LUMON Desktop.
//!
//! Flow:
//! 1. On launch (and every 6 h while `auto_check` is on) a worker fetches
//!    `manifest.json` + `manifest.sig`, verifies the embedded Ed25519 public
//!    key, compares semver and downloads the newer Windows artifacts.
//! 2. Every artifact is checked against its manifest SHA-256 and size before a
//!    versioned directory is staged.
//! 3. Accepting the update commits the version, atomically records the pending
//!    version, and a helper relaunches the new executable after the old
//!    process exits.
//! 4. The new version confirms setup; if it crashes before confirming, the
//!    next launch rolls back to the previous version automatically.
//!
//! Never persisted: downloaded paths, errors, progress. The `auto_check`
//! preference is persisted in `prefs.txt`.

mod bridge;
mod install;
mod manifest;
mod state;
mod verify;
mod worker;
#[cfg(test)]
mod tests;

pub use install::Lifecycle;
pub use state::{UpdaterState, UpdaterStatus};

pub fn current_version() -> &'static str {
    manifest::CURRENT_VERSION
}

/// Verifies a `manifest-v2` signature with the embedded update key. Used by
/// the runtime's background shell-binary sync so an older shell can be
/// upgraded for the next natural launch without closing the window.
pub fn verify_shell_manifest_signature(
    manifest: &[u8],
    signature_hex: &str,
) -> Result<(), String> {
    verify::verify_manifest_signature(manifest, signature_hex)
}

/// The MSI owns its application files, upgrades and protocol registration.
/// Cache this once before Rune starts. Poll and view paths do no filesystem I/O.
pub fn is_managed_install() -> bool {
    static MANAGED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *MANAGED.get_or_init(install::managed_executable)
}

/// Installers own their stable protocol handlers. A portable launch must
/// preserve those handlers even when run from a different directory.
pub fn should_register_url_scheme() -> bool {
    !is_managed_install() && !install::has_installed_handler()
}

fn uses_desktop_updater() -> bool {
    !is_managed_install() && !crate::host_mode::is_shell_hosted()
}

/// Must run at the very start of `main`, before Rune single-instance or GUI
/// startup. Returns [`Lifecycle::Exit`] when this process was only a launcher
/// or update helper, or when startup rollback relaunched the previous version.
pub fn early_lifecycle() -> Lifecycle {
    if is_managed_install() {
        return Lifecycle::Continue;
    }
    install::early_lifecycle()
}

/// One-time migration from the legacy `versions/<version>/lumon-desktop.exe`
/// layout to the persistent shell layout. Returns true when this process handed
/// off to the shell and should exit.
pub fn bridge_if_needed() -> bool {
    if is_managed_install() || crate::host_mode::is_shell_hosted() {
        return false;
    }
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    bridge::bridge_from_running_version(&args)
}

/// Called from interactive setup to start the automatic check.
pub fn startup(state: &mut crate::State) {
    // Shell-hosted runtimes never download or relaunch the legacy artifact; the
    // persistent shell owns update staging and the generation swap.
    if !uses_desktop_updater() {
        return;
    }
    worker::startup(state);
}

/// Called from setup after the new version has initialized.
pub fn confirm_launch() {
    if !uses_desktop_updater() {
        return;
    }
    install::confirm_launch();
}

/// Manual "Buscar actualizaciones" action.
pub fn check_now(state: &mut crate::State, tx: &mut rune::Tx) {
    if crate::host_mode::is_shell_hosted() {
        if crate::host_mode::request_check_update() {
            state.updater.status = UpdaterStatus::Checking;
            state.updater.error = None;
            tx.wake_after(std::time::Duration::from_millis(120));
        }
        return;
    }
    if !uses_desktop_updater() {
        return;
    }
    worker::check_now(state);
    if state.updater.is_busy() {
        tx.wake_after(std::time::Duration::from_millis(120));
    }
}

/// Drain worker events and schedule periodic checks.
pub fn poll(state: &mut crate::State, tx: &mut rune::Tx) -> bool {
    if !uses_desktop_updater() {
        return false;
    }
    let mut changed = worker::poll(state, tx);
    if !state.updater.is_busy() && state.updater.prepared.is_none() {
        let before = state.updater.status.clone();
        worker::maybe_auto_check(state);
        if state.updater.status != before {
            changed = true;
            tx.wake_after(std::time::Duration::from_millis(120));
        }
    }
    changed
}

pub fn has_prepared(state: &crate::State) -> bool {
    if !uses_desktop_updater() {
        return false;
    }
    state.updater.prepared.is_some()
}

/// Commit the staged update and spawn the relaunch helper. After `Ok(())` the
/// caller can quit; on `Err` the old version remains active.
pub fn launch_prepared(state: &mut crate::State) -> Result<(), String> {
    if is_managed_install() {
        return Err("Tu organización administra las actualizaciones.".to_string());
    }
    if crate::host_mode::is_shell_hosted() {
        return Err("La actualización la aplica el shell persistente.".to_string());
    }
    install::launch_prepared(state)
}
