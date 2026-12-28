//! Length-prefixed packet framing over any `Read`/`Write` pair.

use std::fmt;
use std::io::{self, Read, Write};

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::frame::{FrameHeader, FramePacket, MAX_FRAME_BYTES};
use crate::messages::{RuntimeMessage, ShellMessage};

pub const KIND_JSON: u8 = 1;
pub const KIND_FRAME: u8 = 2;

/// Largest JSON control message accepted. Snapshots travel in JSON as well, so this is generous
/// but bounded; anything larger is a protocol or memory error.
pub const MAX_JSON_BYTES: usize = 2 * 1024 * 1024;

const MAX_HEADER_BYTES: usize = 16 * 1024;

/// Errors produced while reading or writing protocol packets.
#[derive(Debug)]
pub enum WireError {
    Io(io::Error),
    Invalid(String),
    TooLarge {
        kind: &'static str,
        size: usize,
        max: usize,
    },
    UnsupportedKind(u8),
    Closed,
    UnsupportedSnapshotVersion(u32),
}

impl WireError {
    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "I/O error: {error}"),
            Self::Invalid(message) => f.write_str(message),
            Self::TooLarge { kind, size, max } => {
                write!(f, "{kind} packet is {size} bytes, limit is {max}")
            }
            Self::UnsupportedKind(kind) => write!(f, "unknown packet kind {kind}"),
            Self::Closed => f.write_str("peer closed the pipe"),
            Self::UnsupportedSnapshotVersion(version) => {
                write!(f, "unsupported snapshot schema {version}")
            }
        }
    }
}

impl std::error::Error for WireError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for WireError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// One decoded packet from the wire.
#[derive(Clone, Debug, PartialEq)]
pub enum Packet {
    Json(Vec<u8>),
    Frame(FramePacket),
}

impl Packet {
    /// Parses a JSON packet as a concrete message type.
    pub fn json<T: DeserializeOwned>(self) -> Result<T, WireError> {
        match self {
            Self::Json(bytes) => parse_json(&bytes),
            Self::Frame(_) => Err(WireError::invalid("expected a JSON packet, got a frame")),
        }
    }
}

pub(crate) fn parse_json<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, WireError> {
    serde_json::from_slice(bytes)
        .map_err(|error| WireError::invalid(format!("invalid JSON message: {error}")))
}

fn write_packet<W: Write>(writer: &mut W, kind: u8, payload: &[u8]) -> Result<(), WireError> {
    let len = u32::try_from(payload.len())
        .map_err(|_| WireError::invalid("packet exceeds the 4 GiB wire limit"))?;
    writer.write_all(&[kind])?;
    writer.write_all(&len.to_be_bytes())?;
    writer.write_all(payload)?;
    writer.flush()?;
    Ok(())
}

fn read_exact_or_eof<R: Read>(reader: &mut R, buf: &mut [u8]) -> Result<bool, WireError> {
    let mut filled = 0;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) if filled == 0 => return Ok(false),
            Ok(0) => {
                return Err(WireError::invalid(
                    "pipe closed in the middle of a packet header",
                ));
            }
            Ok(n) => filled += n,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(WireError::Io(error)),
        }
    }
    Ok(true)
}

fn read_exact<R: Read>(reader: &mut R, buf: &mut [u8]) -> Result<(), WireError> {
    reader.read_exact(buf).map_err(|error| {
        if error.kind() == io::ErrorKind::UnexpectedEof {
            WireError::invalid("pipe closed in the middle of a packet")
        } else {
            WireError::Io(error)
        }
    })
}

/// Reads the next packet, or `Ok(None)` on a clean EOF at a packet boundary.
pub fn read_packet<R: Read>(reader: &mut R) -> Result<Option<Packet>, WireError> {
    let mut head = [0u8; 5];
    if !read_exact_or_eof(reader, &mut head)? {
        return Ok(None);
    }
    let kind = head[0];
    let len = u32::from_be_bytes([head[1], head[2], head[3], head[4]]) as usize;
    match kind {
        KIND_JSON => {
            if len > MAX_JSON_BYTES {
                return Err(WireError::TooLarge {
                    kind: "JSON",
                    size: len,
                    max: MAX_JSON_BYTES,
                });
            }
            let mut payload = vec![0u8; len];
            read_exact(reader, &mut payload)?;
            Ok(Some(Packet::Json(payload)))
        }
        KIND_FRAME => {
            if len < 4 || len > MAX_FRAME_BYTES + MAX_HEADER_BYTES + 4 {
                return Err(WireError::TooLarge {
                    kind: "frame",
                    size: len,
                    max: MAX_FRAME_BYTES + MAX_HEADER_BYTES + 4,
                });
            }
            let mut payload = vec![0u8; len];
            read_exact(reader, &mut payload)?;
            let header_len =
                u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
            if header_len == 0 || header_len > MAX_HEADER_BYTES || 4 + header_len > payload.len() {
                return Err(WireError::invalid("frame header length is invalid"));
            }
            let header: FrameHeader = serde_json::from_slice(&payload[4..4 + header_len])
                .map_err(|error| WireError::invalid(format!("invalid frame header: {error}")))?;
            let pixels = payload[4 + header_len..].to_vec();
            header.validate_pixels(&pixels)?;
            Ok(Some(Packet::Frame(FramePacket { header, pixels })))
        }
        other => Err(WireError::UnsupportedKind(other)),
    }
}

/// Serializes and writes one JSON message packet.
pub fn write_json<W: Write, T: Serialize>(writer: &mut W, message: &T) -> Result<(), WireError> {
    let bytes = serde_json::to_vec(message)
        .map_err(|error| WireError::invalid(format!("cannot encode message: {error}")))?;
    if bytes.len() > MAX_JSON_BYTES {
        return Err(WireError::TooLarge {
            kind: "JSON",
            size: bytes.len(),
            max: MAX_JSON_BYTES,
        });
    }
    write_packet(writer, KIND_JSON, &bytes)
}

/// Writes one shell→runtime JSON message.
pub fn write_shell_message<W: Write>(
    writer: &mut W,
    message: &ShellMessage,
) -> Result<(), WireError> {
    write_json(writer, message)
}

/// Writes one runtime→shell JSON message.
pub fn write_runtime_message<W: Write>(
    writer: &mut W,
    message: &RuntimeMessage,
) -> Result<(), WireError> {
    write_json(writer, message)
}

/// Writes one binary frame packet: `[header length][header JSON][RGBA8 pixels]`.
pub fn write_frame<W: Write>(
    writer: &mut W,
    header: &FrameHeader,
    pixels: &[u8],
) -> Result<(), WireError> {
    header.validate_pixels(pixels)?;
    let header_bytes = serde_json::to_vec(header)
        .map_err(|error| WireError::invalid(format!("cannot encode frame header: {error}")))?;
    if header_bytes.len() > MAX_HEADER_BYTES {
        return Err(WireError::TooLarge {
            kind: "frame header",
            size: header_bytes.len(),
            max: MAX_HEADER_BYTES,
        });
    }
    let header_len = u32::try_from(header_bytes.len())
        .map_err(|_| WireError::invalid("frame header is too large"))?;
    let payload_len = 4usize
        .checked_add(header_bytes.len())
        .and_then(|sum| sum.checked_add(pixels.len()))
        .ok_or_else(|| WireError::invalid("frame packet size overflow"))?;
    if payload_len > MAX_FRAME_BYTES + MAX_HEADER_BYTES + 4 {
        return Err(WireError::TooLarge {
            kind: "frame",
            size: payload_len,
            max: MAX_FRAME_BYTES + MAX_HEADER_BYTES + 4,
        });
    }
    let payload_len_u32 = u32::try_from(payload_len)
        .map_err(|_| WireError::invalid("frame packet exceeds the wire limit"))?;
    writer.write_all(&[KIND_FRAME])?;
    writer.write_all(&payload_len_u32.to_be_bytes())?;
    writer.write_all(&header_len.to_be_bytes())?;
    writer.write_all(&header_bytes)?;
    writer.write_all(pixels)?;
    writer.flush()?;
    Ok(())
}

/// Reads one runtime→shell packet: JSON control messages and binary frames share one stream.
/// Returns `Ok(None)` on clean EOF.
pub fn read_runtime_packet<R: Read>(reader: &mut R) -> Result<Option<Packet>, WireError> {
    read_packet(reader)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messages::{InputEvent, PointerButton};
    use crate::snapshot::{SnapshotEnvelope, SNAPSHOT_SCHEMA};
    use serde_json::json;
    use std::io::Cursor;

    fn json_text(payload: &[u8]) -> String {
        String::from_utf8(payload.to_vec()).unwrap()
    }

    #[test]
    fn shell_messages_round_trip() {
        let messages = vec![
            ShellMessage::Hello {
                protocol: crate::PROTOCOL_VERSION,
            },
            ShellMessage::Restore {
                snapshot: SnapshotEnvelope::new(&json!({"tab": 2, "query": "pan"})).unwrap(),
            },
            ShellMessage::Start,
            ShellMessage::SnapshotRequest { request_id: 7 },
            ShellMessage::UpdateAvailable {
                available: true,
                version: Some("1.2.3".to_string()),
            },
            ShellMessage::UpdateStatus {
                status: crate::UpdateStatus::Ready {
                    version: "1.2.3".to_string(),
                },
            },
            ShellMessage::OpenUrl {
                url: "pymeshub://auth/google?code=abc".to_string(),
            },
            ShellMessage::Input {
                event: InputEvent::PointerDown {
                    x: 120.5,
                    y: 44.0,
                    button: PointerButton::Primary,
                },
            },
            ShellMessage::Input {
                event: InputEvent::Wheel {
                    x: 10.0,
                    y: 20.0,
                    delta_y: -48.0,
                },
            },
            ShellMessage::Input {
                event: InputEvent::Key {
                    key: crate::KeyValue::Character { value: "k".into() },
                    text: Some("k".into()),
                    mods: crate::KeyModifiers {
                        ctrl: true,
                        ..Default::default()
                    },
                    repeat: false,
                    pressed: true,
                },
            },
            ShellMessage::Input {
                event: InputEvent::Key {
                    key: crate::KeyValue::Named {
                        key: crate::NamedKey::Enter,
                    },
                    text: None,
                    mods: crate::KeyModifiers::default(),
                    repeat: false,
                    pressed: true,
                },
            },
            ShellMessage::Resize {
                width: 1280.0,
                height: 800.0,
                scale: 1.5,
            },
            ShellMessage::Drain { request_id: 9 },
            ShellMessage::Quit,
        ];
        for message in messages {
            let mut wire = Vec::new();
            write_shell_message(&mut wire, &message).unwrap();
            let packet = read_packet(&mut Cursor::new(wire))
                .unwrap()
                .expect("packet");
            let decoded: ShellMessage = packet.json().unwrap();
            assert_eq!(decoded, message);
        }
    }

    #[test]
    fn runtime_messages_round_trip() {
        let snapshot = SnapshotEnvelope::new(&json!({"role": "cliente"})).unwrap();
        let messages = vec![
            RuntimeMessage::Hello {
                protocol: crate::PROTOCOL_VERSION,
                runtime_version: "0.3.0".into(),
                capabilities: vec!["frames.rgba8".into()],
            },
            RuntimeMessage::Snapshot {
                request_id: 4,
                snapshot,
            },
            RuntimeMessage::Drained { request_id: 4 },
            RuntimeMessage::Ready,
            RuntimeMessage::UpdateRequested,
            RuntimeMessage::CheckUpdate,
            RuntimeMessage::WindowAction {
                action: crate::WindowAction::Maximize,
            },
            RuntimeMessage::Error {
                message: "demo".into(),
            },
        ];
        for message in messages {
            let mut wire = Vec::new();
            write_runtime_message(&mut wire, &message).unwrap();
            let packet = read_runtime_packet(&mut Cursor::new(wire))
                .unwrap()
                .expect("packet");
            let decoded: RuntimeMessage = packet.json().unwrap();
            assert_eq!(decoded, message);
        }
    }

    #[test]
    fn frame_packets_round_trip_with_header_and_pixels() {
        let header = FrameHeader {
            seq: 3,
            width: 2,
            height: 1,
            scale: 1.25,
            time_s: 0.5,
        };
        let pixels = vec![1u8, 2, 3, 4, 5, 6, 7, 8];
        let mut wire = Vec::new();
        write_frame(&mut wire, &header, &pixels).unwrap();
        let packet = read_packet(&mut Cursor::new(wire))
            .unwrap()
            .expect("packet");
        assert_eq!(
            packet,
            Packet::Frame(FramePacket {
                header,
                pixels: pixels.clone()
            })
        );
        assert!(matches!(
            Packet::Json(Vec::new()).json::<RuntimeMessage>(),
            Err(WireError::Invalid(_))
        ));
    }

    #[test]
    fn frame_payload_size_is_checked_both_ways() {
        let header = FrameHeader {
            seq: 1,
            width: 2,
            height: 2,
            scale: 1.0,
            time_s: 0.0,
        };
        assert!(matches!(
            write_frame(&mut Vec::new(), &header, &[0u8; 15]),
            Err(WireError::Invalid(_))
        ));
        assert!(header.validate_pixels(&[0u8; 16]).is_ok());

        // Corrupt a valid frame's header so it claims a different size than its pixels.
        let mut wire = Vec::new();
        write_frame(&mut wire, &header, &[0u8; 16]).unwrap();
        let found = wire.windows(8).position(|w| w == b"\"width\":").unwrap();
        let digit = wire[found + 8];
        assert_eq!(digit, b'2');
        wire[found + 8] = b'3';
        assert!(matches!(
            read_packet(&mut Cursor::new(wire)),
            Err(WireError::Invalid(_))
        ));
    }

    #[test]
    fn oversized_and_malformed_packets_are_rejected() {
        let mut oversize_json = vec![KIND_JSON];
        oversize_json.extend_from_slice(&((MAX_JSON_BYTES as u32) + 1).to_be_bytes());
        assert!(matches!(
            read_packet(&mut Cursor::new(oversize_json)),
            Err(WireError::TooLarge { kind: "JSON", .. })
        ));

        assert!(matches!(
            read_packet(&mut Cursor::new(vec![9u8, 0, 0, 0, 1, 0])),
            Err(WireError::UnsupportedKind(9))
        ));

        // Truncated packet body.
        let mut truncated = vec![KIND_JSON];
        truncated.extend_from_slice(&8u32.to_be_bytes());
        truncated.extend_from_slice(b"{}\"");
        assert!(matches!(
            read_packet(&mut Cursor::new(truncated)),
            Err(WireError::Invalid(_))
        ));

        // Clean EOF at a packet boundary is not an error.
        assert_eq!(
            read_packet(&mut Cursor::new(Vec::<u8>::new())).unwrap(),
            None
        );
    }

    #[test]
    fn frame_header_rejects_zero_or_huge_dimensions_and_bad_scale() {
        for header in [
            FrameHeader {
                seq: 0,
                width: 0,
                height: 10,
                scale: 1.0,
                time_s: 0.0,
            },
            FrameHeader {
                seq: 0,
                width: 10,
                height: crate::MAX_FRAME_DIMENSION + 1,
                scale: 1.0,
                time_s: 0.0,
            },
            FrameHeader {
                seq: 0,
                width: 2,
                height: 2,
                scale: f32::NAN,
                time_s: 0.0,
            },
        ] {
            assert!(header.validate().is_err(), "{header:?} must be rejected");
        }
    }

    #[test]
    fn snapshot_envelope_rejects_future_schema() {
        let snapshot = SnapshotEnvelope {
            version: SNAPSHOT_SCHEMA + 1,
            payload: json!({"anything": true}),
        };
        assert!(matches!(
            snapshot.decode::<serde_json::Value>(),
            Err(WireError::UnsupportedSnapshotVersion(_))
        ));
    }

    #[test]
    fn json_messages_stay_bounded() {
        let mut wire = Vec::new();
        write_json(&mut wire, &json!({"ok": true})).unwrap();
        assert!(json_text(
            match &read_packet(&mut Cursor::new(wire)).unwrap().unwrap() {
                Packet::Json(bytes) => bytes,
                _ => panic!("json packet"),
            }
        )
        .contains("ok"));
    }
}
