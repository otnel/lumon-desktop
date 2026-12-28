//! Database encryption key handling for the Fleet Node.
//!
//! Keys are always 32 random bytes, represented on the wire/filesystem as 64
//! lowercase or uppercase hex characters. Key material is never formatted in
//! errors or `Debug` output, and the backing bytes are zeroized on drop.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, Read, Write};
use std::path::Path;

use zeroize::Zeroizing;

/// Raw key length in bytes.
pub const KEY_BYTES: usize = 32;
/// Hex representation length for a 256-bit key.
pub const KEY_HEX_LEN: usize = 64;
/// Maximum bytes accepted from the stdin key channel (hex + whitespace).
const MAX_STDIN_KEY_BYTES: usize = 128;

/// Key loading/parsing failure. Never contains key material.
#[derive(Debug)]
pub enum KeyError {
    BadFormat,
    TooLong,
    NoEntropy,
    Io(io::Error),
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KeyError::BadFormat => {
                write!(
                    f,
                    "database key must be {KEY_HEX_LEN} hexadecimal characters"
                )
            }
            KeyError::TooLong => write!(f, "database key input is too long"),
            KeyError::NoEntropy => write!(f, "could not generate a random database key"),
            KeyError::Io(err) => write!(f, "could not read database key: {err}"),
        }
    }
}

impl std::error::Error for KeyError {}

impl From<io::Error> for KeyError {
    fn from(value: io::Error) -> Self {
        KeyError::Io(value)
    }
}

/// 256-bit database key. `Debug` never reveals the key bytes.
#[derive(Clone)]
pub struct DbKey(Zeroizing<[u8; KEY_BYTES]>);

impl fmt::Debug for DbKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DbKey(<redacted>)")
    }
}

impl DbKey {
    /// Generate a fresh random key using the OS CSPRNG.
    pub fn generate() -> Result<Self, KeyError> {
        use ring::rand::{SecureRandom, SystemRandom};
        let mut bytes = [0u8; KEY_BYTES];
        SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| KeyError::NoEntropy)?;
        Ok(Self(Zeroizing::new(bytes)))
    }

    /// Parse a 64-character hexadecimal key (surrounding whitespace ignored).
    pub fn from_hex(text: &str) -> Result<Self, KeyError> {
        let trimmed = text.trim();
        let bytes = trimmed.as_bytes();
        if bytes.len() != KEY_HEX_LEN {
            return Err(KeyError::BadFormat);
        }
        let mut out = [0u8; KEY_BYTES];
        for (index, pair) in bytes.chunks_exact(2).enumerate() {
            let high = hex_nibble(pair[0]).ok_or(KeyError::BadFormat)?;
            let low = hex_nibble(pair[1]).ok_or(KeyError::BadFormat)?;
            out[index] = (high << 4) | low;
        }
        Ok(Self(Zeroizing::new(out)))
    }

    /// Hex representation for SQLCipher (`PRAGMA key` / stdin / key file).
    /// Callers must not log the returned value.
    pub(crate) fn sqlcipher_hex(&self) -> Zeroizing<String> {
        let mut out = String::with_capacity(KEY_HEX_LEN);
        for byte in self.0.iter() {
            use std::fmt::Write as _;
            let _ = write!(out, "{byte:02x}");
        }
        Zeroizing::new(out)
    }
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Read and validate a key file. On Unix a warning is emitted when the file is
/// readable by group/other users (the file is still accepted).
pub fn load_key_file(path: &Path) -> Result<DbKey, KeyError> {
    let text = fs::read_to_string(path)?;
    let key = DbKey::from_hex(&text)?;
    warn_if_permissive(path);
    Ok(key)
}

#[cfg(unix)]
fn warn_if_permissive(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = fs::metadata(path) {
        let mode = meta.permissions().mode();
        if mode & 0o077 != 0 {
            tracing::warn!(
                "database key file is readable by other local users; restrict it to 0600"
            );
        }
    }
}

#[cfg(not(unix))]
fn warn_if_permissive(_path: &Path) {}

/// Read one key line (at most 128 bytes) from stdin.
pub fn read_key_from_stdin() -> Result<DbKey, KeyError> {
    let stdin = io::stdin();
    let mut lock = stdin.lock();
    read_key_from_reader(&mut lock)
}

/// Parse a single key line from a bounded reader. Used by tests.
pub fn read_key_from_reader<R: BufRead>(reader: &mut R) -> Result<DbKey, KeyError> {
    let mut buf = String::new();
    let limit = (MAX_STDIN_KEY_BYTES + 1) as u64;
    let read = reader.by_ref().take(limit).read_line(&mut buf)?;
    if read > MAX_STDIN_KEY_BYTES {
        return Err(KeyError::TooLong);
    }
    if buf.trim().is_empty() {
        return Err(KeyError::BadFormat);
    }
    DbKey::from_hex(&buf)
}

/// Write a key (hex + newline) to `path`, restricting permissions to 0600 on
/// Unix. The key is not printed anywhere.
pub fn write_key_file(path: &Path, key: &DbKey) -> Result<(), KeyError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let mut options = OpenOptions::new();
    options.create(true).truncate(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    let hex = key.sqlcipher_hex();
    file.write_all(hex.as_bytes())?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// Generate a fresh random key and write it to `path`.
pub fn generate_key_file(path: &Path) -> Result<(), KeyError> {
    let key = DbKey::generate()?;
    write_key_file(path, &key)
}
