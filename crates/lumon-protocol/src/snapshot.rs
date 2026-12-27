//! Versioned UI state handoff between runtime generations.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::wire::WireError;

/// Schema version of the snapshot envelope itself. Payload schemas are owned by the app and
/// versioned independently inside `payload`.
pub const SNAPSHOT_SCHEMA: u32 = 1;

/// Self-describing state snapshot. Secrets, credentials and access tokens must never be placed in
/// a snapshot: the shell session vault injects them into the new runtime separately.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotEnvelope {
    pub version: u32,
    pub payload: Value,
}

impl SnapshotEnvelope {
    /// Wraps any serializable payload in the current envelope version.
    pub fn new<T: Serialize>(payload: &T) -> Result<Self, WireError> {
        let payload = serde_json::to_value(payload).map_err(|error| {
            WireError::invalid(format!("snapshot payload is not serializable: {error}"))
        })?;
        Ok(Self {
            version: SNAPSHOT_SCHEMA,
            payload,
        })
    }

    /// Parses the payload after checking the envelope version. A newer schema is refused instead
    /// of being guessed at; callers can fall back to persisted preferences.
    pub fn decode<T: DeserializeOwned>(&self) -> Result<T, WireError> {
        if self.version != SNAPSHOT_SCHEMA {
            return Err(WireError::UnsupportedSnapshotVersion(self.version));
        }
        serde_json::from_value(self.payload.clone())
            .map_err(|error| WireError::invalid(format!("invalid snapshot payload: {error}")))
    }
}
