//! Environment-driven Fleet Node configuration.
//!
//! Secrets (`FLEET_ADMIN_TOKEN` and the private keys behind the issuer JWK)
//! are never stored in the database or emitted in logs. Tests construct
//! [`Config::local`] directly with ephemeral keys.

use std::env;
use std::fmt;
use std::path::Path;

use crate::db_key::{self, DbKey};

/// Default loopback listener.
pub const DEFAULT_BIND_ADDR: &str = "127.0.0.1:8788";
/// Default SQLite path relative to the working directory.
pub const DEFAULT_DB_PATH: &str = "fleet-node.sqlite3";

/// Where the node obtains the issuer's public verification key(s).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeySource {
    /// Inline public JWK or JWKS JSON (`FLEET_ISSUER_JWK`).
    Static(String),
    /// Remote JWKS URL (`FLEET_JWKS_URL`), cached and refreshed on unknown kids.
    Remote(String),
}

/// Configuration error with a message safe to print at startup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError(pub String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

/// Complete node configuration.
#[derive(Clone)]
pub struct Config {
    pub bind_addr: String,
    pub db_path: String,
    pub node_id: String,
    pub agency_id: String,
    pub admin_token: Option<String>,
    pub issuer: String,
    /// Expected `aud` claim. Defaults to `fleet:{agency}:{node}`.
    pub issuer_aud: String,
    pub issuer_jwk: Option<String>,
    pub jwks_url: Option<String>,
    /// Optional externally reachable origin (e.g. `https://fleet.agency.example`)
    /// used to validate DPoP `htu` behind a TLS terminator. Never inferred from
    /// untrusted `X-Forwarded-*` headers.
    pub public_url: Option<String>,
    /// Extra browser origins explicitly allowed for the admin WebSocket.
    pub allowed_origins: Vec<String>,
    pub heartbeat_secs: u64,
    pub live_channel_capacity: usize,
    pub max_live_connections: usize,
    pub invite_ttl_secs: i64,
    pub session_ttl_secs: i64,
    pub location_ttl_ms: i64,
    pub event_retention_secs: i64,
    pub audit_retention_secs: i64,
    pub incident_retention_secs: i64,
    pub invite_retention_secs: i64,
    pub session_retention_secs: i64,
    pub idempotency_ttl_secs: i64,
    pub dpop_replay_ttl_secs: i64,
    pub location_interval_seconds: u32,
    /// Exposure provider: `direct` (operator HTTPS/loopback) or `opentunnel`.
    pub transport_provider: String,
    pub opentunnel_profile: String,
    pub opentunnel_route: String,
    pub opentunnel_proxy_protocol: bool,
    /// Optional LUMON Core base URL for report replication (`FLEET_CORE_URL`).
    pub core_url: Option<String>,
    /// Optional per-node bearer token for `/fleet/v1/ingest` (`FLEET_CORE_TOKEN`).
    pub core_token: Option<String>,
    /// Optional path to a 64-hex-character SQLCipher key file.
    pub db_key_file: Option<String>,
    /// Optional inline SQLCipher key (`FLEET_DB_KEY`). Redacted in `Debug`.
    pub db_key_inline: Option<DbKey>,
    /// When true, read the SQLCipher key from one stdin line at startup.
    pub db_key_stdin: bool,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("bind_addr", &self.bind_addr)
            .field("db_path", &self.db_path)
            .field("node_id", &self.node_id)
            .field("agency_id", &self.agency_id)
            .field(
                "admin_token",
                &self.admin_token.as_ref().map(|_| "<redacted>"),
            )
            .field("issuer", &self.issuer)
            .field("issuer_aud", &self.issuer_aud)
            .field("issuer_jwk", &self.issuer_jwk.as_ref().map(|_| "<jwk>"))
            .field("jwks_url", &self.jwks_url)
            .field("public_url", &self.public_url)
            .field("allowed_origins", &self.allowed_origins)
            .field("heartbeat_secs", &self.heartbeat_secs)
            .field("live_channel_capacity", &self.live_channel_capacity)
            .field("max_live_connections", &self.max_live_connections)
            .field("invite_ttl_secs", &self.invite_ttl_secs)
            .field("session_ttl_secs", &self.session_ttl_secs)
            .field("location_ttl_ms", &self.location_ttl_ms)
            .field("event_retention_secs", &self.event_retention_secs)
            .field("audit_retention_secs", &self.audit_retention_secs)
            .field("incident_retention_secs", &self.incident_retention_secs)
            .field("invite_retention_secs", &self.invite_retention_secs)
            .field("session_retention_secs", &self.session_retention_secs)
            .field("idempotency_ttl_secs", &self.idempotency_ttl_secs)
            .field("dpop_replay_ttl_secs", &self.dpop_replay_ttl_secs)
            .field("location_interval_seconds", &self.location_interval_seconds)
            .field("transport_provider", &self.transport_provider)
            .field("opentunnel_profile", &self.opentunnel_profile)
            .field("opentunnel_route", &self.opentunnel_route)
            .field("opentunnel_proxy_protocol", &self.opentunnel_proxy_protocol)
            .field("core_url", &self.core_url)
            .field(
                "core_token",
                &self.core_token.as_ref().map(|_| "<redacted>"),
            )
            .field("db_key_file", &self.db_key_file)
            .field(
                "db_key_inline",
                &self.db_key_inline.as_ref().map(|_| "<redacted>"),
            )
            .field("db_key_stdin", &self.db_key_stdin)
            .finish()
    }
}

fn env_opt(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn env_flag(name: &str) -> bool {
    env_opt(name).map(|value| value != "0").unwrap_or(false)
}

fn env_parse<T: std::str::FromStr>(name: &str) -> Result<Option<T>, ConfigError> {
    match env_opt(name) {
        None => Ok(None),
        Some(raw) => raw
            .parse::<T>()
            .map(Some)
            .map_err(|_| ConfigError(format!("{name} has an invalid value"))),
    }
}

impl Config {
    /// Build configuration with local defaults for everything except tenant,
    /// issuer and key source. Useful for embedding and tests.
    pub fn local(agency_id: &str, node_id: &str, issuer: &str, key_source: KeySource) -> Self {
        let (issuer_jwk, jwks_url) = match key_source {
            KeySource::Static(jwk) => (Some(jwk), None),
            KeySource::Remote(url) => (None, Some(url)),
        };
        Self {
            bind_addr: DEFAULT_BIND_ADDR.to_string(),
            db_path: DEFAULT_DB_PATH.to_string(),
            node_id: node_id.to_string(),
            agency_id: agency_id.to_string(),
            admin_token: None,
            issuer: issuer.to_string(),
            issuer_aud: format!("fleet:{agency_id}:{node_id}"),
            issuer_jwk,
            jwks_url,
            public_url: None,
            allowed_origins: Vec::new(),
            heartbeat_secs: 30,
            live_channel_capacity: 256,
            max_live_connections: 32,
            invite_ttl_secs: 600,
            session_ttl_secs: 300,
            location_ttl_ms: 120_000,
            event_retention_secs: 86_400,
            audit_retention_secs: 180 * 86_400,
            incident_retention_secs: 180 * 86_400,
            invite_retention_secs: 7 * 86_400,
            session_retention_secs: 86_400,
            idempotency_ttl_secs: 86_400,
            dpop_replay_ttl_secs: 600,
            location_interval_seconds: 15,
            transport_provider: "direct".to_string(),
            opentunnel_profile: "default".to_string(),
            opentunnel_route: "fleet".to_string(),
            opentunnel_proxy_protocol: false,
            core_url: None,
            core_token: None,
            db_key_file: None,
            db_key_inline: None,
            db_key_stdin: false,
        }
    }

    /// Resolve the configured database key, if any. Rejects conflicting
    /// sources and never includes the key in error messages.
    pub fn resolve_db_key(&self) -> Result<Option<DbKey>, ConfigError> {
        let sources = self.db_key_file.is_some() as u8
            + self.db_key_inline.is_some() as u8
            + self.db_key_stdin as u8;
        if sources > 1 {
            return Err(ConfigError(
                "configure only one of FLEET_DB_KEY_FILE, FLEET_DB_KEY or FLEET_DB_KEY_STDIN"
                    .to_string(),
            ));
        }
        if self.db_key_stdin {
            return db_key::read_key_from_stdin()
                .map(Some)
                .map_err(|err| ConfigError(err.to_string()));
        }
        if let Some(path) = &self.db_key_file {
            return db_key::load_key_file(Path::new(path))
                .map(Some)
                .map_err(|err| ConfigError(format!("FLEET_DB_KEY_FILE: {err}")));
        }
        Ok(self.db_key_inline.clone())
    }

    /// Load configuration from `FLEET_*` environment variables.
    ///
    /// `FLEET_BIND_ADDR` defaults to `127.0.0.1:8788`; `FLEET_DB_PATH` defaults
    /// to `fleet-node.sqlite3`; `FLEET_NODE_ID`/`FLEET_AGENCY_ID` default to
    /// `node-local`/`agency-local`; `FLEET_ISSUER_AUD` defaults to
    /// `fleet:{agency}:{node}`. `FLEET_ISSUER` and one of `FLEET_ISSUER_JWK`
    /// or `FLEET_JWKS_URL` are required.
    pub fn from_env() -> Result<Self, ConfigError> {
        let bind_addr = env_opt("FLEET_BIND_ADDR").unwrap_or_else(|| DEFAULT_BIND_ADDR.to_string());
        let db_path = env_opt("FLEET_DB_PATH").unwrap_or_else(|| DEFAULT_DB_PATH.to_string());
        let node_id = env_opt("FLEET_NODE_ID").unwrap_or_else(|| "node-local".to_string());
        let agency_id = env_opt("FLEET_AGENCY_ID").unwrap_or_else(|| "agency-local".to_string());
        let admin_token = env_opt("FLEET_ADMIN_TOKEN");
        let issuer = env_opt("FLEET_ISSUER")
            .ok_or_else(|| ConfigError("FLEET_ISSUER is required".to_string()))?;
        let issuer_jwk = env_opt("FLEET_ISSUER_JWK");
        let jwks_url = env_opt("FLEET_JWKS_URL");
        if issuer_jwk.is_none() && jwks_url.is_none() {
            return Err(ConfigError(
                "FLEET_ISSUER_JWK or FLEET_JWKS_URL is required".to_string(),
            ));
        }
        let issuer_aud =
            env_opt("FLEET_ISSUER_AUD").unwrap_or_else(|| format!("fleet:{agency_id}:{node_id}"));
        let public_url = env_opt("FLEET_PUBLIC_URL").map(|u| u.trim_end_matches('/').to_string());
        let allowed_origins = env_opt("FLEET_ALLOWED_ORIGINS")
            .map(|v| {
                v.split(',')
                    .map(|s| s.trim().trim_end_matches('/').to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        let mut cfg = Self::local(
            &agency_id,
            &node_id,
            &issuer,
            KeySource::Static(issuer_jwk.clone().unwrap_or_default()),
        );
        cfg.bind_addr = bind_addr;
        cfg.db_path = db_path;
        cfg.admin_token = admin_token;
        cfg.issuer_aud = issuer_aud;
        cfg.issuer_jwk = issuer_jwk;
        cfg.jwks_url = jwks_url;
        cfg.public_url = public_url;
        cfg.allowed_origins = allowed_origins;
        if let Some(v) = env_parse::<u64>("FLEET_HEARTBEAT_SECS")? {
            cfg.heartbeat_secs = v.max(1);
        }
        if let Some(v) = env_parse::<usize>("FLEET_LIVE_CHANNEL_CAPACITY")? {
            cfg.live_channel_capacity = v.max(8);
        }
        if let Some(v) = env_parse::<usize>("FLEET_MAX_LIVE_CONNECTIONS")? {
            cfg.max_live_connections = v.max(1);
        }
        if let Some(v) = env_opt("FLEET_TRANSPORT") {
            cfg.transport_provider = v.to_ascii_lowercase();
        }
        if let Some(v) = env_opt("FLEET_OPENTUNNEL_PROFILE") {
            cfg.opentunnel_profile = v;
        }
        if let Some(v) = env_opt("FLEET_OPENTUNNEL_ROUTE") {
            cfg.opentunnel_route = v;
        }
        if let Some(v) = env_parse::<bool>("FLEET_OPENTUNNEL_PROXY_PROTOCOL")? {
            cfg.opentunnel_proxy_protocol = v;
        }
        cfg.core_url = env_opt("FLEET_CORE_URL").map(|u| u.trim_end_matches('/').to_string());
        cfg.core_token = env_opt("FLEET_CORE_TOKEN");
        cfg.db_key_file = env_opt("FLEET_DB_KEY_FILE");
        cfg.db_key_stdin = env_flag("FLEET_DB_KEY_STDIN");
        if let Some(text) = env_opt("FLEET_DB_KEY") {
            cfg.db_key_inline = Some(
                DbKey::from_hex(&text)
                    .map_err(|_| ConfigError("FLEET_DB_KEY has an invalid format".to_string()))?,
            );
        }
        let key_sources = cfg.db_key_file.is_some() as u8
            + cfg.db_key_inline.is_some() as u8
            + cfg.db_key_stdin as u8;
        if key_sources > 1 {
            return Err(ConfigError(
                "configure only one of FLEET_DB_KEY_FILE, FLEET_DB_KEY or FLEET_DB_KEY_STDIN"
                    .to_string(),
            ));
        }
        Ok(cfg)
    }

    /// Key source implied by the static/remote settings. Static JWK wins when
    /// both are somehow present in a manually built configuration.
    pub fn key_source(&self) -> Option<KeySource> {
        if let Some(jwk) = &self.issuer_jwk {
            if !jwk.trim().is_empty() {
                return Some(KeySource::Static(jwk.clone()));
            }
        }
        self.jwks_url
            .as_ref()
            .filter(|u| !u.trim().is_empty())
            .map(|u| KeySource::Remote(u.clone()))
    }

    /// Validate configuration invariants before binding a listener.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.node_id.trim().is_empty() || self.node_id.len() > 128 {
            return Err(ConfigError("node id must be 1..=128 characters".into()));
        }
        if self.agency_id.trim().is_empty() || self.agency_id.len() > 128 {
            return Err(ConfigError("agency id must be 1..=128 characters".into()));
        }
        if self.issuer.trim().is_empty() {
            return Err(ConfigError("issuer must not be empty".into()));
        }
        if self.issuer_aud.trim().is_empty() {
            return Err(ConfigError("issuer audience must not be empty".into()));
        }
        if self.key_source().is_none() {
            return Err(ConfigError(
                "an issuer public JWK or JWKS URL is required".into(),
            ));
        }
        if self.db_path.trim().is_empty() {
            return Err(ConfigError("database path must not be empty".into()));
        }
        if self.bind_addr.trim().is_empty() {
            return Err(ConfigError("bind address must not be empty".into()));
        }
        if !matches!(self.transport_provider.as_str(), "direct" | "opentunnel") {
            return Err(ConfigError(
                "FLEET_TRANSPORT must be direct or opentunnel".into(),
            ));
        }
        if self.transport_provider == "opentunnel"
            && (self.opentunnel_profile.trim().is_empty()
                || self.opentunnel_route.trim().is_empty())
        {
            return Err(ConfigError(
                "OpenTunnel profile and route must not be empty".into(),
            ));
        }
        if self.invite_ttl_secs <= 0
            || self.session_ttl_secs <= 0
            || self.location_ttl_ms <= 0
            || self.event_retention_secs <= 0
            || self.audit_retention_secs <= 0
            || self.incident_retention_secs <= 0
            || self.invite_retention_secs <= 0
            || self.session_retention_secs <= 0
            || self.idempotency_ttl_secs <= 0
            || self.dpop_replay_ttl_secs <= 0
        {
            return Err(ConfigError(
                "retention and TTL values must be positive".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    // Environment-mutating tests are serialized with a local mutex and only
    // touch FLEET_* variables in-process.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    const KEYS: [&str; 15] = [
        "FLEET_BIND_ADDR",
        "FLEET_DB_PATH",
        "FLEET_NODE_ID",
        "FLEET_AGENCY_ID",
        "FLEET_ADMIN_TOKEN",
        "FLEET_ISSUER",
        "FLEET_ISSUER_AUD",
        "FLEET_ISSUER_JWK",
        "FLEET_JWKS_URL",
        "FLEET_PUBLIC_URL",
        "FLEET_ALLOWED_ORIGINS",
        "FLEET_HEARTBEAT_SECS",
        "FLEET_DB_KEY_FILE",
        "FLEET_DB_KEY",
        "FLEET_DB_KEY_STDIN",
    ];

    fn clear_env() {
        for k in KEYS {
            env::remove_var(k);
        }
    }

    #[test]
    fn defaults_and_audience() {
        let _guard = ENV_LOCK.lock().unwrap();
        clear_env();
        env::set_var("FLEET_ISSUER", "https://identity.test");
        env::set_var("FLEET_ISSUER_JWK", r#"{"kty":"EC"}"#);
        let cfg = Config::from_env().unwrap();
        assert_eq!(cfg.bind_addr, "127.0.0.1:8788");
        assert_eq!(cfg.db_path, "fleet-node.sqlite3");
        assert_eq!(cfg.node_id, "node-local");
        assert_eq!(cfg.agency_id, "agency-local");
        assert_eq!(cfg.issuer_aud, "fleet:agency-local:node-local");
        assert_eq!(cfg.heartbeat_secs, 30);
        assert_eq!(cfg.invite_ttl_secs, 600);
        assert_eq!(cfg.session_ttl_secs, 300);
        clear_env();
    }

    #[test]
    fn explicit_audience_and_missing_issuer_fail() {
        let _guard = ENV_LOCK.lock().unwrap();
        clear_env();
        assert!(Config::from_env().is_err());
        env::set_var("FLEET_ISSUER", "https://identity.test");
        assert!(Config::from_env().is_err());
        env::set_var("FLEET_JWKS_URL", "https://identity.test/jwks.json");
        env::set_var("FLEET_AGENCY_ID", "agency-9");
        env::set_var("FLEET_NODE_ID", "node-7");
        env::set_var("FLEET_ISSUER_AUD", "fleet:custom");
        let cfg = Config::from_env().unwrap();
        assert_eq!(cfg.issuer_aud, "fleet:custom");
        assert_eq!(
            cfg.key_source(),
            Some(KeySource::Remote("https://identity.test/jwks.json".into()))
        );
        clear_env();
    }
}
