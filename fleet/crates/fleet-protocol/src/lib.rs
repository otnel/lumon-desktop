#![forbid(unsafe_code)]
//! LUMON Fleet v1 wire protocol.
//!
//! This crate is deliberately free of transport and storage dependencies. It
//! owns the JSON contract (`fleet/v1`), strict ES256 JWS credential
//! verification, RFC 9449 DPoP proof verification, token helpers and QR
//! generation. The node crate persists DPoP `jti` values and everything else.

pub mod dpop;
pub mod error;
pub mod jws;
pub mod qr;
pub mod tokens;
pub mod types;

#[cfg(any(test, feature = "test-util"))]
pub mod test_keys;

pub use dpop::{verify_dpop, DpopError, VerifiedDpop};
pub use error::Problem;
pub use jws::{
    verify_credential, Aud, Confirmation, CourierClaims, CredentialExpectations, JwsError, KeySet,
    PublicKey, VerifiedCredential,
};
pub use qr::{generate_qr, join_url, join_url_with_origin, QrPayload};
pub use tokens::{
    constant_time_eq, generate_invite_token, generate_session_token, generate_uuid_v4, hash_token,
    random_bytes, sha256, sha256_b64, sha256_hex, unix_millis, unix_secs,
};

/// JOSE `typ` header and `typ` claim required for courier credentials.
pub const CREDENTIAL_TYP: &str = "fleet-courier-v1";
/// JOSE `typ` header required for DPoP proofs (RFC 9449).
pub const DPOP_TYP: &str = "dpop+jwt";
/// Clock tolerance applied to `exp`, `nbf`, `iat` and DPoP `iat`.
pub const CLOCK_SKEW_SECS: i64 = 60;
/// Maximum number of location samples in one batch.
pub const MAX_LOCATION_BATCH_EVENTS: usize = 20;
/// Maximum raw JSON size for a location batch, in bytes.
pub const MAX_LOCATION_BATCH_BYTES: usize = 32 * 1024;
/// Default one-time invite lifetime: 10 minutes.
pub const INVITE_TTL_SECS: i64 = 600;
/// Local courier session lifetime ceiling: 5 minutes.
pub const SESSION_TTL_SECS: i64 = 300;
/// Maximum accepted GPS accuracy for live tracking, in metres.
pub const MAX_ACCURACY_METERS: f64 = 200.0;
/// A sensor observation may not be more than 60 seconds in the future.
pub const MAX_OBSERVED_FUTURE_MS: i64 = 60_000;
/// A sensor observation older than this is not accepted as live telemetry.
/// Matches the node's ten-minute rolling trail window so a delayed upload or
/// replay cannot resurrect a position the node would not show anyway.
pub const MAX_OBSERVED_AGE_MS: i64 = 10 * 60 * 1000;
/// A DPoP proof `jti` is retained long enough to cover its validity window.
pub const DPOP_REPLAY_TTL_SECS: i64 = 600;
/// Service identifier returned in capabilities and health.
pub const SERVICE_NAME: &str = "lumon-fleet-node";
/// Protocol version string.
pub const PROTOCOL_VERSION: &str = "fleet/v1";
/// Required OAuth-style scope for redeeming an invite.
pub const SCOPE_JOIN: &str = "fleet:join";
/// Required OAuth-style scope for opening a courier session.
pub const SCOPE_SESSION: &str = "fleet:session";
