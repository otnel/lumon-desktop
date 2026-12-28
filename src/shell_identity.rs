//! Stable Windows Application User Model ID shared by the installed app.
//!
//! The desktop updater runs each release from `versions/<version>/` and keeps
//! the stable launcher at the install root. Windows groups the running window
//! under a pinned taskbar shortcut only when the process and the shortcut use
//! the same explicit AppUserModelID. Registering it here lets installer
//! shortcuts and pins created from the running app resolve to the stable root
//! launcher instead of a versioned executable.

pub const APP_USER_MODEL_ID: &str = "lat.pymeshub.desktop";

/// Register the stable AppUserModelID and its display name for this process.
/// Call before any window is created; no-op outside Windows and in headless
/// test runs.
pub fn register() {
    #[cfg(windows)]
    {
        let identity = rune_notify::Identity::new(APP_USER_MODEL_ID, "LUMON Desktop");
        let _ = rune_notify::register(&identity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_user_model_id_is_a_valid_windows_id() {
        assert_eq!(APP_USER_MODEL_ID, "lat.pymeshub.desktop");
        assert!(APP_USER_MODEL_ID.len() <= 128);
        assert!(!APP_USER_MODEL_ID.contains(' '));
        assert!(!APP_USER_MODEL_ID.contains('\\'));
    }
}
