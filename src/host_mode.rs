//! Runtime host-mode flags shared by the standalone desktop binary and the
//! shell-hosted runtime process.
//!
//! Rune's `HeadlessStepper` makes `rune::is_headless()` true for the runtime
//! process, but product code must behave as an interactive session there
//! (autosave, live Fleet refresh, session startup). `is_snapshot_mode()` is the
//! check product modules should use instead of `rune::is_headless()` when they
//! mean "deterministic snapshot/script run".

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

static SHELL_HOSTED: AtomicBool = AtomicBool::new(false);
#[cfg(test)]
thread_local! {
    static TEST_SHELL_HOSTED: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}
static UPDATE_REQUESTER: OnceLock<Mutex<Option<Box<dyn Fn() + Send + Sync>>>> = OnceLock::new();
static CHECK_UPDATE_REQUESTER: OnceLock<Mutex<Option<Box<dyn Fn() + Send + Sync>>>> =
    OnceLock::new();
static WINDOW_ACTION_REQUESTER: OnceLock<Mutex<Option<Box<dyn Fn(HostWindowAction) + Send + Sync>>>> =
    OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostWindowAction {
    Minimize,
    Maximize,
    Close,
}

/// Marks this process as a runtime hosted by `lumon-shell`.
#[allow(dead_code)]
pub fn set_shell_hosted() {
    SHELL_HOSTED.store(true, Ordering::SeqCst);
}

pub fn is_shell_hosted() -> bool {
    #[cfg(test)]
    if let Some(value) = TEST_SHELL_HOSTED.with(|cell| cell.get()) {
        return value;
    }
    SHELL_HOSTED.load(Ordering::SeqCst)
}

/// Test-only thread-local override so shell-hosted UI tests don't leak the
/// host flag into tests running in parallel.
#[cfg(test)]
pub fn set_shell_hosted_for_test(value: bool) {
    TEST_SHELL_HOSTED.with(|cell| cell.set(Some(value)));
}

/// True only for snapshot/script/headless test runs, false in the shell-hosted runtime.
pub fn is_snapshot_mode() -> bool {
    rune::is_headless() && !is_shell_hosted()
}

/// Registers the callback used by `accept_update` when the shell owns the
/// update lens and generation swap.
#[allow(dead_code)]
pub fn set_update_requester(requester: impl Fn() + Send + Sync + 'static) {
    let slot = UPDATE_REQUESTER.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = slot.lock() {
        *guard = Some(Box::new(requester));
    }
}

/// Asks the shell to prepare an update. Returns false when no host callback is
/// registered (standalone binary), so callers keep their local behavior.
pub fn request_update() -> bool {
    let Some(slot) = UPDATE_REQUESTER.get() else {
        return false;
    };
    let Ok(guard) = slot.lock() else {
        return false;
    };
    match guard.as_ref() {
        Some(callback) => {
            callback();
            true
        }
        None => false,
    }
}

/// Registers the callback used by the Ajustes "Buscar" action while the shell
/// owns update checks.
pub fn set_check_update_requester(requester: impl Fn() + Send + Sync + 'static) {
    let slot = CHECK_UPDATE_REQUESTER.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = slot.lock() {
        *guard = Some(Box::new(requester));
    }
}

pub fn request_check_update() -> bool {
    let Some(slot) = CHECK_UPDATE_REQUESTER.get() else {
        return false;
    };
    let Ok(guard) = slot.lock() else {
        return false;
    };
    match guard.as_ref() {
        Some(callback) => {
            callback();
            true
        }
        None => false,
    }
}

/// Registers the callback used by window controls drawn in the shell-hosted UI.
pub fn set_window_action_requester(requester: impl Fn(HostWindowAction) + Send + Sync + 'static) {
    let slot = WINDOW_ACTION_REQUESTER.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = slot.lock() {
        *guard = Some(Box::new(requester));
    }
}

pub fn request_window_action(action: HostWindowAction) -> bool {
    let Some(slot) = WINDOW_ACTION_REQUESTER.get() else {
        return false;
    };
    let Ok(guard) = slot.lock() else {
        return false;
    };
    match guard.as_ref() {
        Some(callback) => {
            callback(action);
            true
        }
        None => false,
    }
}
