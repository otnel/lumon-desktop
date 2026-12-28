//! Versioned IPC contract between the persistent LUMON shell and a versioned runtime process.
//!
//! The shell owns the top-level window, the update lens and the session. Each runtime generation
//! is a separate `lumon-runtime` process connected through inherited stdin/stdout pipes, so no
//! other local process can connect. Messages are length-prefixed packets:
//!
//! ```text
//! [kind: u8][length: u32 big-endian][payload: length bytes]
//! ```
//!
//! - kind `1`: UTF-8 JSON message ([`ShellMessage`] toward the runtime, [`RuntimeMessage`] back).
//! - kind `2`: binary frame: `[header length: u32 BE][header JSON][width * height * 4 RGBA8]`.
//!
//! The protocol crate has no OS, GPU or Rune dependency so it can be unit-tested everywhere and
//! reused by both binaries. Compatibility rules:
//! - [`PROTOCOL_VERSION`] is checked in the hello handshake.
//! - snapshots are wrapped in [`SnapshotEnvelope`] with their own schema version so a newer
//!   runtime can migrate or refuse old state without breaking the transport.
//! - every size is bounded and every public reader rejects trailing or truncated input.

mod frame;
mod messages;
mod snapshot;
mod wire;

pub use frame::{FrameHeader, FramePacket, MAX_FRAME_BYTES, MAX_FRAME_DIMENSION};
pub use messages::{
    InputEvent, KeyModifiers, KeyValue, NamedKey, PointerButton, RuntimeMessage, ShellMessage,
    UpdateStatus, WindowAction, PROTOCOL_VERSION,
};
pub use snapshot::{SnapshotEnvelope, SNAPSHOT_SCHEMA};
pub use wire::{
    read_packet, read_runtime_packet, write_frame, write_json, write_runtime_message,
    write_shell_message, Packet, WireError, KIND_FRAME, KIND_JSON, MAX_JSON_BYTES,
};
