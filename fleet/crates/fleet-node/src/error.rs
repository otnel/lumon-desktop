//! HTTP error mapping and request correlation ids.
//!
//! Every error response is an RFC 9457 `application/problem+json` document
//! with a stable `code`, `requestId` and `retryable` flag. Details are written
//! by the node; upstream parser errors, SQL text, tokens and GPS are never
//! echoed.

use axum::extract::FromRequestParts;
use axum::http::header::{HeaderValue, CONTENT_TYPE};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use fleet_protocol::tokens::generate_uuid_v4;
use fleet_protocol::{DpopError, JwsError, Problem};
use serde::Serialize;
use std::convert::Infallible;

use crate::store::StoreError;

/// Server-generated request id, inserted by middleware and returned in the
/// `x-request-id` header and in problem bodies.
#[derive(Debug, Clone)]
pub struct RequestId(pub String);

impl<S> FromRequestParts<S> for RequestId
where
    S: Send + Sync,
{
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Ok(parts
            .extensions
            .get::<RequestId>()
            .cloned()
            .unwrap_or_else(|| RequestId(generate_uuid_v4())))
    }
}

/// Middleware: always generate a fresh request id (never trust a client
/// supplied value) and attach it to the response.
pub async fn request_id_middleware(
    mut request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let id = generate_uuid_v4();
    request.extensions_mut().insert(RequestId(id.clone()));
    let mut response = next.run(request).await;
    if let Ok(value) = HeaderValue::from_str(&id) {
        response.headers_mut().insert("x-request-id", value);
    }
    response
}

/// Safe API error used by handlers and extractors.
#[derive(Debug, Clone)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: &'static str,
    pub detail: String,
    pub retryable: bool,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.detail, self.code)
    }
}

impl std::error::Error for ApiError {}

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            status,
            code,
            detail: detail.into(),
            retryable: false,
        }
    }

    pub fn retryable(mut self) -> Self {
        self.retryable = true;
        self
    }

    pub fn bad_request(code: &'static str, detail: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, code, detail)
    }

    pub fn unauthorized(code: &'static str, detail: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, code, detail)
    }

    pub fn forbidden(code: &'static str, detail: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, code, detail)
    }

    pub fn not_found(code: &'static str, detail: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, code, detail)
    }

    pub fn conflict(code: &'static str, detail: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, code, detail)
    }

    pub fn payload_too_large(code: &'static str, detail: impl Into<String>) -> Self {
        Self::new(StatusCode::PAYLOAD_TOO_LARGE, code, detail)
    }

    pub fn internal(code: &'static str, detail: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, code, detail)
    }

    /// Render as `application/problem+json` with correlation and RFC 9457
    /// extension members.
    pub fn into_problem_response(self, request_id: &str, instance: Option<&str>) -> Response {
        let problem = Problem::new(
            self.status.as_u16(),
            self.code,
            self.status.canonical_reason().unwrap_or("Error"),
            self.detail,
            request_id,
            self.retryable,
        );
        let problem = match instance {
            Some(i) => problem.with_instance(i),
            None => problem,
        };
        let mut response = (
            self.status,
            [(
                CONTENT_TYPE,
                HeaderValue::from_static("application/problem+json"),
            )],
            Json(problem),
        )
            .into_response();
        if let Ok(value) = HeaderValue::from_str(request_id) {
            response.headers_mut().insert("x-request-id", value);
        }
        response
    }
}

impl From<JwsError> for ApiError {
    fn from(value: JwsError) -> Self {
        Self {
            status: StatusCode::from_u16(value.status).unwrap_or(StatusCode::UNAUTHORIZED),
            code: value.code,
            detail: value.detail,
            retryable: false,
        }
    }
}

impl From<DpopError> for ApiError {
    fn from(value: DpopError) -> Self {
        Self {
            status: StatusCode::from_u16(value.status).unwrap_or(StatusCode::UNAUTHORIZED),
            code: value.code,
            detail: value.detail,
            retryable: false,
        }
    }
}

impl From<StoreError> for ApiError {
    fn from(value: StoreError) -> Self {
        use StoreError::*;
        match value {
            InviteNotFound => ApiError::not_found("invite_not_found", "invite token is not valid"),
            InviteExpired => ApiError::new(
                StatusCode::GONE,
                "invite_expired",
                "invite has expired; request a new QR invitation",
            ),
            InviteRevoked => ApiError::forbidden("invite_revoked", "invite has been revoked"),
            InviteConsumed => ApiError::conflict(
                "invite_consumed",
                "invite has already been redeemed by another courier",
            ),
            InviteAlreadyConsumed => {
                ApiError::conflict("invite_consumed", "consumed invites cannot be revoked")
            }
            MemberNotFound => ApiError::not_found("member_not_found", "courier not found"),
            MemberActive => ApiError::conflict(
                "member_active",
                "revoke the courier before deleting the member record",
            ),
            MembershipRequired => ApiError::forbidden(
                "membership_required",
                "no active agency membership exists for this credential",
            ),
            MemberRevoked => ApiError::forbidden(
                "member_revoked",
                "courier membership has been revoked by this agency",
            ),
            DeviceNotLinked => ApiError::forbidden(
                "device_not_linked",
                "no active device binding matches the DPoP key",
            ),
            VerificationStale => ApiError::forbidden(
                "verification_stale",
                "credential verification epoch is older than the membership",
            ),
            SessionInvalid => ApiError::unauthorized(
                "session_invalid",
                "courier session is missing, revoked or malformed",
            ),
            SessionExpired => ApiError::unauthorized(
                "session_expired",
                "courier session has expired; open a new session",
            ),
            DpopBindingMismatch => ApiError::unauthorized(
                "dpop_binding_mismatch",
                "DPoP key does not match the session device binding",
            ),
            CredentialExpired => ApiError::unauthorized(
                "token_expired",
                "credential expires too soon to open a session",
            ),
            DpopReplay => {
                ApiError::unauthorized("dpop_replay", "DPoP proof jti has already been used")
            }
            IdempotencyConflict => ApiError::conflict(
                "idempotency_conflict",
                "the same idempotency key was reused with a different payload",
            ),
            ShiftNotFound => ApiError::not_found("shift_not_found", "shift not found"),
            ShiftNotActive => ApiError::conflict(
                "shift_not_active",
                "an active shift owned by this courier is required",
            ),
            ShiftDeviceMismatch => ApiError::conflict(
                "shift_device_mismatch",
                "location batch device does not match the shift device epoch",
            ),
            IncidentNotFound => ApiError::not_found("incident_not_found", "incident not found"),
            InvalidTransition(detail) => ApiError::conflict("invalid_transition", detail),
            Conflict(detail) => ApiError::conflict("conflict", detail),
            InvalidInput(detail) => ApiError::bad_request("invalid_input", detail),
            TenantMismatch(_) => ApiError::internal(
                "tenant_mismatch",
                "database tenant does not match this node configuration",
            ),
            Storage(_) | Sql(_) | Io(_) => ApiError::internal(
                "storage_error",
                "the fleet node could not complete a storage operation",
            )
            .retryable(),
        }
    }
}

/// Build a successful JSON response with a request id and content type.
pub fn json_response<T: Serialize>(
    status: StatusCode,
    request_id: &RequestId,
    instance: &str,
    result: Result<T, ApiError>,
) -> Response {
    match result {
        Ok(value) => {
            let mut response = (status, Json(value)).into_response();
            if let Ok(value) = HeaderValue::from_str(&request_id.0) {
                response.headers_mut().insert("x-request-id", value);
            }
            response
        }
        Err(err) => err.into_problem_response(&request_id.0, Some(instance)),
    }
}

/// Shorthand for JSON success.
pub fn ok_json<T: Serialize>(request_id: &RequestId, result: Result<T, ApiError>) -> Response {
    json_response(StatusCode::OK, request_id, "", result)
}

/// Attach request id header to an already-built response.
pub fn with_request_id(mut response: Response, request_id: &RequestId) -> Response {
    if let Ok(value) = HeaderValue::from_str(&request_id.0) {
        response.headers_mut().insert("x-request-id", value);
    }
    response
}

/// Safe `Option` helper for authorization header extraction.
pub fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
}
