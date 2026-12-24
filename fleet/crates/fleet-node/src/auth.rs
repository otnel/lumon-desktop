//! Issuer key resolution plus request authentication helpers.
//!
//! Courier endpoints use `Authorization: DPoP <token>` plus a fresh `DPoP`
//! proof; admin endpoints use `Authorization: Bearer <FLEET_ADMIN_TOKEN>`.
//! Tokens are never accepted from URLs or cookies.

use axum::http::{HeaderMap, Method, Uri};
use fleet_protocol::dpop::verify_dpop;
use fleet_protocol::jws::{verify_credential, CredentialExpectations, KeySet, VerifiedCredential};
use fleet_protocol::tokens::constant_time_eq;
use fleet_protocol::VerifiedDpop;
use std::sync::RwLock;
use std::time::{Duration, Instant};
use url::Url;

use crate::config::{Config, KeySource};
use crate::error::ApiError;
use crate::store::{AuthContext, Store};

/// Remote JWKS entries are refreshed at most this often.
const REMOTE_JWKS_TTL: Duration = Duration::from_secs(300);
/// Maximum accepted JWKS response size.
const MAX_JWKS_BYTES: usize = 256 * 1024;

/// Cached issuer verification keys.
pub struct IssuerKeys {
    source: KeySource,
    cache: RwLock<CachedKeys>,
    client: reqwest::Client,
}

struct CachedKeys {
    set: KeySet,
    fetched_at: Instant,
}

#[allow(deprecated)]
fn ensure_crypto_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// Load a remote JWKS document using the node's HTTPS client.
async fn fetch_jwks(client: &reqwest::Client, url: &str) -> Result<KeySet, ApiError> {
    let response = client.get(url).send().await.map_err(|_| {
        ApiError::new(
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            "issuer_keys_unavailable",
            "issuer JWKS could not be fetched",
        )
        .retryable()
    })?;
    if !response.status().is_success() {
        return Err(ApiError::new(
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            "issuer_keys_unavailable",
            "issuer JWKS endpoint returned an error",
        )
        .retryable());
    }
    if let Some(len) = response.content_length() {
        if len as usize > MAX_JWKS_BYTES {
            return Err(ApiError::internal(
                "issuer_jwks_invalid",
                "issuer JWKS document is too large",
            ));
        }
    }
    let bytes = response.bytes().await.map_err(|_| {
        ApiError::new(
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            "issuer_keys_unavailable",
            "issuer JWKS body could not be read",
        )
        .retryable()
    })?;
    if bytes.len() > MAX_JWKS_BYTES {
        return Err(ApiError::internal(
            "issuer_jwks_invalid",
            "issuer JWKS document is too large",
        ));
    }
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| ApiError::internal("issuer_jwks_invalid", "issuer JWKS is not valid UTF-8"))?;
    KeySet::from_jwk_json(text).map_err(|e| {
        ApiError::internal(
            "issuer_jwks_invalid",
            format!("issuer JWKS is invalid: {}", e.detail),
        )
    })
}

impl IssuerKeys {
    /// Initialize keys from static JWK/JWKS JSON or by fetching `FLEET_JWKS_URL`.
    pub async fn from_config(config: &Config) -> Result<Self, ApiError> {
        ensure_crypto_provider();
        let source = config.key_source().ok_or_else(|| {
            ApiError::internal(
                "issuer_keys_invalid",
                "no issuer public key source is configured",
            )
        })?;
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|_| {
                ApiError::internal("issuer_keys_invalid", "HTTP client could not start")
            })?;
        let set = match &source {
            KeySource::Static(json) => KeySet::from_jwk_json(json).map_err(|e| {
                ApiError::internal(
                    "issuer_keys_invalid",
                    format!("FLEET_ISSUER_JWK is invalid: {}", e.detail),
                )
            })?,
            KeySource::Remote(url) => fetch_jwks(&client, url).await?,
        };
        Ok(Self {
            source,
            cache: RwLock::new(CachedKeys {
                set,
                fetched_at: Instant::now(),
            }),
            client,
        })
    }

    /// Return the current key set, refreshing remote JWKS when stale.
    pub async fn key_set(&self) -> Result<KeySet, ApiError> {
        if let KeySource::Static(_) = self.source {
            let guard = self.cache.read().map_err(|_| {
                ApiError::internal("issuer_keys_invalid", "issuer key cache poisoned")
            })?;
            return Ok(guard.set.clone());
        }
        let needs_refresh = {
            let guard = self.cache.read().map_err(|_| {
                ApiError::internal("issuer_keys_invalid", "issuer key cache poisoned")
            })?;
            guard.fetched_at.elapsed() >= REMOTE_JWKS_TTL
        };
        if needs_refresh {
            return self.refresh().await;
        }
        let guard = self
            .cache
            .read()
            .map_err(|_| ApiError::internal("issuer_keys_invalid", "issuer key cache poisoned"))?;
        Ok(guard.set.clone())
    }

    /// Force refresh of a remote JWKS. Static configurations simply return the
    /// parsed inline key set.
    pub async fn refresh(&self) -> Result<KeySet, ApiError> {
        match &self.source {
            KeySource::Static(json) => KeySet::from_jwk_json(json).map_err(ApiError::from),
            KeySource::Remote(url) => {
                let set = fetch_jwks(&self.client, url).await?;
                let mut guard = self.cache.write().map_err(|_| {
                    ApiError::internal("issuer_keys_invalid", "issuer key cache poisoned")
                })?;
                guard.set = set.clone();
                guard.fetched_at = Instant::now();
                Ok(set)
            }
        }
    }

    /// Verify a courier credential, refreshing a remote JWKS once on an
    /// unknown `kid` (key rotation).
    pub async fn verify_credential(
        &self,
        token: &str,
        expected: &CredentialExpectations<'_>,
    ) -> Result<VerifiedCredential, ApiError> {
        let keys = self.key_set().await?;
        match verify_credential(token, expected, &keys) {
            Ok(v) => Ok(v),
            Err(first) if first.code == "unknown_key" => {
                if matches!(self.source, KeySource::Remote(_)) {
                    let refreshed = self.refresh().await?;
                    verify_credential(token, expected, &refreshed).map_err(ApiError::from)
                } else {
                    Err(first.into())
                }
            }
            Err(e) => Err(e.into()),
        }
    }
}

/// Compute the absolute request URI used for DPoP `htu` validation.
///
/// When `FLEET_PUBLIC_URL` is configured it is authoritative. Otherwise the
/// node derives `http://<Host><path>` from the HTTP/1.1 `Host` header, and
/// never consults `X-Forwarded-*`, `Forwarded` or the peer address.
pub fn expected_htu(config: &Config, headers: &HeaderMap, path: &str) -> Result<String, ApiError> {
    let path = if path.is_empty() { "/" } else { path };
    if let Some(base) = &config.public_url {
        return Ok(format!("{}{}", base.trim_end_matches('/'), path));
    }
    let host = headers
        .get(axum::http::header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|h| {
            !h.is_empty() && h.len() <= 255 && !h.contains('/') && !h.contains(char::is_whitespace)
        })
        .ok_or_else(|| {
            ApiError::bad_request(
                "missing_host",
                "Host header is required to validate DPoP htu",
            )
        })?;
    Ok(format!("http://{host}{path}"))
}

fn single_header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let first = values.next()?;
    if values.next().is_some() {
        return None;
    }
    first.to_str().ok().map(str::trim).filter(|v| !v.is_empty())
}

fn bearer_or_dpop(headers: &HeaderMap, scheme: &str) -> Result<String, ApiError> {
    let raw = single_header(headers, "authorization").ok_or_else(|| {
        ApiError::unauthorized(
            "missing_authorization",
            format!("Authorization: {scheme} <token> is required"),
        )
    })?;
    let mut parts = raw.split_whitespace();
    let actual_scheme = parts.next().unwrap_or("");
    let token = parts.next().unwrap_or("");
    if !actual_scheme.eq_ignore_ascii_case(scheme) || token.is_empty() || parts.next().is_some() {
        return Err(ApiError::unauthorized(
            "invalid_authorization",
            format!("Authorization header must use the {scheme} scheme with a single token"),
        ));
    }
    Ok(token.to_string())
}

fn require_dpop_header(headers: &HeaderMap) -> Result<&str, ApiError> {
    single_header(headers, "dpop").ok_or_else(|| {
        ApiError::unauthorized("missing_dpop_proof", "DPoP header with a proof is required")
    })
}

/// Verify a Core credential presented with `Authorization: DPoP <credential>`
/// and a matching `DPoP` proof. Persists the proof `jti` before returning.
#[allow(clippy::too_many_arguments)]
pub async fn verify_credential_request(
    keys: &IssuerKeys,
    store: &Store,
    config: &Config,
    method: &Method,
    uri: &Uri,
    headers: &HeaderMap,
    required_scope: &str,
    now_secs: i64,
    now_ms: i64,
) -> Result<(VerifiedDpop, VerifiedCredential), ApiError> {
    let credential_token = bearer_or_dpop(headers, "DPoP")?;
    let proof = require_dpop_header(headers)?;
    let htu = expected_htu(config, headers, uri.path())?;
    let dpop = verify_dpop(
        proof,
        method.as_str(),
        &htu,
        Some(&credential_token),
        now_secs,
        fleet_protocol::CLOCK_SKEW_SECS,
    )?;
    let scopes = [required_scope];
    let mut expected = CredentialExpectations::new(
        &config.issuer,
        &config.issuer_aud,
        &config.agency_id,
        &config.node_id,
        &scopes,
        now_secs,
    );
    expected.dpop_jkt = Some(&dpop.jkt);
    let credential = keys.verify_credential(&credential_token, &expected).await?;
    if !constant_time_eq(credential.jkt.as_bytes(), dpop.jkt.as_bytes()) {
        return Err(ApiError::unauthorized(
            "cnf_mismatch",
            "credential confirmation key does not match the DPoP proof key",
        ));
    }
    store.consume_dpop_jti(
        &dpop.jti,
        &dpop.jkt,
        dpop.iat,
        now_ms.saturating_add(config.dpop_replay_ttl_secs.saturating_mul(1000)),
        now_ms,
    )?;
    Ok((dpop, credential))
}

/// Verify a courier session request (`Authorization: DPoP <sessionToken>` +
/// `DPoP` proof bound to the device key).
#[allow(clippy::too_many_arguments)]
pub fn verify_session_request(
    store: &Store,
    config: &Config,
    method: &Method,
    uri: &Uri,
    headers: &HeaderMap,
    now_secs: i64,
    now_ms: i64,
) -> Result<AuthContext, ApiError> {
    let session_token = bearer_or_dpop(headers, "DPoP")?;
    let proof = require_dpop_header(headers)?;
    let htu = expected_htu(config, headers, uri.path())?;
    let dpop = verify_dpop(
        proof,
        method.as_str(),
        &htu,
        Some(&session_token),
        now_secs,
        fleet_protocol::CLOCK_SKEW_SECS,
    )?;
    // Replay protection is persisted before any session or business lookup.
    store.consume_dpop_jti(
        &dpop.jti,
        &dpop.jkt,
        dpop.iat,
        now_ms.saturating_add(config.dpop_replay_ttl_secs.saturating_mul(1000)),
        now_ms,
    )?;
    let auth = store.authenticate_session(&session_token, &dpop.jkt, now_ms)?;
    Ok(auth)
}

/// Validate the admin bearer token. Missing server token means the admin API
/// is disabled (503); bad/missing caller token is 401; comparison is constant
/// time.
pub fn require_admin(config: &Config, headers: &HeaderMap) -> Result<(), ApiError> {
    let expected = config.admin_token.as_deref().ok_or_else(|| {
        ApiError::new(
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            "admin_not_configured",
            "admin API is disabled because FLEET_ADMIN_TOKEN is not configured",
        )
    })?;
    let presented = bearer_or_dpop(headers, "Bearer").map_err(|_| {
        ApiError::unauthorized("admin_unauthorized", "admin Bearer token is required")
    })?;
    if !constant_time_eq(presented.as_bytes(), expected.as_bytes()) {
        return Err(ApiError::unauthorized(
            "admin_unauthorized",
            "admin Bearer token is not valid",
        ));
    }
    Ok(())
}

fn normalized_authority(url: &Url) -> Option<(String, String)> {
    let scheme = url.scheme().to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    let default_port = if scheme == "http" { 80 } else { 443 };
    let port = url.port_or_known_default().unwrap_or(default_port);
    let authority = if port == default_port {
        host
    } else {
        format!("{host}:{port}")
    };
    Some((scheme, authority))
}

fn host_authority(host_header: &str, scheme: &str) -> Option<String> {
    let host = host_header.trim();
    if host.is_empty()
        || host.len() > 255
        || host
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '/' | '\\' | '@' | '?' | '#'))
    {
        return None;
    }
    let (name, port) = if let Some(rest) = host.strip_prefix('[') {
        let end = rest.find(']')?;
        let name = format!("[{}]", &rest[..end]);
        let after = &rest[end + 1..];
        let port = if let Some(p) = after.strip_prefix(':') {
            Some(p.parse::<u16>().ok()?)
        } else if after.is_empty() {
            None
        } else {
            return None;
        };
        (name, port)
    } else if let Some((name, p)) = host.rsplit_once(':') {
        if name.contains(':') || p.is_empty() {
            return None;
        }
        (name.to_string(), Some(p.parse::<u16>().ok()?))
    } else {
        (host.to_string(), None)
    };
    let default_port = if scheme == "http" { 80 } else { 443 };
    let port = port.unwrap_or(default_port);
    let name = name.to_ascii_lowercase();
    Some(if port == default_port {
        name
    } else {
        format!("{name}:{port}")
    })
}

/// Validate the WebSocket `Origin` header when a browser supplies one.
///
/// Non-browser clients (no Origin) are accepted. Present origins must either
/// be explicitly listed in `FLEET_ALLOWED_ORIGINS` or be same-origin with the
/// request `Host` header. `null` and opaque origins are rejected.
pub fn validate_origin(config: &Config, headers: &HeaderMap) -> Result<(), ApiError> {
    let mut values = headers.get_all("origin").iter();
    let Some(first) = values.next() else {
        return Ok(());
    };
    if values.next().is_some() {
        return Err(ApiError::forbidden(
            "origin_not_allowed",
            "multiple Origin headers are not allowed",
        ));
    }
    let origin_raw = first
        .to_str()
        .map_err(|_| ApiError::forbidden("origin_not_allowed", "Origin header is not valid"))?;
    let origin = origin_raw.trim().trim_end_matches('/');
    if origin.is_empty() || origin.eq_ignore_ascii_case("null") {
        return Err(ApiError::forbidden(
            "origin_not_allowed",
            "Origin is not allowed",
        ));
    }
    if config
        .allowed_origins
        .iter()
        .any(|allowed| allowed.trim_end_matches('/').eq_ignore_ascii_case(origin))
    {
        return Ok(());
    }
    let parsed = Url::parse(origin).map_err(|_| {
        ApiError::forbidden("origin_not_allowed", "Origin header is not a valid URI")
    })?;
    let Some((scheme, authority)) = normalized_authority(&parsed) else {
        return Err(ApiError::forbidden(
            "origin_not_allowed",
            "Origin must be an http or https origin",
        ));
    };
    let host_header = headers
        .get(axum::http::header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    match host_authority(host_header, &scheme) {
        Some(host_authority) if host_authority == authority => Ok(()),
        _ => Err(ApiError::forbidden(
            "origin_not_allowed",
            "Origin is not allowed for this node",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;
    use fleet_protocol::test_keys::EphemeralP256Key;

    fn cfg_with_public_url() -> Config {
        Config::local(
            "agency-1",
            "node-1",
            "https://identity.test",
            KeySource::Static("{\"kty\":\"EC\"}".into()),
        )
    }

    #[test]
    fn htu_uses_public_url_or_host_never_forwarded_headers() {
        let mut cfg = cfg_with_public_url();
        let mut headers = HeaderMap::new();
        headers.insert("host", HeaderValue::from_static("127.0.0.1:8788"));
        headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));
        headers.insert("x-forwarded-host", HeaderValue::from_static("evil.test"));
        assert_eq!(
            expected_htu(&cfg, &headers, "/fleet/v1/join").unwrap(),
            "http://127.0.0.1:8788/fleet/v1/join"
        );
        cfg.public_url = Some("https://fleet.agency.test/".into());
        assert_eq!(
            expected_htu(&cfg, &headers, "/fleet/v1/join").unwrap(),
            "https://fleet.agency.test/fleet/v1/join"
        );
    }

    #[test]
    fn origin_validation_rules() {
        let mut cfg = cfg_with_public_url();
        let mut headers = HeaderMap::new();
        headers.insert("host", HeaderValue::from_static("127.0.0.1:8788"));
        assert!(validate_origin(&cfg, &headers).is_ok()); // no Origin header

        headers.insert("origin", HeaderValue::from_static("http://127.0.0.1:8788"));
        assert!(validate_origin(&cfg, &headers).is_ok());
        headers.insert("origin", HeaderValue::from_static("https://evil.test"));
        assert_eq!(
            validate_origin(&cfg, &headers).unwrap_err().code,
            "origin_not_allowed"
        );
        headers.insert("origin", HeaderValue::from_static("null"));
        assert!(validate_origin(&cfg, &headers).is_err());

        cfg.allowed_origins = vec!["https://console.agency.test".into()];
        headers.insert(
            "origin",
            HeaderValue::from_static("https://console.agency.test"),
        );
        assert!(validate_origin(&cfg, &headers).is_ok());
        headers.insert(
            "origin",
            HeaderValue::from_static("http://console.agency.test"),
        );
        assert!(validate_origin(&cfg, &headers).is_err());
    }

    #[test]
    fn admin_bearer_checks() {
        let mut cfg = cfg_with_public_url();
        let mut headers = HeaderMap::new();
        // No configured token -> admin disabled.
        assert_eq!(
            require_admin(&cfg, &headers).unwrap_err().status,
            axum::http::StatusCode::SERVICE_UNAVAILABLE
        );
        cfg.admin_token = Some("test-admin-secret".into());
        assert_eq!(
            require_admin(&cfg, &headers).unwrap_err().status,
            axum::http::StatusCode::UNAUTHORIZED
        );
        headers.insert(
            "authorization",
            HeaderValue::from_static("Bearer wrong-secret"),
        );
        assert_eq!(
            require_admin(&cfg, &headers).unwrap_err().code,
            "admin_unauthorized"
        );
        headers.insert(
            "authorization",
            HeaderValue::from_static("Bearer test-admin-secret"),
        );
        assert!(require_admin(&cfg, &headers).is_ok());
        headers.insert(
            "authorization",
            HeaderValue::from_static("DPoP test-admin-secret"),
        );
        assert!(require_admin(&cfg, &headers).is_err());
    }

    #[test]
    fn dpop_authorization_scheme_is_strict() {
        let mut headers = HeaderMap::new();
        headers.insert("authorization", HeaderValue::from_static("Bearer abc"));
        assert_eq!(
            bearer_or_dpop(&headers, "DPoP").unwrap_err().code,
            "invalid_authorization"
        );
        headers.insert("authorization", HeaderValue::from_static("dpop abc"));
        assert_eq!(bearer_or_dpop(&headers, "DPoP").unwrap(), "abc");
        headers.insert("authorization", HeaderValue::from_static("DPoP a b"));
        assert!(bearer_or_dpop(&headers, "DPoP").is_err());
    }

    #[test]
    fn htu_host_parsing_handles_ipv6_and_default_ports() {
        assert_eq!(
            host_authority("example.test", "http").unwrap(),
            "example.test"
        );
        assert_eq!(
            host_authority("example.test:80", "http").unwrap(),
            "example.test"
        );
        assert_eq!(
            host_authority("example.test:443", "https").unwrap(),
            "example.test"
        );
        assert_eq!(
            host_authority("example.test:8443", "https").unwrap(),
            "example.test:8443"
        );
        assert_eq!(host_authority("[::1]:8788", "http").unwrap(), "[::1]:8788");
        assert!(host_authority("evil.test/path", "http").is_none());
    }

    #[tokio::test]
    async fn static_issuer_keys_parse() {
        let key = EphemeralP256Key::generate(Some("issuer-1"));
        let cfg = Config::local(
            "agency-1",
            "node-1",
            "https://identity.test",
            KeySource::Static(key.public_jwks_json()),
        );
        let keys = IssuerKeys::from_config(&cfg).await.unwrap();
        assert_eq!(keys.key_set().await.unwrap().len(), 1);
    }
}
