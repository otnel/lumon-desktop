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

/// Modifier keys held when a key event was produced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyModifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub logo: bool,
}

/// Hardware-independent named keys forwarded from the shell window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NamedKey {
    Enter,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Escape,
    Tab,
    Space,
    ContextMenu,
    PrintScreen,
    CapsLock,
    NumLock,
    ScrollLock,
    Pause,
    /// Function key F1..=F24.
    Function(u8),
}

/// Logical key identity. Character carries the layout-resolved text; named keys are standardized.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum KeyValue {
    Character { value: String },
    Named { key: NamedKey },
    Unknown,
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
    /// Key press or release. `text` is the OS layout-resolved text produced by the press (if any).
    Key {
        key: KeyValue,
        text: Option<String>,
        mods: KeyModifiers,
        repeat: bool,
        pressed: bool,
    },
    CursorLeft,
    Focus {
        focused: bool,
    },
}

/// Window chrome actions requested by UI controls drawn inside the runtime
/// while it is hosted by `lumon-shell` (the shell owns the native window).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowAction {
    Minimize,
    Maximize,
    Close,
}

/// Updater lifecycle reported by the persistent shell to the hosted runtime so
/// the Ajustes card can show honest status.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum UpdateStatus {
    Checking,
    UpToDate,
    Ready { version: String },
    Error { message: String },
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
    /// The shell's updater found (or dismissed) a newer runtime. The runtime
    /// shows or hides its update prompt; accepting it answers `UpdateRequested`.
    UpdateAvailable { available: bool, version: Option<String> },
    /// The shell's updater status changed (checking, up to date, ready, error).
    UpdateStatus { status: UpdateStatus },
    /// A link opened with the app (for example a `pymeshub://` auth return).
    OpenUrl { url: String },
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
    /// Sent once after `start` when the runtime is ready to be revealed by the shell
    /// (initial content loaded and first post-restore frame emitted).
    Ready,
    /// The user accepted an available update in the runtime UI. The shell decides when to stage
    /// the next generation and start the lens.
    UpdateRequested,
    /// The user pressed "Buscar" in Ajustes; the shell owns the update check.
    CheckUpdate,
    /// The runtime UI requested a window chrome action from the shell.
    WindowAction { action: WindowAction },
    /// A non-fatal problem that should be visible in diagnostics.
    Error { message: String },
}
