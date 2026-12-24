//! RFC 9449 DPoP proof verification.
//!
//! The verifier checks `typ=dpop+jwt`, the `ES256` allowlist, a public P-256
//! JWK embedded in the header (no private `d`, no URL-selected keys), `htm`,
//! `htu`, `iat`, `jti`, optional `ath` and computes the RFC 7638 thumbprint.
//! Replay protection is stateful and therefore owned by the node: the caller
//! persists `(jti, jkt)` before granting access.

use crate::jws::{KeySet, PublicKey};
use crate::tokens::{constant_time_eq, sha256_b64};
use crate::DPOP_TYP;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use serde::Deserialize;
use serde_json::Value;
use std::fmt;
use url::Url;

/// DPoP verification failure with a stable error code and HTTP status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DpopError {
    pub status: u16,
    pub code: &'static str,
    pub detail: String,
}

impl DpopError {
    fn new(status: u16, code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            status,
            code,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for DpopError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for DpopError {}

/// Verified DPoP proof contents, before replay persistence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedDpop {
    /// RFC 7638 thumbprint of the proof key.
    pub jkt: String,
    /// Unique proof id; the node persists this to reject replays.
    pub jti: String,
    pub iat: i64,
    pub htm: String,
    /// Normalized absolute HTTP target URI without query or fragment.
    pub htu: String,
    pub ath: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DpopClaims {
    jti: String,
    htm: String,
    htu: String,
    iat: i64,
    #[serde(default)]
    ath: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    nonce: Option<String>,
}

/// Canonicalize an absolute HTTP(S) target URI: lowercase scheme and host,
/// drop default ports, drop query/fragment, and use `/` for an empty path.
pub fn normalize_htu(raw: &str) -> Result<String, DpopError> {
    let url = Url::parse(raw)
        .map_err(|_| DpopError::new(401, "invalid_htu", "htu is not an absolute URI"))?;
    let scheme = url.scheme().to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return Err(DpopError::new(
            401,
            "invalid_htu",
            "htu must use http or https",
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(DpopError::new(
            401,
            "invalid_htu",
            "htu must not contain user information",
        ));
    }
    let host = url
        .host_str()
        .ok_or_else(|| DpopError::new(401, "invalid_htu", "htu is missing a host"))?
        .to_ascii_lowercase();
    let default_port = if scheme == "http" { 80 } else { 443 };
    let port = url.port_or_known_default().unwrap_or(default_port);
    let authority = if port == default_port {
        host
    } else {
        format!("{host}:{port}")
    };
    let path = if url.path().is_empty() {
        "/"
    } else {
        url.path()
    };
    Ok(format!("{scheme}://{authority}{path}"))
}

fn decode_segment(segment: &str) -> Result<Vec<u8>, DpopError> {
    URL_SAFE_NO_PAD.decode(segment.as_bytes()).map_err(|_| {
        DpopError::new(
            401,
            "invalid_dpop_proof",
            "DPoP proof is not valid base64url",
        )
    })
}

/// Verify a DPoP proof against the HTTP method, absolute target URI, optional
/// access token (for `ath`) and current time.
///
/// `expected_htu` may include a query string; it is canonicalized together
/// with the proof's `htu` before comparison. `skew_secs` is normally 60.
pub fn verify_dpop(
    proof: &str,
    expected_htm: &str,
    expected_htu: &str,
    access_token: Option<&str>,
    now_secs: i64,
    skew_secs: i64,
) -> Result<VerifiedDpop, DpopError> {
    let parts: Vec<&str> = proof.split('.').collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty()) {
        return Err(DpopError::new(
            401,
            "invalid_dpop_proof",
            "DPoP proof is not a compact JWS",
        ));
    }
    let header_bytes = decode_segment(parts[0])?;
    let payload_bytes = decode_segment(parts[1])?;
    let signature = decode_segment(parts[2])?;
    let header: Value = serde_json::from_slice(&header_bytes)
        .map_err(|_| DpopError::new(401, "invalid_dpop_proof", "DPoP header is not JSON"))?;
    let header_obj = header.as_object().ok_or_else(|| {
        DpopError::new(401, "invalid_dpop_proof", "DPoP header must be an object")
    })?;

    for forbidden in ["jku", "x5u", "x5c", "crit", "b64"] {
        if header_obj.contains_key(forbidden) {
            return Err(DpopError::new(
                401,
                "invalid_dpop_proof",
                format!("DPoP header parameter `{forbidden}` is not allowed"),
            ));
        }
    }
    let alg = header_obj
        .get("alg")
        .and_then(Value::as_str)
        .ok_or_else(|| DpopError::new(401, "invalid_dpop_proof", "DPoP alg header is missing"))?;
    if alg != "ES256" {
        return Err(DpopError::new(
            401,
            "unsupported_dpop_alg",
            "DPoP algorithm must be ES256",
        ));
    }
    let typ = header_obj
        .get("typ")
        .and_then(Value::as_str)
        .ok_or_else(|| DpopError::new(401, "invalid_dpop_typ", "DPoP typ header is missing"))?;
    if !typ.eq_ignore_ascii_case(DPOP_TYP) {
        return Err(DpopError::new(
            401,
            "invalid_dpop_typ",
            "DPoP typ header must be dpop+jwt",
        ));
    }
    let jwk_value = header_obj
        .get("jwk")
        .ok_or_else(|| DpopError::new(401, "invalid_dpop_proof", "DPoP header lacks jwk"))?;
    // PublicKey::from_jwk rejects private `d` and non-P-256 keys.
    let key = PublicKey::from_jwk(jwk_value)
        .map_err(|e| DpopError::new(401, "invalid_dpop_proof", e.detail))?;

    if signature.len() != 64 {
        return Err(DpopError::new(
            401,
            "invalid_dpop_proof",
            "DPoP signature must be 64 bytes",
        ));
    }
    let signing_input = format!("{}.{}", parts[0], parts[1]);
    if !key.verify(signing_input.as_bytes(), &signature) {
        return Err(DpopError::new(
            401,
            "invalid_dpop_proof",
            "DPoP signature verification failed",
        ));
    }

    let claims: DpopClaims = serde_json::from_slice(&payload_bytes)
        .map_err(|_| DpopError::new(401, "invalid_dpop_proof", "DPoP claims are malformed"))?;

    if claims.jti.trim().is_empty() || claims.jti.len() > 256 {
        return Err(DpopError::new(
            401,
            "invalid_dpop_proof",
            "DPoP jti is missing or too long",
        ));
    }
    if claims.htm.is_empty() || !claims.htm.eq_ignore_ascii_case(expected_htm) {
        return Err(DpopError::new(
            401,
            "dpop_htm_mismatch",
            "DPoP htm does not match the HTTP method",
        ));
    }
    let proof_htu = normalize_htu(&claims.htu)
        .map_err(|_| DpopError::new(401, "invalid_htu", "DPoP htu is not a valid target URI"))?;
    let expected = normalize_htu(expected_htu).map_err(|_| {
        DpopError::new(
            500,
            "invalid_htu",
            "expected request URI is not a valid URL",
        )
    })?;
    if proof_htu != expected {
        return Err(DpopError::new(
            401,
            "dpop_htu_mismatch",
            "DPoP htu does not match the request target",
        ));
    }
    let skew = skew_secs.max(0);
    if claims.iat > now_secs.saturating_add(skew) {
        return Err(DpopError::new(
            401,
            "dpop_iat_invalid",
            "DPoP iat is in the future",
        ));
    }
    if claims.iat < now_secs.saturating_sub(skew) {
        return Err(DpopError::new(
            401,
            "dpop_iat_invalid",
            "DPoP proof is too old",
        ));
    }
    if let Some(ath) = &claims.ath {
        let token = access_token.ok_or_else(|| {
            DpopError::new(
                401,
                "invalid_dpop_ath",
                "DPoP ath cannot be validated without an access token",
            )
        })?;
        let expected_ath = sha256_b64(token.as_bytes());
        if !constant_time_eq(ath.as_bytes(), expected_ath.as_bytes()) {
            return Err(DpopError::new(
                401,
                "invalid_dpop_ath",
                "DPoP ath does not match the presented access token",
            ));
        }
    }

    Ok(VerifiedDpop {
        jkt: key.thumbprint().to_string(),
        jti: claims.jti,
        iat: claims.iat,
        htm: claims.htm,
        htu: proof_htu,
        ath: claims.ath,
    })
}

/// Verify a proof and additionally require that `ath` is present and matches
/// the access token. Useful when callers want mandatory token binding.
pub fn verify_dpop_with_ath(
    proof: &str,
    expected_htm: &str,
    expected_htu: &str,
    access_token: &str,
    now_secs: i64,
    skew_secs: i64,
) -> Result<VerifiedDpop, DpopError> {
    let verified = verify_dpop(
        proof,
        expected_htm,
        expected_htu,
        Some(access_token),
        now_secs,
        skew_secs,
    )?;
    if verified.ath.is_none() {
        return Err(DpopError::new(
            401,
            "missing_dpop_ath",
            "DPoP proof must include ath",
        ));
    }
    Ok(verified)
}

/// Parse an issuer JWKS into a [`KeySet`] for callers that fetch remotely.
pub fn parse_jwks(jwks: &str) -> Result<KeySet, crate::jws::JwsError> {
    KeySet::from_jwk_json(jwks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_keys::{sign_raw_parts, EphemeralP256Key};
    use crate::tokens::unix_secs;

    const HTU: &str = "https://node.example/fleet/v1/join";
    const ACCESS: &str = "abc";

    fn proof(key: &EphemeralP256Key, htm: &str, htu: &str, iat: i64, jti: &str) -> String {
        key.sign_dpop(htm, htu, iat, jti, None)
    }

    #[test]
    fn accepts_valid_dpop_proof() {
        let key = EphemeralP256Key::generate(None);
        let now = unix_secs();
        let p = proof(&key, "POST", HTU, now, "jti-1");
        let v = verify_dpop(&p, "POST", HTU, Some("abc"), now, 60).unwrap();
        assert_eq!(v.jkt, key.thumbprint());
        assert_eq!(v.jti, "jti-1");
        assert_eq!(v.htm, "POST");
        assert_eq!(v.htu, HTU);
        assert!(v.ath.is_none());
    }

    #[test]
    fn accepts_optional_ath_matching_access_token() {
        let key = EphemeralP256Key::generate(None);
        let now = unix_secs();
        let ath = sha256_b64(ACCESS.as_bytes());
        let p = key.sign_dpop("POST", HTU, now, "jti-2", Some(&ath));
        let v = verify_dpop(&p, "POST", HTU, Some(ACCESS), now, 60).unwrap();
        assert_eq!(v.ath.as_deref(), Some(ath.as_str()));

        let err = verify_dpop(&p, "POST", HTU, Some("other-token"), now, 60).unwrap_err();
        assert_eq!(err.code, "invalid_dpop_ath");
        let err = verify_dpop(&p, "POST", HTU, None, now, 60).unwrap_err();
        assert_eq!(err.code, "invalid_dpop_ath");
    }

    #[test]
    fn mandatory_ath_helper() {
        let key = EphemeralP256Key::generate(None);
        let now = unix_secs();
        let p = proof(&key, "POST", HTU, now, "jti-3");
        let err = verify_dpop_with_ath(&p, "POST", HTU, ACCESS, now, 60).unwrap_err();
        assert_eq!(err.code, "missing_dpop_ath");
        let p = key.sign_dpop(
            "POST",
            HTU,
            now,
            "jti-4",
            Some(&sha256_b64(ACCESS.as_bytes())),
        );
        assert!(verify_dpop_with_ath(&p, "POST", HTU, ACCESS, now, 60).is_ok());
    }

    #[test]
    fn rejects_wrong_typ_alg_and_missing_jwk() {
        let key = EphemeralP256Key::generate(None);
        let now = unix_secs();
        let payload = serde_json::json!({
            "jti": "jti-5", "htm": "POST", "htu": HTU, "iat": now
        });
        let header = serde_json::json!({
            "typ": "JWT", "alg": "ES256", "jwk": serde_json::from_str::<Value>(&key.public_jwk_json()).unwrap()
        });
        let p = sign_raw_parts(&key, &header, &payload);
        assert_eq!(
            verify_dpop(&p, "POST", HTU, None, now, 60)
                .unwrap_err()
                .code,
            "invalid_dpop_typ"
        );

        let header = serde_json::json!({
            "typ": "dpop+jwt", "alg": "none", "jwk": serde_json::from_str::<Value>(&key.public_jwk_json()).unwrap()
        });
        let p = sign_raw_parts(&key, &header, &payload);
        assert_eq!(
            verify_dpop(&p, "POST", HTU, None, now, 60)
                .unwrap_err()
                .code,
            "unsupported_dpop_alg"
        );

        let header = serde_json::json!({"typ": "dpop+jwt", "alg": "ES256"});
        let p = sign_raw_parts(&key, &header, &payload);
        assert_eq!(
            verify_dpop(&p, "POST", HTU, None, now, 60)
                .unwrap_err()
                .code,
            "invalid_dpop_proof"
        );
    }

    #[test]
    fn rejects_htm_htu_and_query_mismatch() {
        let key = EphemeralP256Key::generate(None);
        let now = unix_secs();
        let p = proof(&key, "POST", HTU, now, "jti-6");
        assert_eq!(
            verify_dpop(&p, "GET", HTU, None, now, 60).unwrap_err().code,
            "dpop_htm_mismatch"
        );
        let err = verify_dpop(
            &p,
            "POST",
            "https://node.example/fleet/v1/session",
            None,
            now,
            60,
        )
        .unwrap_err();
        assert_eq!(err.code, "dpop_htu_mismatch");

        // Default ports and uppercase hosts are normalized.
        let p = proof(
            &key,
            "POST",
            "https://NODE.EXAMPLE:443/fleet/v1/join",
            now,
            "jti-7",
        );
        assert!(verify_dpop(&p, "POST", HTU, None, now, 60).is_ok());
    }

    #[test]
    fn rejects_iat_outside_window() {
        let key = EphemeralP256Key::generate(None);
        let now = unix_secs();
        let old = proof(&key, "POST", HTU, now - 61, "jti-8");
        assert_eq!(
            verify_dpop(&old, "POST", HTU, None, now, 60)
                .unwrap_err()
                .code,
            "dpop_iat_invalid"
        );
        let future = proof(&key, "POST", HTU, now + 61, "jti-9");
        assert_eq!(
            verify_dpop(&future, "POST", HTU, None, now, 60)
                .unwrap_err()
                .code,
            "dpop_iat_invalid"
        );
        let edge = proof(&key, "POST", HTU, now - 60, "jti-10");
        assert!(verify_dpop(&edge, "POST", HTU, None, now, 60).is_ok());
    }

    #[test]
    fn rejects_private_d_and_url_keys_and_bad_signature() {
        let key = EphemeralP256Key::generate(None);
        let now = unix_secs();
        let payload = serde_json::json!({
            "jti": "jti-11", "htm": "POST", "htu": HTU, "iat": now
        });
        let mut jwk: Value = serde_json::from_str(&key.public_jwk_json()).unwrap();
        jwk["d"] = serde_json::json!("secret");
        let header = serde_json::json!({"typ": "dpop+jwt", "alg": "ES256", "jwk": jwk});
        let p = sign_raw_parts(&key, &header, &payload);
        assert_eq!(
            verify_dpop(&p, "POST", HTU, None, now, 60)
                .unwrap_err()
                .code,
            "invalid_dpop_proof"
        );

        let mut header = serde_json::json!({
            "typ": "dpop+jwt", "alg": "ES256",
            "jwk": serde_json::from_str::<Value>(&key.public_jwk_json()).unwrap()
        });
        header["jku"] = serde_json::json!("https://attacker.test/jwks.json");
        let p = sign_raw_parts(&key, &header, &payload);
        assert_eq!(
            verify_dpop(&p, "POST", HTU, None, now, 60)
                .unwrap_err()
                .code,
            "invalid_dpop_proof"
        );

        let other = EphemeralP256Key::generate(None);
        let p = proof(&other, "POST", HTU, now, "jti-12");
        // Replace embedded key with a different key from `key`.
        let parts: Vec<&str> = p.split('.').collect();
        let mut header_json: Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0].as_bytes()).unwrap()).unwrap();
        header_json["jwk"] = serde_json::from_str(&key.public_jwk_json()).unwrap();
        let new_header = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header_json).unwrap());
        let tampered = format!("{new_header}.{}.{}", parts[1], parts[2]);
        assert_eq!(
            verify_dpop(&tampered, "POST", HTU, None, now, 60)
                .unwrap_err()
                .code,
            "invalid_dpop_proof"
        );
    }

    #[test]
    fn ath_uses_base64url_sha256() {
        let h = sha256_b64(ACCESS.as_bytes());
        assert_eq!(h, "ungWv48Bz-pBQUDeXa4iI7ADYaOWF3qctBD_YfIAFa0");
    }
}
