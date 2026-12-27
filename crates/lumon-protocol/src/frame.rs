//! Raw RGBA frame transport header.

use serde::{Deserialize, Serialize};

use crate::wire::WireError;

/// Largest accepted logical/physical frame edge. Prevents absurd allocations from a corrupt or
/// hostile header before any pixel buffer is allocated.
pub const MAX_FRAME_DIMENSION: u32 = 8192;

/// Upper bound for one frame payload (RGBA8, 7680 x 4320 is about 132 MB; keep the cap lower
/// than that while comfortably covering 4K: 4096 * 2160 * 4 = 35.4 MB).
pub const MAX_FRAME_BYTES: usize = 64 * 1024 * 1024;

/// Metadata that precedes the RGBA8 payload of a binary frame packet.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameHeader {
    /// Monotonic per-runtime frame counter.
    pub seq: u64,
    /// Physical pixel width.
    pub width: u32,
    /// Physical pixel height.
    pub height: u32,
    /// Device pixels per logical point.
    pub scale: f32,
    /// Runtime virtual clock in seconds when the frame was rendered.
    pub time_s: f64,
}

impl FrameHeader {
    /// Validates dimensions, scale and clock against the payload length that follows.
    pub fn validate(&self) -> Result<(), WireError> {
        if self.width == 0
            || self.height == 0
            || self.width > MAX_FRAME_DIMENSION
            || self.height > MAX_FRAME_DIMENSION
        {
            return Err(WireError::invalid(format!(
                "frame dimensions {}x{} are outside 1..={MAX_FRAME_DIMENSION}",
                self.width, self.height
            )));
        }
        if !self.scale.is_finite() || self.scale <= 0.0 {
            return Err(WireError::invalid(
                "frame scale must be finite and positive",
            ));
        }
        if !self.time_s.is_finite() || self.time_s < 0.0 {
            return Err(WireError::invalid(
                "frame time must be finite and non-negative",
            ));
        }
        let expected = self.pixel_len()?;
        if expected > MAX_FRAME_BYTES {
            return Err(WireError::TooLarge {
                kind: "frame",
                size: expected,
                max: MAX_FRAME_BYTES,
            });
        }
        Ok(())
    }

    /// Exact RGBA8 byte count for this header, using checked arithmetic.
    pub fn pixel_len(&self) -> Result<usize, WireError> {
        let pixels = (self.width as usize)
            .checked_mul(self.height as usize)
            .and_then(|count| count.checked_mul(4))
            .ok_or_else(|| WireError::invalid("frame dimensions overflow the pixel size"))?;
        Ok(pixels)
    }

    /// Validates the header and checks that `pixels` matches its dimensions.
    pub fn validate_pixels(&self, pixels: &[u8]) -> Result<(), WireError> {
        self.validate()?;
        let expected = self.pixel_len()?;
        if pixels.len() != expected {
            return Err(WireError::invalid(format!(
                "frame payload has {} bytes, expected {expected} for {}x{} RGBA8",
                pixels.len(),
                self.width,
                self.height
            )));
        }
        Ok(())
    }
}

/// A complete frame: metadata plus tightly packed straight-sRGB RGBA8 pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct FramePacket {
    pub header: FrameHeader,
    pub pixels: Vec<u8>,
}

impl FramePacket {
    pub fn new(header: FrameHeader, pixels: Vec<u8>) -> Result<Self, WireError> {
        header.validate_pixels(&pixels)?;
        Ok(Self { header, pixels })
    }
}
