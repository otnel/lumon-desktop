//! Environment/URL configuration for the Fleet Node bridge.

pub const STALE_AFTER_MS: i64 = 120_000;
/// A last known position stays drawable as an explicitly stale marker for as
/// long as the node keeps its rolling trail (ten minutes). Older than this is
/// treated as no recent signal and removed from the map.
pub const LAST_KNOWN_AFTER_MS: i64 = 10 * 60 * 1000;
/// Future sensor timestamps beyond this skew are treated as stale/invalid.
pub const FUTURE_SKEW_MS: i64 = 60_000;
pub(super) const WS_PATH: &str = "/fleet/v1/admin/live";
pub(super) const POLL_WAKE_MS: u64 = 250;
pub(super) const AUTO_REFRESH_INTERVAL_MS: i64 = 1_500;

#[derive(Clone)]
pub struct FleetConfig {
    pub base_url: String,
    /// WebSocket URL with no token, query parameters or fragment.
    pub ws_url: String,
    admin_token: String,
}

impl std::fmt::Debug for FleetConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FleetConfig")
            .field("base_url", &self.base_url)
            .field("ws_url", &self.ws_url)
            .field("admin_token", &"<redacted>")
            .finish()
    }
}

impl FleetConfig {
    /// Build a config only when both env values are present and non-empty.
    /// A partial configuration is treated as absent (no connection attempt).
    pub fn from_parts(node_url: Option<&str>, admin_token: Option<&str>) -> Result<Option<Self>, String> {
        let url = node_url.unwrap_or("").trim();
        let token = admin_token.unwrap_or("").trim();
        if url.is_empty() || token.is_empty() {
            return Ok(None);
        }
        if token.chars().any(char::is_control) {
            return Err("El token de administración del Fleet Node no es válido.".to_string());
        }
        let base = url.trim_end_matches('/').to_string();
        let rest = if let Some(rest) = base.strip_prefix("https://") {
            format!("wss://{rest}")
        } else if let Some(rest) = base.strip_prefix("http://") {
            format!("ws://{rest}")
        } else {
            return Err(
                "LUMON_FLEET_NODE_URL debe comenzar con http:// o https://.".to_string(),
            );
        };
        if base.contains(|c: char| c.is_whitespace() || c.is_control())
            || base.contains('@')
            || base.contains('?')
            || base.contains('#')
        {
            return Err("LUMON_FLEET_NODE_URL no es una URL de nodo válida.".to_string());
        }
        // Accept either the node origin (`https://host[:port][/prefix]`) or a
        // full live WebSocket URL; in the latter case REST calls must still
        // target the origin/prefix without the WebSocket path appended.
        let base_url = base
            .strip_suffix(WS_PATH)
            .map(|prefix| prefix.trim_end_matches('/').to_string())
            .unwrap_or_else(|| base.clone());
        if base_url.ends_with("://") {
            return Err("LUMON_FLEET_NODE_URL no es una URL de nodo válida.".to_string());
        }
        let ws_url = if rest.ends_with(WS_PATH) {
            rest
        } else {
            format!("{}{}", rest.trim_end_matches('/'), WS_PATH)
        };
        Ok(Some(Self {
            base_url,
            ws_url,
            admin_token: token.to_string(),
        }))
    }

    /// Read both environment variables. Only both together enable the node.
    /// Ignored in release builds: the env override is a development feature.
    pub fn from_env() -> Result<Option<Self>, String> {
        let url = crate::dev_env::var("LUMON_FLEET_NODE_URL");
        let token = crate::dev_env::var("LUMON_FLEET_ADMIN_TOKEN");
        Self::from_parts(url.as_deref(), token.as_deref())
    }

    /// Bearer value used only in request headers. Never put this in a URL.
    pub(super) fn bearer(&self) -> String {
        format!("Bearer {}", self.admin_token)
    }
}
