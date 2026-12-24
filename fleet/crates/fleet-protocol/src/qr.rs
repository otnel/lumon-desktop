//! Invite join URLs and QR rendering for LUMON desktop and mobile clients.

use qrcode::render::svg;
use qrcode::{EcLevel, QrCode};
use serde::{Deserialize, Serialize};
use url::Url;

/// Rendered QR code: module matrix (true = dark) and a self-contained SVG.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrPayload {
    /// Number of modules per side (excluding the quiet zone).
    pub size: usize,
    /// Row-major matrix of QR modules, `true` for a dark module.
    pub modules: Vec<Vec<bool>>,
    /// SVG document with a four-module quiet zone, 240x240 minimum.
    pub svg: String,
}

/// Build the universal LUMON Fleet join link.
///
/// Format: `pymeshub://fleet/join?node=<node_id>&token=<invite_token>`.
/// The invite token is a base64url secret; callers must not log the URL.
pub fn join_url(node_id: &str, invite_token: &str) -> String {
    let mut url = Url::parse("pymeshub://fleet/join").expect("static join URL must parse");
    url.query_pairs_mut()
        .append_pair("node", node_id)
        .append_pair("token", invite_token);
    url.to_string()
}

/// Render `data` as a QR code. Uses error correction level M.
pub fn generate_qr(data: &str) -> Result<QrPayload, String> {
    let code = QrCode::with_error_correction_level(data.as_bytes(), EcLevel::M)
        .map_err(|_| "QR payload is too large".to_string())?;
    let width = code.width();
    let bits: Vec<bool> = code
        .to_colors()
        .into_iter()
        .map(|c| c == qrcode::Color::Dark)
        .collect();
    if bits.len() != width * width || width == 0 {
        return Err("QR matrix has an unexpected shape".to_string());
    }
    let mut modules = Vec::with_capacity(width);
    for row in bits.chunks(width) {
        modules.push(row.to_vec());
    }
    let svg = code
        .render::<svg::Color>()
        .min_dimensions(240, 240)
        .quiet_zone(true)
        .build();
    Ok(QrPayload {
        size: width,
        modules,
        svg,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_url_has_required_shape() {
        let url = join_url("node-1", "abc_DEF-123");
        assert_eq!(url, "pymeshub://fleet/join?node=node-1&token=abc_DEF-123");
        // Reserved characters are percent-encoded, not interpreted as structure.
        let url = join_url("node 1&x", "tok");
        let parsed = Url::parse(&url).unwrap();
        assert_eq!(parsed.scheme(), "pymeshub");
        assert_eq!(parsed.host_str(), Some("fleet"));
        assert_eq!(parsed.path(), "/join");
        assert!(url.contains("node=node+1%26x"));
    }

    #[test]
    fn qr_modules_and_svg_are_real() {
        let url = join_url("node-1", "abc_DEF-123");
        let qr = generate_qr(&url).unwrap();
        assert!(qr.size >= 21);
        assert_eq!(qr.modules.len(), qr.size);
        assert!(qr.modules.iter().all(|row| row.len() == qr.size));
        assert!(qr.modules.iter().flatten().any(|m| *m));
        assert!(qr.svg.starts_with("<?xml"));
        assert!(qr.svg.contains("<svg"));
        assert!(qr.svg.contains("</svg>"));
        assert!(qr.svg.contains("width="));
    }
}
