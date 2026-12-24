//! Signed update manifest and semantic version comparison.
//!
//! The manifest is published as a GitHub Release asset next to the binaries.
//! Only `windows-x64` is currently produced; every artifact URL must be HTTPS
//! (loopback HTTP is accepted for local integration tests).

use std::cmp::Ordering;
use std::env;

use reqwest::Url;
use serde::Deserialize;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/otnel/lumon-desktop/releases/latest/download/manifest.json";
pub const MAX_MANIFEST_BYTES: usize = 512 * 1024;
pub const MAX_SIGNATURE_BYTES: usize = 4 * 1024;
pub const MAX_ARTIFACT_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
enum PreId {
    Num(u64),
    Text(String),
}

impl PreId {
    fn parse(raw: &str) -> Result<Self, String> {
        if raw.is_empty() {
            return Err("Versión con identificador vacío.".to_string());
        }
        if raw.bytes().all(|b| b.is_ascii_digit()) {
            let value = raw
                .parse::<u64>()
                .map_err(|_| "Versión con identificador numérico inválido.".to_string())?;
            Ok(Self::Num(value))
        } else if raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            Ok(Self::Text(raw.to_string()))
        } else {
            Err("Versión con caracteres no válidos.".to_string())
        }
    }
}

impl Ord for PreId {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Num(a), Self::Num(b)) => a.cmp(b),
            (Self::Num(_), Self::Text(_)) => Ordering::Less,
            (Self::Text(_), Self::Num(_)) => Ordering::Greater,
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for PreId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Strict `major.minor.patch[-prerelease][+build]` version used for update
/// comparison and install directory names (never contains path separators).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Vec<PreId>,
}

impl Version {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let raw = raw.trim();
        if raw.is_empty() || raw.len() > 64 {
            return Err("Versión inválida.".to_string());
        }
        let without_build = raw.split_once('+').map_or(raw, |(left, _)| left);
        let (core, pre_raw) = match without_build.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (without_build, None),
        };
        let mut parts = core.split('.');
        let major = parts
            .next()
            .ok_or_else(|| "Versión inválida.".to_string())?
            .parse::<u64>()
            .map_err(|_| "Versión inválida.".to_string())?;
        let minor = parts
            .next()
            .ok_or_else(|| "Versión inválida.".to_string())?
            .parse::<u64>()
            .map_err(|_| "Versión inválida.".to_string())?;
        let patch = parts
            .next()
            .ok_or_else(|| "Versión inválida.".to_string())?
            .parse::<u64>()
            .map_err(|_| "Versión inválida.".to_string())?;
        if parts.next().is_some() {
            return Err("Versión inválida.".to_string());
        }
        let pre = match pre_raw {
            Some(pre) if !pre.is_empty() => pre
                .split('.')
                .map(PreId::parse)
                .collect::<Result<Vec<_>, _>>()?,
            Some(_) => return Err("Versión inválida.".to_string()),
            None => Vec::new(),
        };
        Ok(Self {
            major,
            minor,
            patch,
            pre,
        })
    }

}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if !self.pre.is_empty() {
            f.write_str("-")?;
            for (idx, id) in self.pre.iter().enumerate() {
                if idx > 0 {
                    f.write_str(".")?;
                }
                match id {
                    PreId::Num(value) => write!(f, "{value}")?,
                    PreId::Text(value) => f.write_str(value)?,
                }
            }
        }
        Ok(())
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.pre.cmp(&other.pre),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlatformFiles {
    pub desktop: Artifact,
    pub fleet_node: Artifact,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestFiles {
    #[serde(rename = "windows-x64")]
    pub windows_x64: PlatformFiles,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub schema: u32,
    pub version: String,
    #[serde(default)]
    pub channel: Option<String>,
    #[serde(default)]
    pub notes_url: Option<String>,
    pub files: ManifestFiles,
}

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub notes_url: Option<String>,
    pub desktop: Artifact,
    pub fleet_node: Artifact,
}

impl UpdateInfo {
    pub fn total_bytes(&self) -> u64 {
        self.desktop.size.saturating_add(self.fleet_node.size)
    }
}

fn valid_url(raw: &str) -> bool {
    let Ok(url) = Url::parse(raw) else {
        return false;
    };
    if !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    match url.scheme() {
        "https" => url.host_str().is_some(),
        "http" => matches!(
            url.host_str(),
            Some("127.0.0.1") | Some("localhost") | Some("[::1]")
        ),
        _ => false,
    }
}

fn validate_sha256(raw: &str) -> Result<String, String> {
    let value = raw.trim().to_ascii_lowercase();
    if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("El manifiesto contiene un hash SHA-256 inválido.".to_string());
    }
    Ok(value)
}

fn validate_artifact(artifact: Artifact, label: &str) -> Result<Artifact, String> {
    if !valid_url(&artifact.url) {
        return Err(format!("La URL de {label} no es válida."));
    }
    if artifact.size == 0 || artifact.size > MAX_ARTIFACT_BYTES {
        return Err(format!("El tamaño de {label} no es válido."));
    }
    Ok(Artifact {
        url: artifact.url,
        sha256: validate_sha256(&artifact.sha256)?,
        size: artifact.size,
    })
}

/// Parse and validate the manifest bytes. Version comparison is done by
/// [`newer_update`] so a valid but older manifest is not an error.
pub fn parse_manifest(bytes: &[u8]) -> Result<(Version, UpdateInfo), String> {
    let manifest: Manifest = serde_json::from_slice(bytes)
        .map_err(|_| "El manifiesto de actualización tiene un formato inválido.".to_string())?;
    if manifest.schema != 1 {
        return Err("El manifiesto usa una versión de esquema no compatible.".to_string());
    }
    if let Some(channel) = &manifest.channel
        && channel != "stable"
    {
        return Err("El manifiesto pertenece a un canal no compatible.".to_string());
    }
    let version = Version::parse(&manifest.version)?;
    if let Some(notes) = &manifest.notes_url
        && !valid_url(notes)
    {
        return Err("La URL de notas de la versión no es válida.".to_string());
    }
    let desktop = validate_artifact(manifest.files.windows_x64.desktop, "la aplicación")?;
    let fleet_node =
        validate_artifact(manifest.files.windows_x64.fleet_node, "Fleet Node")?;
    Ok((
        version.clone(),
        UpdateInfo {
            version: version.to_string(),
            notes_url: manifest.notes_url,
            desktop,
            fleet_node,
        },
    ))
}

/// Returns `Some(info)` only when the manifest version is strictly newer than
/// the running app and differs from the current version.
pub fn newer_update(bytes: &[u8], current: &str) -> Result<Option<UpdateInfo>, String> {
    let (remote, info) = parse_manifest(bytes)?;
    let current = Version::parse(current)?;
    if remote <= current {
        return Ok(None);
    }
    Ok(Some(info))
}

fn env_override(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

pub fn manifest_url() -> String {
    env_override("LUMON_UPDATE_MANIFEST_URL").unwrap_or_else(|| DEFAULT_MANIFEST_URL.to_string())
}

pub fn signature_url_for(manifest_url: &str) -> String {
    if let Some(url) = env_override("LUMON_UPDATE_SIGNATURE_URL") {
        return url;
    }
    if let Some(prefix) = manifest_url.strip_suffix("manifest.json") {
        return format!("{prefix}manifest.sig");
    }
    format!("{manifest_url}.sig")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_semver_order() {
        let v = |value: &str| Version::parse(value).expect("valid version");
        assert!(v("0.2.0") > v("0.1.9"));
        assert!(v("1.0.0") > v("0.99.99"));
        assert!(v("0.2.0") > v("0.2.0-rc.1"));
        assert!(v("0.2.0-rc.2") > v("0.2.0-rc.1"));
        assert!(v("0.2.0-rc.1") > v("0.2.0-beta.9"));
        assert_eq!(v("0.2.0+build.5"), v("0.2.0"));
        assert!(Version::parse("../evil").is_err());
        assert!(Version::parse("1.2").is_err());
        assert!(Version::parse("1.2.3.4").is_err());
    }

    #[test]
    fn manifest_accepts_only_valid_versions_and_artifacts() {
        let good = br#"{
            "schema": 1,
            "version": "0.2.0",
            "channel": "stable",
            "files": {
                "windows-x64": {
                    "desktop": {
                        "url": "https://github.com/otnel/lumon-desktop/releases/download/v0.2.0/lumon-desktop.exe",
                        "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                        "size": 1200
                    },
                    "fleetNode": {
                        "url": "https://github.com/otnel/lumon-desktop/releases/download/v0.2.0/fleet-node.exe",
                        "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                        "size": 800
                    }
                }
            }
        }"#;
        let info = newer_update(good, "0.1.0").expect("valid").expect("newer");
        assert_eq!(info.version, "0.2.0");
        assert_eq!(info.total_bytes(), 2000);
        assert!(newer_update(good, "0.2.0").expect("valid").is_none());
        assert!(newer_update(good, "0.3.0").expect("valid").is_none());

        let bad_scheme = std::str::from_utf8(good)
            .expect("utf8")
            .replace("https://github.com", "http://example.com");
        assert!(newer_update(bad_scheme.as_bytes(), "0.1.0").is_err());

        let bad_hash = std::str::from_utf8(good)
            .expect("utf8")
            .replace("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "xyz");
        assert!(newer_update(bad_hash.as_bytes(), "0.1.0").is_err());

        let bad_channel = std::str::from_utf8(good)
            .expect("utf8")
            .replace("\"stable\"", "\"beta\"");
        assert!(newer_update(bad_channel.as_bytes(), "0.1.0").is_err());
    }
}
