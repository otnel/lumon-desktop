//! Database maintenance tools for the Fleet Node: in-place encryption /
//! decryption, WAL-safe backups and key generation.
//!
//! None of these helpers print or log key material.

use std::fmt;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::backup::Backup;
use rusqlite::Connection;

use crate::db_key::{self, DbKey, KeyError};
use crate::store::{apply_key, detect_file_state, restrict_db_permissions, DbFileState};

/// Maintenance operation failure. Never contains key material.
#[derive(Debug)]
pub enum ToolError {
    Io(io::Error),
    Sql(rusqlite::Error),
    Key(KeyError),
    AlreadyExists(PathBuf),
    EncryptedNoKey,
    KeyForPlaintext,
    NotEncrypted,
    WrongKey,
    Integrity(String),
    Storage(String),
    MissingEnv(&'static str),
    InvalidArgs(String),
}

impl fmt::Display for ToolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ToolError::Io(err) => write!(f, "io error: {err}"),
            ToolError::Sql(err) => write!(f, "sqlite error: {err}"),
            ToolError::Key(err) => write!(f, "{err}"),
            ToolError::AlreadyExists(path) => {
                write!(f, "refusing to overwrite existing file {}", path.display())
            }
            ToolError::EncryptedNoKey => {
                write!(f, "database is encrypted; provide --key-file or --key")
            }
            ToolError::KeyForPlaintext => {
                write!(f, "database is not encrypted; a key must not be provided")
            }
            ToolError::NotEncrypted => write!(f, "database is not encrypted"),
            ToolError::WrongKey => {
                write!(f, "database key is incorrect or file is corrupt")
            }
            ToolError::Integrity(detail) => write!(f, "database integrity check failed: {detail}"),
            ToolError::Storage(detail) => write!(f, "{detail}"),
            ToolError::MissingEnv(name) => write!(f, "{name} is required"),
            ToolError::InvalidArgs(detail) => write!(f, "{detail}"),
        }
    }
}

impl std::error::Error for ToolError {}

impl From<io::Error> for ToolError {
    fn from(value: io::Error) -> Self {
        ToolError::Io(value)
    }
}

impl From<rusqlite::Error> for ToolError {
    fn from(value: rusqlite::Error) -> Self {
        ToolError::Sql(value)
    }
}

impl From<KeyError> for ToolError {
    fn from(value: KeyError) -> Self {
        ToolError::Key(value)
    }
}

fn sidecar_path(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

fn sibling_tmp(path: &Path, tag: &str) -> PathBuf {
    sidecar_path(path, &format!(".{tag}.tmp"))
}

fn remove_sidecars(path: &Path) {
    for suffix in ["-wal", "-shm", "-journal"] {
        let _ = fs::remove_file(sidecar_path(path, suffix));
    }
}

fn sync_file(path: &Path) -> Result<(), ToolError> {
    use std::fs::OpenOptions;
    OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)?
        .sync_all()?;
    Ok(())
}

fn open_keyed(path: &Path, key: &DbKey) -> Result<Connection, ToolError> {
    let conn = Connection::open(path)?;
    apply_key(&conn, key).map_err(|err| ToolError::Storage(err.to_string()))?;
    if conn
        .query_row("SELECT count(*) FROM sqlite_master", [], |row| {
            row.get::<_, i64>(0)
        })
        .is_err()
    {
        return Err(ToolError::WrongKey);
    }
    Ok(conn)
}

fn check_integrity(path: &Path, key: Option<&DbKey>) -> Result<i64, ToolError> {
    let conn = match key {
        Some(key) => open_keyed(path, key)?,
        None => Connection::open(path)?,
    };
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let result: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    if !result.eq_ignore_ascii_case("ok") {
        return Err(ToolError::Integrity(result));
    }
    Ok(version)
}

fn set_user_version(path: &Path, key: Option<&DbKey>, version: i64) -> Result<(), ToolError> {
    let conn = match key {
        Some(key) => open_keyed(path, key)?,
        None => Connection::open(path)?,
    };
    conn.pragma_update(None, "user_version", version)?;
    Ok(())
}

/// Export `src` into a brand-new SQLite file at `dest`, encrypted when
/// `dest_key` is `Some` (plaintext via `KEY ''` when `None`). Copies
/// `user_version`, verifies the result and fsyncs it.
pub(crate) fn export_database(
    src: &Connection,
    dest: &Path,
    dest_key: Option<&DbKey>,
) -> Result<i64, ToolError> {
    if dest.exists() {
        return Err(ToolError::AlreadyExists(dest.to_path_buf()));
    }
    let user_version: i64 = src.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let escaped = dest.to_string_lossy().replace('\'', "''");
    let attach = match dest_key {
        Some(key) => {
            let hex = key.sqlcipher_hex();
            format!(
                "ATTACH DATABASE '{escaped}' AS exported KEY \"x'{hex}'\";",
                hex = hex.as_str()
            )
        }
        None => format!("ATTACH DATABASE '{escaped}' AS exported KEY '';"),
    };
    src.execute_batch(&attach)?;
    let exported =
        src.execute_batch("SELECT sqlcipher_export('exported'); DETACH DATABASE exported;");
    if let Err(err) = exported {
        let _ = src.execute_batch("DETACH DATABASE exported;");
        let _ = fs::remove_file(dest);
        return Err(err.into());
    }
    let verified = (|| -> Result<(), ToolError> {
        set_user_version(dest, dest_key, user_version)?;
        let check_version = check_integrity(dest, dest_key)?;
        if check_version != user_version {
            return Err(ToolError::Integrity(format!(
                "schema version mismatch ({check_version} != {user_version})"
            )));
        }
        sync_file(dest)?;
        Ok(())
    })();
    if let Err(err) = verified {
        let _ = fs::remove_file(dest);
        return Err(err);
    }
    restrict_db_permissions(dest);
    Ok(user_version)
}

/// Encrypt a plaintext database file in place, atomically replacing it and
/// removing the old plaintext WAL/SHM sidecars. Leaves the original intact on
/// any failure.
pub(crate) fn encrypt_database_in_place(path: &Path, key: &DbKey) -> Result<(), ToolError> {
    if !matches!(
        detect_file_state(path).map_err(|e| ToolError::Storage(e.to_string()))?,
        DbFileState::Plaintext
    ) {
        return Err(ToolError::InvalidArgs(
            "encryption migration requires a plaintext database file".to_string(),
        ));
    }
    let tmp = sibling_tmp(path, "enc");
    if tmp.exists() {
        return Err(ToolError::AlreadyExists(tmp));
    }
    let src = Connection::open(path)?;
    let _ = src.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    let result = export_database(&src, &tmp, Some(key));
    drop(src);
    result?;
    remove_sidecars(path);
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err.into());
    }
    restrict_db_permissions(path);
    Ok(())
}

/// Decrypt an encrypted database file in place, atomically replacing it and
/// removing the old WAL/SHM sidecars. Leaves the original intact on failure.
pub fn decrypt_database(path: &Path, key: &DbKey) -> Result<(), ToolError> {
    let state = detect_file_state(path).map_err(|e| ToolError::Storage(e.to_string()))?;
    match state {
        DbFileState::MissingOrEmpty => {
            return Err(ToolError::Io(io::Error::new(
                io::ErrorKind::NotFound,
                "database file not found",
            )));
        }
        DbFileState::Plaintext => return Err(ToolError::NotEncrypted),
        DbFileState::Encrypted => {}
    }
    let tmp = sibling_tmp(path, "dec");
    if tmp.exists() {
        return Err(ToolError::AlreadyExists(tmp));
    }
    let src = open_keyed(path, key)?;
    let _ = src.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    let result = export_database(&src, &tmp, None);
    drop(src);
    result?;
    remove_sidecars(path);
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err.into());
    }
    restrict_db_permissions(path);
    Ok(())
}

/// WAL-safe online backup using SQLite's backup API. The destination keeps the
/// source encryption (encrypted when the source is encrypted).
pub fn backup_database(
    db_path: &Path,
    out_path: &Path,
    key: Option<&DbKey>,
) -> Result<(), ToolError> {
    if out_path.exists() {
        return Err(ToolError::AlreadyExists(out_path.to_path_buf()));
    }
    let state = detect_file_state(db_path).map_err(|e| ToolError::Storage(e.to_string()))?;
    let encrypted = match state {
        DbFileState::MissingOrEmpty => {
            return Err(ToolError::Io(io::Error::new(
                io::ErrorKind::NotFound,
                "database file not found",
            )));
        }
        DbFileState::Plaintext => {
            if key.is_some() {
                return Err(ToolError::KeyForPlaintext);
            }
            false
        }
        DbFileState::Encrypted => {
            if key.is_none() {
                return Err(ToolError::EncryptedNoKey);
            }
            true
        }
    };
    let src = match (encrypted, key) {
        (true, Some(key)) => open_keyed(db_path, key)?,
        _ => Connection::open(db_path)?,
    };
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let result = (|| -> Result<(), ToolError> {
        let mut dest = Connection::open(out_path)?;
        if let (true, Some(key)) = (encrypted, key) {
            apply_key(&dest, key).map_err(|err| ToolError::Storage(err.to_string()))?;
        }
        {
            let backup = Backup::new(&src, &mut dest)?;
            backup.run_to_completion(64, Duration::from_millis(10), None)?;
        }
        drop(dest);
        check_integrity(out_path, if encrypted { key } else { None })?;
        sync_file(out_path)?;
        Ok(())
    })();
    drop(src);
    if let Err(err) = result {
        let _ = fs::remove_file(out_path);
        return Err(err);
    }
    restrict_db_permissions(out_path);
    Ok(())
}

fn env_flag(name: &str) -> bool {
    std::env::var(name)
        .ok()
        .map(|value| {
            let trimmed = value.trim();
            !trimmed.is_empty() && trimmed != "0"
        })
        .unwrap_or(false)
}

fn env_opt(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn resolve_env_key() -> Result<Option<DbKey>, ToolError> {
    let stdin_enabled = env_flag("FLEET_DB_KEY_STDIN");
    let key_file = env_opt("FLEET_DB_KEY_FILE");
    let inline = env_opt("FLEET_DB_KEY");
    let sources = stdin_enabled as u8 + key_file.is_some() as u8 + inline.is_some() as u8;
    if sources > 1 {
        return Err(ToolError::InvalidArgs(
            "configure only one of FLEET_DB_KEY_FILE, FLEET_DB_KEY or FLEET_DB_KEY_STDIN"
                .to_string(),
        ));
    }
    if stdin_enabled {
        return Ok(Some(db_key::read_key_from_stdin()?));
    }
    if let Some(path) = key_file {
        return Ok(Some(db_key::load_key_file(Path::new(&path))?));
    }
    if let Some(text) = inline {
        return Ok(Some(DbKey::from_hex(&text)?));
    }
    Ok(None)
}

/// Maintenance entry point for `fleet-node decrypt-db`: reads `FLEET_DB_PATH`
/// and the key from the standard `FLEET_DB_KEY*` variables, then decrypts the
/// database in place.
pub fn decrypt_from_env() -> Result<(), ToolError> {
    let db_path = env_opt("FLEET_DB_PATH").ok_or(ToolError::MissingEnv("FLEET_DB_PATH"))?;
    let key = resolve_env_key()?.ok_or(ToolError::EncryptedNoKey)?;
    decrypt_database(Path::new(&db_path), &key)
}

/// Read a key from a file for maintenance commands (wrapper for CLI use).
pub fn load_key_file(path: &Path) -> Result<DbKey, ToolError> {
    Ok(db_key::load_key_file(path)?)
}

/// Parse a hex key for maintenance commands (wrapper for CLI use).
pub fn parse_key_hex(text: &str) -> Result<DbKey, ToolError> {
    Ok(DbKey::from_hex(text)?)
}

/// Read a key from stdin for maintenance commands.
pub fn read_stdin_key() -> Result<DbKey, ToolError> {
    Ok(db_key::read_key_from_stdin()?)
}
