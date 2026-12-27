//! Typed shell/runtime messages.

use serde::{Deserialize, Serialize};

use crate::snapshot::SnapshotEnvelope;

/// Bumped whenever a wire message changes shape or meaning. Both sides exchange it in
/// [`ShellMessage::Hello`] / [`RuntimeMessage::Hello`] before any other message is trusted.
pub const PROTOCOL_VERSION: u32 = 1;

/// Pointer button reported by the shell. The runtime maps these to Rune's pointer APIs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PointerButton {
    Primary,
    Secondary,
    Middle,
}

/// Normalized input forwarded from the shell's window loop to the runtime UI.
///
/// Coordinates are logical window points (physical pixels divided by the display scale), matching
/// the units Rune's runtime expects from `pointer_move`, `pointer_down`, `pointer_up` and `wheel`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum InputEvent {
    PointerMove {
        x: f32,
        y: f32,
    },
    PointerDown {
        x: f32,
        y: f32,
        button: PointerButton,
    },
    PointerUp {
        x: f32,
        y: f32,
        button: PointerButton,
    },
    Wheel {
        x: f32,
        y: f32,
        delta_y: f32,
    },
    CursorLeft,
    Focus {
        focused: bool,
    },
}

/// Messages sent by the shell to the active runtime.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ShellMessage {
    /// First message after spawn. The runtime must answer with [`RuntimeMessage::Hello`].
    Hello { protocol: u32 },
    /// Replaces the runtime UI state with a snapshot taken from the previous generation.
    Restore { snapshot: SnapshotEnvelope },
    /// Starts emitting frames. Sent once after `Resize` (fresh runtime) or after `Restore`
    /// (replacement runtime), so the shell never accepts a frame from stale pre-restore state.
    Start,
    /// Ask for a snapshot of the current UI state, answered with
    /// [`RuntimeMessage::Snapshot`] carrying the same `request_id`.
    SnapshotRequest { request_id: u64 },
    /// Forwarded user input. The runtime drives its own Rune pointer/keyboard state from it.
    Input { event: InputEvent },
    /// New logical viewport size and display scale.
    Resize { width: f32, height: f32, scale: f32 },
    /// Stop accepting new work and flush pending state; answered with
    /// [`RuntimeMessage::Drained`] carrying the same `request_id`.
    Drain { request_id: u64 },
    /// Graceful process exit after the swap committed.
    Quit,
}

/// Messages sent by a runtime process to the shell.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum RuntimeMessage {
    /// Handshake answer to [`ShellMessage::Hello`].
    Hello {
        protocol: u32,
        runtime_version: String,
        capabilities: Vec<String>,
    },
    /// Snapshot answer to [`ShellMessage::SnapshotRequest`].
    Snapshot {
        request_id: u64,
        snapshot: SnapshotEnvelope,
    },
    /// Drain answer to [`ShellMessage::Drain`].
    Drained { request_id: u64 },
    /// The user accepted an available update in the runtime UI. The shell decides when to stage
    /// the next generation and start the lens.
    UpdateRequested,
    /// A non-fatal problem that should be visible in diagnostics.
    Error { message: String },
}
