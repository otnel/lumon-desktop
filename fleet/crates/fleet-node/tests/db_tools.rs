//! Database maintenance tool tests: key generation, WAL-safe backups and
//! in-place decryption.

use std::fs;
use std::path::{Path, PathBuf};

use fleet_node::db_key::{self, generate_key_file};
use fleet_node::db_tools::{backup_database, decrypt_database, ToolError};
use fleet_node::{DbKey, Store};
use fleet_protocol::tokens::generate_uuid_v4;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fleet-dbtools-{tag}-{}", generate_uuid_v4()));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn hex_key(nibble: &str) -> String {
    nibble.repeat(32)
}

fn cleanup(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

fn agency_from_plain(path: &Path) -> String {
    let conn = rusqlite::Connection::open(path).expect("open sqlite");
    conn.query_row(
        "SELECT agency_id FROM node_config WHERE id = 'node-1'",
        [],
        |row| row.get(0),
    )
    .expect("read node_config")
}

fn agency_from_encrypted(path: &Path, key_hex: &str) -> String {
    let conn = rusqlite::Connection::open(path).expect("open sqlite");
    conn.execute_batch(&format!("PRAGMA key = \"x'{key_hex}'\";"))
        .expect("apply key");
    conn.query_row(
        "SELECT agency_id FROM node_config WHERE id = 'node-1'",
        [],
        |row| row.get(0),
    )
    .expect("read node_config")
}

#[test]
fn generated_key_file_has_64_hex_chars_and_owner_only_permissions() {
    let dir = temp_dir("keygen");
    let key_path = dir.join("fleet-db.key");
    generate_key_file(&key_path).expect("generate key");
    let text = fs::read_to_string(&key_path).expect("read key");
    let trimmed = text.trim();
    assert_eq!(trimmed.len(), 64);
    assert!(DbKey::from_hex(trimmed).is_ok());
    let loaded = db_key::load_key_file(&key_path).expect("load key");
    assert_eq!(format!("{loaded:?}"), "DbKey(<redacted>)");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&key_path)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }
    cleanup(&dir);
}

#[test]
fn backup_captures_uncheckpointed_wal_writes_and_refuses_overwrite() {
    let dir = temp_dir("backup-plain");
    let db_path = dir.join("fleet-node.sqlite3");
    let out_path = dir.join("backup.sqlite3");
    let store = Store::open(db_path.to_str().expect("path")).expect("open store");
    store
        .initialize_node("node-1", "agency-backup", 1_000)
        .expect("init");
    let mut wal_os = db_path.as_os_str().to_os_string();
    wal_os.push("-wal");
    let wal = PathBuf::from(wal_os);
    assert!(wal.exists(), "expected a live WAL sidecar");
    assert!(fs::metadata(&wal).expect("wal metadata").len() > 0);

    backup_database(&db_path, &out_path, None).expect("backup");
    let header = fs::read(&out_path).expect("read backup");
    assert_eq!(&header[..16], b"SQLite format 3\0");
    assert_eq!(agency_from_plain(&out_path), "agency-backup");

    let err = backup_database(&db_path, &out_path, None).expect_err("must not overwrite");
    assert!(matches!(err, ToolError::AlreadyExists(_)));

    drop(store);
    cleanup(&dir);
}

#[test]
fn encrypted_backup_keeps_encryption_and_requires_key() {
    let dir = temp_dir("backup-enc");
    let db_path = dir.join("fleet-node.sqlite3");
    let out_path = dir.join("backup-enc.sqlite3");
    let out_plain = dir.join("backup-plain.sqlite3");
    let key_hex = hex_key("5a");
    let key = DbKey::from_hex(&key_hex).expect("key");
    let store = Store::open_with_key(db_path.to_str().expect("path"), Some(&key)).expect("open");
    store
        .initialize_node("node-1", "agency-encrypted-backup", 1_000)
        .expect("init");

    backup_database(&db_path, &out_path, Some(&key)).expect("encrypted backup");
    let header = fs::read(&out_path).expect("read backup");
    assert_ne!(&header[..16], b"SQLite format 3\0");
    assert_eq!(
        agency_from_encrypted(&out_path, &key_hex),
        "agency-encrypted-backup"
    );
    {
        let reopened = Store::open_with_key(out_path.to_str().expect("path"), Some(&key))
            .expect("reopen backup with key");
        assert!(reopened.is_encrypted());
    }

    let err = backup_database(&db_path, &out_plain, None).expect_err("missing key");
    assert!(matches!(err, ToolError::EncryptedNoKey));
    assert!(!out_plain.exists());

    let plain_db = dir.join("plain.sqlite3");
    {
        let plain = Store::open(plain_db.to_str().expect("path")).expect("open plain");
        plain
            .initialize_node("node-1", "agency-plain", 1_000)
            .expect("init");
    }
    let err = backup_database(&plain_db, &dir.join("plain-keyed.sqlite3"), Some(&key))
        .expect_err("key for plaintext must be rejected");
    assert!(matches!(err, ToolError::KeyForPlaintext));

    drop(store);
    cleanup(&dir);
}

#[test]
fn decrypt_database_roundtrip_rejects_wrong_key_and_plaintext() {
    let dir = temp_dir("decrypt");
    let db_path = dir.join("fleet-node.sqlite3");
    let key_hex = hex_key("6b");
    let key = DbKey::from_hex(&key_hex).expect("key");
    let wrong = DbKey::from_hex(&hex_key("6c")).expect("wrong key");
    {
        let store = Store::open_with_key(db_path.to_str().expect("path"), Some(&key))
            .expect("open encrypted");
        store
            .initialize_node("node-1", "agency-decrypt", 1_000)
            .expect("init");
    }
    let before = fs::read(&db_path).expect("read encrypted");

    let err = decrypt_database(&db_path, &wrong).expect_err("wrong key must fail");
    assert!(matches!(err, ToolError::WrongKey));
    assert_eq!(fs::read(&db_path).expect("read encrypted"), before);

    decrypt_database(&db_path, &key).expect("decrypt");
    let header = fs::read(&db_path).expect("read decrypted");
    assert_eq!(&header[..16], b"SQLite format 3\0");
    assert_eq!(agency_from_plain(&db_path), "agency-decrypt");

    let err = decrypt_database(&db_path, &key).expect_err("already plaintext");
    assert!(matches!(err, ToolError::NotEncrypted));
    cleanup(&dir);
}
