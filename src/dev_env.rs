//! Development-only environment overrides.
//!
//! Release builds are intentionally hermetic: letting inherited process
//! environment variables redirect the API, web handoff, Fleet node, updater or
//! install root would let any local launcher or environment change point a
//! signed-in release build at another origin. Those overrides exist for local
//! development and tests only and are ignored outside debug builds.

#[inline]
fn enabled() -> bool {
    cfg!(debug_assertions)
}

pub(crate) fn var(name: &str) -> Option<String> {
    if !enabled() {
        return None;
    }
    std::env::var(name).ok()
}

pub(crate) fn var_os(name: &str) -> Option<std::ffi::OsString> {
    if !enabled() {
        return None;
    }
    std::env::var_os(name)
}
