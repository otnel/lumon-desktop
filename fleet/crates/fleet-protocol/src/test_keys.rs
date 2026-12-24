//! Ephemeral P-256 key generation and JWS/DPoP signing helpers.
//!
//! Compiled only for unit tests or when the `test-util` feature is enabled.
//! Production nodes never generate issuer keys; they only verify with public
//! JWKs. Tests use these helpers with fresh in-memory keys and never commit
//! key material.

use crate::dpop::VerifiedDpop;
use crate::jws::{CourierClaims, PublicKey};
use crate::tokens::{sha256_b64, unix_secs};
use crate::{CREDENTIAL_TYP, DPOP_TYP};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
use serde::Serialize;
use serde_json::{json, Value};

/// Ephemeral P-256 signing key for tests and local tooling.
pub struct EphemeralP256Key {
    key_pair: EcdsaKeyPair,
    public: PublicKey,
    rng: SystemRandom,
}

impl EphemeralP256Key {
    /// Generate a fresh P-256 key pair. `kid` is included in emitted JWKs.
    pub fn generate(kid: Option<&str>) -> Self {
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng)
            .expect("P-256 key generation must succeed");
        let key_pair =
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng)
                .expect("generated PKCS#8 key must parse");
        let point = key_pair.public_key().as_ref();
        assert_eq!(point.len(), 65);
        assert_eq!(point[0], 0x04);
        let x = URL_SAFE_NO_PAD.encode(&point[1..33]);
        let y = URL_SAFE_NO_PAD.encode(&point[33..65]);
        let mut jwk = json!({
            "kty": "EC",
            "crv": "P-256",
            "x": x,
            "y": y,
            "alg": "ES256",
            "use": "sig",
        });
        if let Some(kid) = kid {
            jwk["kid"] = json!(kid);
        }
        let public = PublicKey::from_jwk(&jwk).expect("generated JWK must be valid");
        Self {
            key_pair,
            public,
            rng,
        }
    }

    /// Parsed public key.
    pub fn public_key(&self) -> &PublicKey {
        &self.public
    }

    /// RFC 7638 thumbprint.
    pub fn thumbprint(&self) -> &str {
        self.public.thumbprint()
    }

    /// Public JWK as JSON. `include_kid` controls whether `kid` is present.
    pub fn public_jwk_value(&self, include_kid: bool) -> Value {
        let jwk = json!({
            "kty": "EC",
            "crv": "P-256",
            "x": URL_SAFE_NO_PAD.encode(self.public.x),
            "y": URL_SAFE_NO_PAD.encode(self.public.y),
            "alg": "ES256",
            "use": "sig",
        });
        if include_kid {
            if let Some(kid) = &self.public.kid {
                let mut with_kid = jwk;
                with_kid["kid"] = json!(kid);
                return with_kid;
            }
        }
        jwk
    }

    /// Public JWK JSON; includes `kid` when the key was generated with one.
    pub fn public_jwk_json(&self) -> String {
        serde_json::to_string(&self.public_jwk_value(true)).expect("JWK serializes")
    }

    /// Single-key JWKS document JSON.
    pub fn public_jwks_json(&self) -> String {
        serde_json::to_string(&json!({ "keys": [self.public_jwk_value(true)] }))
            .expect("JWKS serializes")
    }

    /// Sign arbitrary header and payload JSON values as compact ES256 JWS.
    pub fn sign_raw_parts(&self, header: &Value, payload: &Value) -> String {
        let header_b64 = URL_SAFE_NO_PAD.encode(serde_json::to_vec(header).expect("header JSON"));
        let payload_b64 =
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(payload).expect("payload JSON"));
        let signing_input = format!("{header_b64}.{payload_b64}");
        let sig = self
            .key_pair
            .sign(&self.rng, signing_input.as_bytes())
            .expect("ES256 signing must succeed");
        format!("{signing_input}.{}", URL_SAFE_NO_PAD.encode(sig.as_ref()))
    }

    /// Sign typed claims with the supplied JOSE header.
    pub fn sign_claims<T: Serialize>(&self, header: &Value, claims: &T) -> String {
        let payload = serde_json::to_value(claims).expect("claims serialize");
        self.sign_raw_parts(header, &payload)
    }

    /// Emit a Fleet courier credential with standard header fields.
    pub fn sign_credential(&self, claims: &CourierClaims) -> String {
        let mut header = json!({
            "alg": "ES256",
            "typ": CREDENTIAL_TYP,
        });
        if let Some(kid) = &self.public.kid {
            header["kid"] = json!(kid);
        }
        self.sign_claims(&header, claims)
    }

    /// Emit an RFC 9449 DPoP proof using the given request binding.
    pub fn sign_dpop(
        &self,
        htm: &str,
        htu: &str,
        iat: i64,
        jti: &str,
        ath: Option<&str>,
    ) -> String {
        let header = json!({
            "typ": DPOP_TYP,
            "alg": "ES256",
            "jwk": self.public_jwk_value(false),
        });
        let mut payload = json!({
            "jti": jti,
            "htm": htm,
            "htu": htu,
            "iat": iat,
        });
        if let Some(ath) = ath {
            payload["ath"] = json!(ath);
        }
        self.sign_raw_parts(&header, &payload)
    }

    /// Emit a DPoP proof bound to an access token via `ath`.
    pub fn sign_dpop_for_token(
        &self,
        htm: &str,
        htu: &str,
        iat: i64,
        jti: &str,
        access_token: &str,
    ) -> String {
        let ath = sha256_b64(access_token.as_bytes());
        self.sign_dpop(htm, htu, iat, jti, Some(&ath))
    }
}

/// Sign arbitrary JOSE header/payload values with `key`.
pub fn sign_raw_parts(key: &EphemeralP256Key, header: &Value, payload: &Value) -> String {
    key.sign_raw_parts(header, payload)
}

/// Convenience for protocol tests: produce a fresh DPoP proof now.
pub fn fresh_dpop(key: &EphemeralP256Key, htm: &str, htu: &str, jti: &str) -> String {
    key.sign_dpop(htm, htu, unix_secs(), jti, None)
}

/// Convenience for protocol tests: assert a proof verifies and return it.
pub fn verify_fresh(
    key: &EphemeralP256Key,
    proof: &str,
    htm: &str,
    htu: &str,
    access_token: Option<&str>,
    now: i64,
) -> Result<VerifiedDpop, crate::dpop::DpopError> {
    crate::dpop::verify_dpop(proof, htm, htu, access_token, now, 60).inspect(|v| {
        assert_eq!(v.jkt, key.thumbprint());
    })
}
