//! RFC 9457 problem details shared by every Fleet Node error response.
//!
//! The HTTP crate maps this structure to `application/problem+json`. Stack
//! traces, tokens, credentials and GPS payloads never appear in `detail`.

use serde::{Deserialize, Serialize};

/// RFC 9457 problem document with Fleet extension members.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    /// URI identifying the problem type.
    #[serde(rename = "type")]
    pub problem_type: String,
    /// Short human-readable summary.
    pub title: String,
    /// HTTP status code.
    pub status: u16,
    /// Safe human-readable explanation; never contains secrets.
    pub detail: String,
    /// Request URI, when supplied by the caller.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    /// Stable machine-readable Fleet error code.
    pub code: String,
    /// Correlation id, also returned in the `x-request-id` header.
    pub request_id: String,
    /// Whether retrying the same operation later may succeed.
    pub retryable: bool,
}

impl Problem {
    /// Build a problem document. `detail` must already be redacted by callers.
    pub fn new(
        status: u16,
        code: &str,
        title: &str,
        detail: impl Into<String>,
        request_id: impl Into<String>,
        retryable: bool,
    ) -> Self {
        Self {
            problem_type: format!("urn:lumon:fleet:problem:{code}"),
            title: title.to_string(),
            status,
            detail: detail.into(),
            instance: None,
            code: code.to_string(),
            request_id: request_id.into(),
            retryable,
        }
    }

    /// Attach the request URI.
    pub fn with_instance(mut self, instance: impl Into<String>) -> Self {
        self.instance = Some(instance.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problem_uses_rfc9457_names_and_extension_members() {
        let p = Problem::new(
            409,
            "idempotency_conflict",
            "Conflict",
            "same key with different payload",
            "req-1",
            false,
        );
        let v = serde_json::to_value(&p).unwrap();
        assert_eq!(v["type"], "urn:lumon:fleet:problem:idempotency_conflict");
        assert_eq!(v["status"], 409);
        assert_eq!(v["code"], "idempotency_conflict");
        assert_eq!(v["requestId"], "req-1");
        assert_eq!(v["retryable"], false);
        assert_eq!(v["detail"], "same key with different payload");
    }
}
