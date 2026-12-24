//! HTTP handlers and shared request parsing helpers.

pub mod admin;
pub mod courier;
pub mod public;

use axum::body::Bytes;
use fleet_protocol::tokens::{unix_millis, unix_secs};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::collections::HashMap;

use crate::error::ApiError;
use crate::store::MAX_NOTE_LEN;

/// Current time as `(unix_seconds, unix_millis)`.
pub fn now_pair() -> (i64, i64) {
    (unix_secs(), unix_millis())
}

/// Parse a JSON body with a hard byte cap. Empty bodies are rejected for
/// required bodies.
pub fn parse_json<T: DeserializeOwned>(
    body: &Bytes,
    max_bytes: usize,
    what: &str,
) -> Result<T, ApiError> {
    if body.len() > max_bytes {
        return Err(ApiError::payload_too_large(
            "payload_too_large",
            format!("{what} exceeds the {} byte limit", max_bytes),
        ));
    }
    if body.iter().all(u8::is_ascii_whitespace) {
        return Err(ApiError::bad_request(
            "empty_body",
            format!("{what} is required"),
        ));
    }
    serde_json::from_slice(body).map_err(|_| {
        ApiError::bad_request(
            "invalid_json",
            format!("{what} is not valid JSON or has the wrong shape"),
        )
    })
}

/// Parse a JSON body where an empty body means the default value.
pub fn parse_optional_json<T: DeserializeOwned + Default>(
    body: &Bytes,
    max_bytes: usize,
    what: &str,
) -> Result<T, ApiError> {
    if body.len() > max_bytes {
        return Err(ApiError::payload_too_large(
            "payload_too_large",
            format!("{what} exceeds the {} byte limit", max_bytes),
        ));
    }
    if body.iter().all(u8::is_ascii_whitespace) {
        return Ok(T::default());
    }
    serde_json::from_slice(body).map_err(|_| {
        ApiError::bad_request(
            "invalid_json",
            format!("{what} is not valid JSON or has the wrong shape"),
        )
    })
}

/// Validate a client supplied id (empty/oversized ids are rejected; server
/// generated ids are UUID v4).
pub fn validate_id(value: &str, field: &str) -> Result<(), ApiError> {
    if value.trim().is_empty() || value.len() > 128 || value.chars().any(|c| c.is_control()) {
        return Err(ApiError::bad_request(
            "invalid_id",
            format!("{field} must be 1..=128 printable characters"),
        ));
    }
    Ok(())
}

/// Optional admin reason/note body shared by revoke endpoints.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReasonBody {
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

impl ReasonBody {
    pub fn text(&self) -> Result<Option<&str>, ApiError> {
        let chosen = self.reason.as_deref().or(self.note.as_deref());
        if let Some(text) = chosen {
            if text.len() > MAX_NOTE_LEN {
                return Err(ApiError::bad_request(
                    "invalid_reason",
                    format!("reason must be at most {MAX_NOTE_LEN} characters"),
                ));
            }
        }
        Ok(chosen)
    }
}

/// Parse an integer query parameter from the raw query map with a default.
pub fn query_i64(
    query: &HashMap<String, String>,
    name: &str,
    default: i64,
) -> Result<i64, ApiError> {
    match query.get(name) {
        None => Ok(default),
        Some(raw) if raw.trim().is_empty() => Ok(default),
        Some(raw) => raw.trim().parse::<i64>().map_err(|_| {
            ApiError::bad_request("invalid_query", format!("{name} must be an integer"))
        }),
    }
}

/// Parse a bounded page size from the query map.
pub fn query_limit(
    query: &HashMap<String, String>,
    default: usize,
    max: usize,
) -> Result<usize, ApiError> {
    let raw = query.get("limit");
    match raw {
        None => Ok(default),
        Some(text) => {
            let value = text.trim().parse::<usize>().map_err(|_| {
                ApiError::bad_request("invalid_query", "limit must be a positive integer")
            })?;
            if value == 0 || value > max {
                return Err(ApiError::bad_request(
                    "invalid_query",
                    format!("limit must be in 1..={max}"),
                ));
            }
            Ok(value)
        }
    }
}

/// `GET /healthz`: minimal public liveness response with no sensitive data.
pub async fn health() -> axum::Json<fleet_protocol::types::HealthResponse> {
    axum::Json(fleet_protocol::types::HealthResponse {
        status: "ok".into(),
        service: fleet_protocol::SERVICE_NAME.into(),
        server_time: unix_millis(),
    })
}

/// Router fallback for unknown routes: RFC 9457 problem instead of plain text.
pub async fn not_found(
    req_id: crate::error::RequestId,
    uri: axum::http::Uri,
) -> axum::response::Response {
    let path = uri.path().to_string();
    crate::error::with_request_id(
        ApiError::not_found("not_found", "no such Fleet v1 endpoint")
            .into_problem_response(&req_id.0, Some(&path)),
        &req_id,
    )
}

/// Method-not-allowed fallback so 405s are also RFC 9457 problems.
pub async fn method_not_allowed(
    req_id: crate::error::RequestId,
    uri: axum::http::Uri,
) -> axum::response::Response {
    let path = uri.path().to_string();
    crate::error::with_request_id(
        ApiError::new(
            axum::http::StatusCode::METHOD_NOT_ALLOWED,
            "method_not_allowed",
            "HTTP method is not allowed for this endpoint",
        )
        .into_problem_response(&req_id.0, Some(&path)),
        &req_id,
    )
}
