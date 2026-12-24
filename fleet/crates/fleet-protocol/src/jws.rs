//! Strict compact JWS (ES256 / P-256) verification for courier credentials.
//!
//! Deliberately narrow: only `ES256` is accepted, the JOSE `typ` header and the
//! `typ` claim must both equal the configured credential type, keys are
//! resolved through [`KeySet`] and never from token-embedded `jwk`/`jku`/
//! `x5u`/`x5c` headers, and issuer, audience, agency, node, scope, timestamps
//! and confirmation thumbprint are all checked.

use crate::tokens::{sha256_b64, unix_secs};
use crate::{CLOCK_SKEW_SECS, CREDENTIAL_TYP};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use ring::signature::{UnparsedPublicKey, ECDSA_P256_SHA256_FIXED};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

/// Verification failure with a stable error code and suggested HTTP status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JwsError {
    pub status: u16,
    pub code: &'static str,
    pub detail: String,
}

impl JwsError {
    fn new(status: u16, code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            status,
            code,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for JwsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for JwsError {}

/// JWT `aud` claim: either a single string or an array of strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Aud {
    One(String),
    Many(Vec<String>),
}

impl Aud {
    pub fn contains(&self, expected: &str) -> bool {
        match self {
            Aud::One(v) => v == expected,
            Aud::Many(values) => values.iter().any(|v| v == expected),
        }
    }
}

/// DPoP confirmation claim (`cnf.jkt`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Confirmation {
    pub jkt: String,
}

/// Courier credential claims (Fleet v1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CourierClaims {
    pub iss: String,
    pub aud: Aud,
    pub sub: String,
    pub typ: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nbf: Option<i64>,
    pub iat: i64,
    pub exp: i64,
    pub jti: String,
    pub agency_id: String,
    pub node_id: String,
    pub verification: String,
    pub verification_epoch: u64,
    pub scope: String,
    pub cnf: Confirmation,
}

impl CourierClaims {
    /// Convenience constructor used by issuers, documentation and tests.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        issuer: impl Into<String>,
        audience: impl Into<String>,
        sub: impl Into<String>,
        agency_id: impl Into<String>,
        node_id: impl Into<String>,
        now_secs: i64,
        lifetime_secs: i64,
        jti: impl Into<String>,
        scope: impl Into<String>,
        jkt: impl Into<String>,
    ) -> Self {
        Self {
            iss: issuer.into(),
            aud: Aud::One(audience.into()),
            sub: sub.into(),
            typ: CREDENTIAL_TYP.to_string(),
            nbf: Some(now_secs),
            iat: now_secs,
            exp: now_secs + lifetime_secs,
            jti: jti.into(),
            agency_id: agency_id.into(),
            node_id: node_id.into(),
            verification: "VERIFIED".to_string(),
            verification_epoch: 1,
            scope: scope.into(),
            cnf: Confirmation { jkt: jkt.into() },
        }
    }
}

/// Public P-256 verification key parsed from a JWK.
#[derive(Clone)]
pub struct PublicKey {
    pub kid: Option<String>,
    pub x: [u8; 32],
    pub y: [u8; 32],
    /// Uncompressed SEC1 point `0x04 || X || Y`.
    sec1: Vec<u8>,
    thumbprint: String,
}

impl fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PublicKey")
            .field("kid", &self.kid)
            .field("thumbprint", &self.thumbprint)
            .finish_non_exhaustive()
    }
}

impl PublicKey {
    /// Parse a public EC P-256 JWK. Private key material (`d`) is rejected.
    pub fn from_jwk(value: &Value) -> Result<Self, JwsError> {
        let obj = value
            .as_object()
            .ok_or_else(|| JwsError::new(401, "invalid_key", "JWK must be a JSON object"))?;
        if obj.contains_key("d") {
            return Err(JwsError::new(
                401,
                "invalid_key",
                "private key material is not accepted in a verification JWK",
            ));
        }
        let kty = obj
            .get("kty")
            .and_then(Value::as_str)
            .ok_or_else(|| JwsError::new(401, "invalid_key", "JWK is missing kty"))?;
        if kty != "EC" {
            return Err(JwsError::new(
                401,
                "invalid_key",
                "only EC P-256 keys are supported",
            ));
        }
        let crv = obj
            .get("crv")
            .and_then(Value::as_str)
            .ok_or_else(|| JwsError::new(401, "invalid_key", "JWK is missing crv"))?;
        if crv != "P-256" {
            return Err(JwsError::new(
                401,
                "invalid_key",
                "only the P-256 curve is supported",
            ));
        }
        if let Some(alg) = obj.get("alg").and_then(Value::as_str) {
            if alg != "ES256" {
                return Err(JwsError::new(
                    401,
                    "invalid_key",
                    "JWK alg must be ES256 when present",
                ));
            }
        }
        let x_b64 = obj
            .get("x")
            .and_then(Value::as_str)
            .ok_or_else(|| JwsError::new(401, "invalid_key", "JWK is missing x"))?;
        let y_b64 = obj
            .get("y")
            .and_then(Value::as_str)
            .ok_or_else(|| JwsError::new(401, "invalid_key", "JWK is missing y"))?;
        let x_vec = URL_SAFE_NO_PAD
            .decode(x_b64.as_bytes())
            .map_err(|_| JwsError::new(401, "invalid_key", "JWK x is not base64url"))?;
        let y_vec = URL_SAFE_NO_PAD
            .decode(y_b64.as_bytes())
            .map_err(|_| JwsError::new(401, "invalid_key", "JWK y is not base64url"))?;
        if x_vec.len() != 32 || y_vec.len() != 32 {
            return Err(JwsError::new(
                401,
                "invalid_key",
                "P-256 coordinates must be 32 bytes",
            ));
        }
        let mut x = [0u8; 32];
        let mut y = [0u8; 32];
        x.copy_from_slice(&x_vec);
        y.copy_from_slice(&y_vec);
        // Preserve the base64url spellings from the JWK for RFC 7638
        // thumbprinting; producers emit canonical unpadded base64url.
        let x_b64_clean = URL_SAFE_NO_PAD.encode(x);
        let y_b64_clean = URL_SAFE_NO_PAD.encode(y);
        let canonical = format!(
            "{{\"crv\":\"P-256\",\"kty\":\"EC\",\"x\":\"{x_b64_clean}\",\"y\":\"{y_b64_clean}\"}}"
        );
        let thumbprint = sha256_b64(canonical.as_bytes());
        let mut sec1 = Vec::with_capacity(65);
        sec1.push(0x04);
        sec1.extend_from_slice(&x);
        sec1.extend_from_slice(&y);
        let kid = obj
            .get("kid")
            .and_then(Value::as_str)
            .filter(|k| !k.is_empty())
            .map(ToOwned::to_owned);
        Ok(Self {
            kid,
            x,
            y,
            sec1,
            thumbprint,
        })
    }

    /// RFC 7638 JWK SHA-256 thumbprint (unpadded base64url).
    pub fn thumbprint(&self) -> &str {
        &self.thumbprint
    }

    /// Verify a raw 64-byte JWS ES256 signature over `signing_input`.
    pub fn verify(&self, signing_input: &[u8], signature: &[u8]) -> bool {
        if signature.len() != 64 {
            return false;
        }
        let key = UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, &self.sec1);
        key.verify(signing_input, signature).is_ok()
    }
}

/// Set of issuer keys used to verify credentials.
#[derive(Debug, Clone, Default)]
pub struct KeySet {
    keys: Vec<PublicKey>,
}

impl KeySet {
    /// Empty key set.
    pub fn new() -> Self {
        Self { keys: Vec::new() }
    }

    /// Build from a list of already parsed keys.
    pub fn from_keys(keys: Vec<PublicKey>) -> Self {
        Self { keys }
    }

    /// Number of keys in the set.
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Whether the set has no keys.
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// Parse either a single JWK object or a JWKS (`{"keys":[...]}`) document.
    pub fn from_jwk_json(input: &str) -> Result<Self, JwsError> {
        let value: Value = serde_json::from_str(input)
            .map_err(|_| JwsError::new(500, "issuer_keys_invalid", "issuer key JSON is invalid"))?;
        Self::from_value(&value)
    }

    /// Parse a JWK or JWKS [`Value`].
    pub fn from_value(value: &Value) -> Result<Self, JwsError> {
        let keys = if let Some(array) = value.get("keys").and_then(Value::as_array) {
            if array.is_empty() {
                return Err(JwsError::new(
                    500,
                    "issuer_keys_invalid",
                    "issuer JWKS contains no keys",
                ));
            }
            let mut parsed = Vec::with_capacity(array.len());
            for item in array {
                parsed.push(PublicKey::from_jwk(item)?);
            }
            parsed
        } else {
            vec![PublicKey::from_jwk(value)?]
        };
        // Reject duplicate kids outright: key selection must be unambiguous.
        let mut seen = std::collections::HashSet::new();
        for key in &keys {
            if let Some(kid) = &key.kid {
                if !seen.insert(kid.clone()) {
                    return Err(JwsError::new(
                        500,
                        "issuer_keys_invalid",
                        "issuer JWKS contains duplicate kid values",
                    ));
                }
            }
        }
        Ok(Self { keys })
    }

    /// Resolve a signing key by `kid`. A token without `kid` is only accepted
    /// when the set contains exactly one key.
    pub fn find(&self, kid: Option<&str>) -> Result<&PublicKey, JwsError> {
        match kid {
            Some(kid) => self
                .keys
                .iter()
                .find(|k| k.kid.as_deref() == Some(kid))
                .ok_or_else(|| JwsError::new(401, "unknown_key", "no issuer key matches kid")),
            None => {
                if self.keys.len() == 1 {
                    Ok(&self.keys[0])
                } else {
                    Err(JwsError::new(
                        401,
                        "unknown_key",
                        "token must carry kid when multiple issuer keys are configured",
                    ))
                }
            }
        }
    }
}

/// Inputs that bind a credential to this node, purpose and moment in time.
#[derive(Debug, Clone)]
pub struct CredentialExpectations<'a> {
    pub issuer: &'a str,
    pub audience: &'a str,
    pub agency_id: &'a str,
    pub node_id: &'a str,
    pub required_scopes: &'a [&'a str],
    /// Expected DPoP JWK thumbprint, compared with `cnf.jkt` when supplied.
    pub dpop_jkt: Option<&'a str>,
    pub now_secs: i64,
    pub skew_secs: i64,
}

impl<'a> CredentialExpectations<'a> {
    /// Expectations using the default 60-second clock skew and the Fleet v1
    /// credential type.
    pub fn new(
        issuer: &'a str,
        audience: &'a str,
        agency_id: &'a str,
        node_id: &'a str,
        required_scopes: &'a [&'a str],
        now_secs: i64,
    ) -> Self {
        Self {
            issuer,
            audience,
            agency_id,
            node_id,
            required_scopes,
            dpop_jkt: None,
            now_secs,
            skew_secs: CLOCK_SKEW_SECS,
        }
    }
}

/// Verified, typed credential contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedCredential {
    pub iss: String,
    pub aud: String,
    pub sub: String,
    pub typ: String,
    pub iat: i64,
    pub nbf: Option<i64>,
    pub exp: i64,
    pub jti: String,
    pub agency_id: String,
    pub node_id: String,
    pub verification: String,
    pub verification_epoch: u64,
    pub scopes: Vec<String>,
    pub jkt: String,
    pub kid: Option<String>,
}

impl VerifiedCredential {
    /// Whether the space-delimited `scope` claim includes `scope`.
    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes.iter().any(|s| s == scope)
    }
}

fn b64_decode(segment: &str, what: &str) -> Result<Vec<u8>, JwsError> {
    URL_SAFE_NO_PAD
        .decode(segment.as_bytes())
        .map_err(|_| JwsError::new(401, "malformed_token", format!("{what} is not base64url")))
}

/// Verify a compact JWS courier credential.
///
/// `typ` is required both in the JOSE header and in the claims and must equal
/// [`CREDENTIAL_TYP`]. Any `jwk`, `jku`, `x5u`, `x5c`, `crit` or `b64` header is
/// rejected; key material only comes from `keys`.
pub fn verify_credential(
    token: &str,
    expected: &CredentialExpectations<'_>,
    keys: &KeySet,
) -> Result<VerifiedCredential, JwsError> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty()) {
        return Err(JwsError::new(
            401,
            "malformed_token",
            "credential is not a compact JWS",
        ));
    }
    let header_bytes = b64_decode(parts[0], "header")?;
    let payload_bytes = b64_decode(parts[1], "payload")?;
    let signature = b64_decode(parts[2], "signature")?;
    let header: Value = serde_json::from_slice(&header_bytes)
        .map_err(|_| JwsError::new(401, "malformed_token", "credential header is not JSON"))?;
    let header_obj = header.as_object().ok_or_else(|| {
        JwsError::new(
            401,
            "malformed_token",
            "credential header must be an object",
        )
    })?;

    // Reject token-embedded or URL-selected keys before doing anything else.
    for forbidden in ["jwk", "jku", "x5u", "x5c", "crit", "b64"] {
        if header_obj.contains_key(forbidden) {
            let code = if forbidden == "crit" {
                "unsupported_crit"
            } else if forbidden == "b64" {
                "unsupported_header"
            } else {
                "embedded_key_not_allowed"
            };
            return Err(JwsError::new(
                401,
                code,
                format!("credential header parameter `{forbidden}` is not allowed"),
            ));
        }
    }

    let alg = header_obj
        .get("alg")
        .and_then(Value::as_str)
        .ok_or_else(|| JwsError::new(401, "unsupported_alg", "credential alg is missing"))?;
    // Allowlist: exactly ES256. `none`, HS256, RS256 and all others fail.
    if alg != "ES256" {
        return Err(JwsError::new(
            401,
            "unsupported_alg",
            "credential algorithm must be ES256",
        ));
    }
    let typ = header_obj
        .get("typ")
        .and_then(Value::as_str)
        .ok_or_else(|| JwsError::new(401, "invalid_typ", "credential header typ is missing"))?;
    if typ != CREDENTIAL_TYP {
        return Err(JwsError::new(
            401,
            "invalid_typ",
            "credential header typ is not accepted",
        ));
    }
    let kid = match header_obj.get("kid") {
        None | Some(Value::Null) => None,
        Some(Value::String(k)) if !k.is_empty() && k.len() <= 256 => Some(k.as_str()),
        _ => {
            return Err(JwsError::new(
                401,
                "malformed_token",
                "credential kid must be a non-empty string",
            ))
        }
    };

    let key = keys.find(kid)?;
    let signing_input = format!("{}.{}", parts[0], parts[1]);
    if !key.verify(signing_input.as_bytes(), &signature) {
        return Err(JwsError::new(
            401,
            "invalid_signature",
            "credential signature verification failed",
        ));
    }

    let claims: CourierClaims = serde_json::from_slice(&payload_bytes)
        .map_err(|_| JwsError::new(401, "invalid_claims", "credential claims are malformed"))?;

    let skew = expected.skew_secs.max(0);
    if claims.typ != CREDENTIAL_TYP {
        return Err(JwsError::new(
            401,
            "invalid_typ",
            "credential claim typ is not accepted",
        ));
    }
    if claims.iss != expected.issuer {
        return Err(JwsError::new(
            401,
            "invalid_issuer",
            "credential issuer is not trusted by this node",
        ));
    }
    if !claims.aud.contains(expected.audience) {
        return Err(JwsError::new(
            403,
            "invalid_audience",
            "credential audience does not target this agency node",
        ));
    }
    if claims.agency_id != expected.agency_id || claims.node_id != expected.node_id {
        return Err(JwsError::new(
            403,
            "cross_tenant",
            "credential is bound to a different agency or node",
        ));
    }
    if claims.jti.trim().is_empty() || claims.jti.len() > 256 {
        return Err(JwsError::new(
            401,
            "invalid_claims",
            "credential jti is missing or too long",
        ));
    }
    if claims.sub.trim().is_empty() || claims.sub.len() > 256 {
        return Err(JwsError::new(
            401,
            "invalid_claims",
            "credential subject is missing or too long",
        ));
    }
    if claims.exp <= claims.iat {
        return Err(JwsError::new(
            401,
            "invalid_claims",
            "credential exp must be after iat",
        ));
    }
    if expected.now_secs > claims.exp.saturating_add(skew) {
        return Err(JwsError::new(
            401,
            "token_expired",
            "credential has expired",
        ));
    }
    if let Some(nbf) = claims.nbf {
        if expected.now_secs.saturating_add(skew) < nbf {
            return Err(JwsError::new(
                401,
                "token_not_yet_valid",
                "credential is not valid yet",
            ));
        }
    }
    if claims.iat > expected.now_secs.saturating_add(skew) {
        return Err(JwsError::new(
            401,
            "invalid_iat",
            "credential iat is in the future",
        ));
    }
    if claims.verification != "VERIFIED" {
        return Err(JwsError::new(
            403,
            "not_verified",
            "courier is not verified for fleet operations",
        ));
    }
    if claims.cnf.jkt.trim().is_empty() || claims.cnf.jkt.len() > 256 {
        return Err(JwsError::new(
            401,
            "invalid_claims",
            "credential cnf.jkt is missing or invalid",
        ));
    }
    if let Some(expected_jkt) = expected.dpop_jkt {
        if !crate::tokens::constant_time_eq(claims.cnf.jkt.as_bytes(), expected_jkt.as_bytes()) {
            return Err(JwsError::new(
                401,
                "cnf_mismatch",
                "credential confirmation key does not match the DPoP proof key",
            ));
        }
    }

    let scopes: Vec<String> = claims
        .scope
        .split_whitespace()
        .map(ToOwned::to_owned)
        .collect();
    for required in expected.required_scopes {
        if !scopes.iter().any(|s| s == required) {
            return Err(JwsError::new(
                403,
                "insufficient_scope",
                format!("credential lacks required scope `{required}`"),
            ));
        }
    }

    Ok(VerifiedCredential {
        iss: claims.iss,
        aud: expected.audience.to_string(),
        sub: claims.sub,
        typ: claims.typ,
        iat: claims.iat,
        nbf: claims.nbf,
        exp: claims.exp,
        jti: claims.jti,
        agency_id: claims.agency_id,
        node_id: claims.node_id,
        verification: claims.verification,
        verification_epoch: claims.verification_epoch,
        scopes,
        jkt: claims.cnf.jkt,
        kid: kid.map(ToOwned::to_owned),
    })
}

/// Convenience helper for callers that only need "is this credential valid
/// right now for this node and scope?".
pub fn verify_credential_now(
    token: &str,
    issuer: &str,
    audience: &str,
    agency_id: &str,
    node_id: &str,
    required_scopes: &[&str],
    keys: &KeySet,
) -> Result<VerifiedCredential, JwsError> {
    let now = unix_secs();
    let expected =
        CredentialExpectations::new(issuer, audience, agency_id, node_id, required_scopes, now);
    verify_credential(token, &expected, keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_keys::{sign_raw_parts, EphemeralP256Key};
    use crate::{SCOPE_JOIN, SCOPE_SESSION};

    fn fixture() -> (
        EphemeralP256Key,
        EphemeralP256Key,
        KeySet,
        i64,
        CourierClaims,
    ) {
        let issuer_key = EphemeralP256Key::generate(Some("issuer-2026"));
        let dpop_key = EphemeralP256Key::generate(None);
        let keys = KeySet::from_jwk_json(&issuer_key.public_jwks_json()).unwrap();
        let now = 1_800_000_000;
        let claims = CourierClaims::new(
            "https://identity.test",
            "fleet:agency-1:node-1",
            "pairwise-sub-1",
            "agency-1",
            "node-1",
            now,
            900,
            "cred-1",
            "fleet:join fleet:session",
            dpop_key.thumbprint(),
        );
        (issuer_key, dpop_key, keys, now, claims)
    }

    fn expectations<'a>(now: i64) -> CredentialExpectations<'a> {
        let mut e = CredentialExpectations::new(
            "https://identity.test",
            "fleet:agency-1:node-1",
            "agency-1",
            "node-1",
            &[SCOPE_JOIN],
            now,
        );
        e.skew_secs = CLOCK_SKEW_SECS;
        e
    }

    #[test]
    fn accepts_valid_es256_credential() {
        let (key, dpop, keys, now, claims) = fixture();
        let token = key.sign_credential(&claims);
        let verified = verify_credential(&token, &expectations(now + 10), &keys).unwrap();
        assert_eq!(verified.sub, "pairwise-sub-1");
        assert_eq!(verified.jkt, dpop.thumbprint());
        assert!(verified.has_scope(SCOPE_JOIN));
        assert!(verified.has_scope(SCOPE_SESSION));
    }

    #[test]
    fn accepts_audience_array() {
        let (key, _dpop, keys, now, mut claims) = fixture();
        claims.aud = Aud::Many(vec!["other".into(), "fleet:agency-1:node-1".into()]);
        let token = key.sign_credential(&claims);
        assert!(verify_credential(&token, &expectations(now), &keys).is_ok());
    }

    #[test]
    fn rejects_alg_none_and_other_algorithms() {
        let (_key, _dpop, keys, now, claims) = fixture();
        let header =
            serde_json::json!({"alg": "none", "typ": CREDENTIAL_TYP, "kid": "issuer-2026"});
        let payload = serde_json::to_value(&claims).unwrap();
        let h = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).unwrap());
        let p = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&payload).unwrap());
        // Non-empty dummy signature so the algorithm allowlist is reached
        // before the compact-JWS shape check.
        let token = format!("{h}.{p}.{}", URL_SAFE_NO_PAD.encode([0u8; 64]));
        let err = verify_credential(&token, &expectations(now), &keys).unwrap_err();
        assert_eq!(err.code, "unsupported_alg");

        let header =
            serde_json::json!({"alg": "HS256", "typ": CREDENTIAL_TYP, "kid": "issuer-2026"});
        let h = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).unwrap());
        let token = format!("{h}.{p}.{}", URL_SAFE_NO_PAD.encode([0u8; 32]));
        let err = verify_credential(&token, &expectations(now), &keys).unwrap_err();
        assert_eq!(err.code, "unsupported_alg");
    }

    #[test]
    fn rejects_embedded_jwk_jku_x5u_and_crit() {
        let (key, _dpop, keys, now, claims) = fixture();
        for (member, value) in [
            ("jwk", serde_json::json!({"kty": "EC"})),
            ("jku", serde_json::json!("https://attacker.test/jwks.json")),
            ("x5u", serde_json::json!("https://attacker.test/cert.pem")),
            ("crit", serde_json::json!(["exp"])),
        ] {
            let mut header = serde_json::json!({
                "alg": "ES256", "typ": CREDENTIAL_TYP, "kid": "issuer-2026"
            });
            header[member] = value;
            let token = sign_raw_parts(&key, &header, &serde_json::to_value(&claims).unwrap());
            let err = verify_credential(&token, &expectations(now), &keys).unwrap_err();
            assert!(
                matches!(err.code, "embedded_key_not_allowed" | "unsupported_crit"),
                "unexpected code {} for {member}",
                err.code
            );
        }
    }

    #[test]
    fn rejects_tampering_and_wrong_key() {
        let (key, _dpop, keys, now, claims) = fixture();
        let token = key.sign_credential(&claims);
        let mut parts: Vec<String> = token.split('.').map(ToOwned::to_owned).collect();
        let mut payload: Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1].as_bytes()).unwrap()).unwrap();
        payload["sub"] = serde_json::json!("attacker");
        parts[1] = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&payload).unwrap());
        let err = verify_credential(&parts.join("."), &expectations(now), &keys).unwrap_err();
        assert_eq!(err.code, "invalid_signature");

        let other = EphemeralP256Key::generate(Some("issuer-2026"));
        let token = other.sign_credential(&claims);
        let err = verify_credential(&token, &expectations(now), &keys).unwrap_err();
        assert_eq!(err.code, "invalid_signature");
    }

    #[test]
    fn rejects_wrong_typ_header_and_claim() {
        let (key, _dpop, keys, now, mut claims) = fixture();
        claims.typ = "fleet-admin-v1".into();
        let token = key.sign_credential(&claims);
        let err = verify_credential(&token, &expectations(now), &keys).unwrap_err();
        assert_eq!(err.code, "invalid_typ");

        let mut claims2 = claims.clone();
        claims2.typ = CREDENTIAL_TYP.into();
        let header = serde_json::json!({"alg": "ES256", "typ": "JWT", "kid": "issuer-2026"});
        let token = sign_raw_parts(&key, &header, &serde_json::to_value(&claims2).unwrap());
        let err = verify_credential(&token, &expectations(now), &keys).unwrap_err();
        assert_eq!(err.code, "invalid_typ");
    }

    #[test]
    fn rejects_bad_issuer_audience_tenant_scope() {
        let (key, _dpop, keys, now, mut claims) = fixture();
        claims.iss = "https://evil.test".into();
        let err = verify_credential(&key.sign_credential(&claims), &expectations(now), &keys)
            .unwrap_err();
        assert_eq!(err.code, "invalid_issuer");

        let mut claims = fixture().4;
        claims.aud = Aud::One("fleet:agency-2:node-1".into());
        let err = verify_credential(&key.sign_credential(&claims), &expectations(now), &keys)
            .unwrap_err();
        assert_eq!(err.code, "invalid_audience");

        let mut claims = fixture().4;
        claims.agency_id = "agency-2".into();
        let err = verify_credential(&key.sign_credential(&claims), &expectations(now), &keys)
            .unwrap_err();
        assert_eq!(err.code, "cross_tenant");
        assert_eq!(err.status, 403);

        let mut claims = fixture().4;
        claims.node_id = "node-2".into();
        let err = verify_credential(&key.sign_credential(&claims), &expectations(now), &keys)
            .unwrap_err();
        assert_eq!(err.code, "cross_tenant");

        let mut claims = fixture().4;
        claims.scope = "fleet:session".into();
        let err = verify_credential(&key.sign_credential(&claims), &expectations(now), &keys)
            .unwrap_err();
        assert_eq!(err.code, "insufficient_scope");
        assert_eq!(err.status, 403);
    }

    #[test]
    fn enforces_verification_state() {
        let (key, _dpop, keys, now, mut claims) = fixture();
        claims.verification = "PENDING".into();
        let err = verify_credential(&key.sign_credential(&claims), &expectations(now), &keys)
            .unwrap_err();
        assert_eq!(err.code, "not_verified");
        assert_eq!(err.status, 403);
    }

    #[test]
    fn enforces_exp_nbf_iat_with_sixty_second_skew() {
        let (key, _dpop, keys, now, claims) = fixture();
        let token = key.sign_credential(&claims);
        // 60 s after exp is still tolerated, 61 s is expired.
        assert!(verify_credential(&token, &expectations(claims.exp + 60), &keys).is_ok());
        let err = verify_credential(&token, &expectations(claims.exp + 61), &keys).unwrap_err();
        assert_eq!(err.code, "token_expired");

        let mut future = fixture().4;
        future.nbf = Some(now + 61);
        let token = key.sign_credential(&future);
        assert!(verify_credential(&token, &expectations(now), &keys).is_err());
        future.nbf = Some(now + 60);
        let token = key.sign_credential(&future);
        assert!(verify_credential(&token, &expectations(now), &keys).is_ok());

        let mut ahead = fixture().4;
        ahead.iat = now + 61;
        ahead.exp = now + 900;
        let err =
            verify_credential(&key.sign_credential(&ahead), &expectations(now), &keys).unwrap_err();
        assert_eq!(err.code, "invalid_iat");
    }

    #[test]
    fn enforces_cnf_thumbprint_match() {
        let (key, dpop, keys, now, claims) = fixture();
        let token = key.sign_credential(&claims);
        let mut e = expectations(now);
        e.dpop_jkt = Some(dpop.thumbprint());
        assert!(verify_credential(&token, &e, &keys).is_ok());
        e.dpop_jkt = Some("some-other-thumbprint");
        let err = verify_credential(&token, &e, &keys).unwrap_err();
        assert_eq!(err.code, "cnf_mismatch");
    }

    #[test]
    fn kid_resolution_rules() {
        let (key, _dpop, keys, now, claims) = fixture();
        let token = key.sign_credential(&claims);
        let err = verify_credential(
            &token,
            &expectations(now),
            &KeySet::from_jwk_json(&EphemeralP256Key::generate(Some("other")).public_jwks_json())
                .unwrap(),
        )
        .unwrap_err();
        assert_eq!(err.code, "unknown_key");

        // No kid in header: accepted only when exactly one key is configured.
        let header = serde_json::json!({"alg": "ES256", "typ": CREDENTIAL_TYP});
        let token = sign_raw_parts(&key, &header, &serde_json::to_value(&claims).unwrap());
        assert!(verify_credential(&token, &expectations(now), &keys).is_ok());
        let two = KeySet::from_jwk_json(
            &serde_json::json!({"keys": [
                serde_json::from_str::<Value>(&EphemeralP256Key::generate(Some("a")).public_jwks_json()).unwrap()["keys"][0],
                serde_json::from_str::<Value>(&EphemeralP256Key::generate(Some("b")).public_jwks_json()).unwrap()["keys"][0],
            ]})
            .to_string(),
        )
        .unwrap();
        let err = verify_credential(&token, &expectations(now), &two).unwrap_err();
        assert_eq!(err.code, "unknown_key");
    }

    #[test]
    fn rejects_private_and_non_p256_jwks() {
        let key = EphemeralP256Key::generate(Some("k"));
        let mut jwk: Value = serde_json::from_str(&key.public_jwk_json()).unwrap();
        jwk["d"] = serde_json::json!("private-material");
        assert!(KeySet::from_value(&jwk).is_err());

        let bad = serde_json::json!({"kty": "EC", "crv": "P-384", "x": "AA", "y": "AA"});
        assert!(KeySet::from_value(&bad).is_err());
    }

    #[test]
    fn thumbprint_is_rfc7638_canonical() {
        let key = EphemeralP256Key::generate(None);
        let jwk: Value = serde_json::from_str(&key.public_jwk_json()).unwrap();
        let canonical = format!(
            "{{\"crv\":\"P-256\",\"kty\":\"EC\",\"x\":\"{}\",\"y\":\"{}\"}}",
            jwk["x"].as_str().unwrap(),
            jwk["y"].as_str().unwrap()
        );
        assert_eq!(key.thumbprint(), sha256_b64(canonical.as_bytes()));
    }
}
