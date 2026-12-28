//! SQLCipher storage tests: encrypted roundtrips, fail-closed behavior,
//! automatic plaintext migration, file permissions and admin status endpoints.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::TestEnv;
use fleet_node::store::schema_version;
use fleet_node::{Config, DbKey, KeySource, Store};
use fleet_protocol::tokens::generate_uuid_v4;
use fleet_protocol::types::StorageStatus;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fleet-encryption-{tag}-{}", generate_uuid_v4()));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn hex_key(nibble: &str) -> String {
    nibble.repeat(32)
}

fn scan_for_marker(path: &Path, marker: &[u8]) -> bool {
    let mut paths = vec![path.to_path_buf()];
    for suffix in ["-wal", "-shm"] {
        let mut os = path.as_os_str().to_os_string();
        os.push(suffix);
        let sidecar = PathBuf::from(os);
        if sidecar.exists() {
            paths.push(sidecar);
        }
    }
    paths.iter().any(|candidate| {
        let bytes = fs::read(candidate).unwrap_or_default();
        bytes.windows(marker.len()).any(|window| window == marker)
    })
}

fn raw_agency_id(path: &Path, key_hex: Option<&str>) -> String {
    let conn = rusqlite::Connection::open(path).expect("open raw sqlite");
    if let Some(hex) = key_hex {
        conn.execute_batch(&format!("PRAGMA key = \"x'{hex}'\";"))
            .expect("apply key");
    }
    conn.query_row(
        "SELECT agency_id FROM node_config WHERE id = 'node-1'",
        [],
        |row| row.get(0),
    )
    .expect("read node_config")
}

fn cleanup(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn encrypted_store_roundtrip_hides_plaintext_in_db_and_sidecars() {
    let dir = temp_dir("roundtrip");
    let path = dir.join("fleet-node.sqlite3");
    let path_str = path.to_str().expect("path");
    let key = DbKey::from_hex(&hex_key("11")).expect("key");
    {
        let store = Store::open_with_key(path_str, Some(&key)).expect("open encrypted");
        assert!(store.is_encrypted());
        store
            .initialize_node("node-1", "agency-SECRETMARKER", 1_000)
            .expect("init");
    }
    let bytes = fs::read(&path).expect("read db");
    assert!(bytes.len() >= 16);
    assert_ne!(&bytes[..16], b"SQLite format 3\0");
    assert!(
        !scan_for_marker(&path, b"SECRETMARKER"),
        "plaintext marker leaked into database or sidecars"
    );
    assert!(!dir.join("fleet-node.sqlite3.enc.tmp").exists());
    assert_eq!(
        raw_agency_id(&path, Some(&hex_key("11"))),
        "agency-SECRETMARKER"
    );
    let store = Store::open_with_key(path_str, Some(&key)).expect("reopen encrypted");
    assert!(store.is_encrypted());
    let (_, schema) = store.node_descriptor().expect("descriptor");
    assert_eq!(schema, schema_version());
    drop(store);
    cleanup(&dir);
}

#[test]
fn missing_or_wrong_key_fails_closed_and_leaves_file_intact() {
    let dir = temp_dir("failclosed");
    let path = dir.join("fleet-node.sqlite3");
    let path_str = path.to_str().expect("path");
    let key = DbKey::from_hex(&hex_key("aa")).expect("key");
    {
        let store = Store::open_with_key(path_str, Some(&key)).expect("open encrypted");
        store
            .initialize_node("node-1", "agency-SECRETMARKER", 1_000)
            .expect("init");
    }
    let original = fs::read(&path).expect("read db");

    let err = Store::open_with_key(path_str, None)
        .err()
        .expect("missing key must fail");
    assert!(
        err.to_string().contains("encrypted"),
        "unexpected missing-key error: {err}"
    );
    assert_eq!(fs::read(&path).expect("read db"), original);

    let wrong = DbKey::from_hex(&hex_key("bb")).expect("wrong key");
    let err = Store::open_with_key(path_str, Some(&wrong))
        .err()
        .expect("wrong key must fail");
    let message = err.to_string();
    assert!(
        message.contains("incorrect") || message.contains("corrupt"),
        "unexpected wrong-key error: {message}"
    );
    assert_eq!(fs::read(&path).expect("read db"), original);
    cleanup(&dir);
}

#[test]
fn plaintext_database_is_migrated_in_place() {
    let dir = temp_dir("migrate");
    let path = dir.join("fleet-node.sqlite3");
    let path_str = path.to_str().expect("path");
    {
        let store = Store::open(path_str).expect("open plaintext");
        assert!(!store.is_encrypted());
        store
            .initialize_node("node-1", "agency-SECRETMARKER", 1_000)
            .expect("init");
    }
    let key = DbKey::from_hex(&hex_key("cc")).expect("key");
    {
        let store = Store::open_with_key(path_str, Some(&key)).expect("migrate");
        assert!(store.is_encrypted());
        let (_, schema) = store.node_descriptor().expect("descriptor");
        assert_eq!(schema, schema_version());
    }
    let bytes = fs::read(&path).expect("read db");
    assert!(bytes.len() >= 16);
    assert_ne!(&bytes[..16], b"SQLite format 3\0");
    assert!(!dir.join("fleet-node.sqlite3.enc.tmp").exists());
    assert!(
        !scan_for_marker(&path, b"SECRETMARKER"),
        "plaintext marker leaked after migration"
    );
    assert_eq!(
        raw_agency_id(&path, Some(&hex_key("cc"))),
        "agency-SECRETMARKER"
    );
    cleanup(&dir);
}

#[test]
fn key_debug_output_is_redacted_in_key_and_config() {
    let hex = hex_key("12");
    let key = DbKey::from_hex(&hex).expect("key");
    let key_debug = format!("{key:?}");
    assert_eq!(key_debug, "DbKey(<redacted>)");
    assert!(!key_debug.contains(&hex));

    let mut config = Config::local(
        "agency-1",
        "node-1",
        "https://identity.test",
        KeySource::Static(r#"{"kty":"EC"}"#.to_string()),
    );
    config.db_key_inline = Some(key);
    let config_debug = format!("{config:?}");
    assert!(config_debug.contains("<redacted>"));
    assert!(!config_debug.contains(&hex));
}

#[cfg(unix)]
#[test]
fn unix_database_files_are_restricted_to_owner() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp_dir("perms");
    let path = dir.join("fleet-node.sqlite3");
    let key = DbKey::from_hex(&hex_key("dd")).expect("key");
    {
        let store = Store::open_with_key(path.to_str().expect("path"), Some(&key)).expect("open");
        store
            .initialize_node("node-1", "agency-perms", 1_000)
            .expect("init");
    }
    let mode = fs::metadata(&path).expect("metadata").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    cleanup(&dir);
}

#[tokio::test]
async fn admin_storage_reports_encryption_and_shutdown_is_authenticated() {
    let dir = temp_dir("admin");
    let path = dir.join("fleet-node.sqlite3");
    let key_hex = hex_key("ef");
    let env =
        TestEnv::start_file_with_key(path.to_str().expect("path"), &key_hex, |_config, _addr| {})
            .await;

    let unauth = env.public_get("/fleet/v1/admin/storage").await;
    assert_eq!(unauth.status(), 401);
    let response = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/storage", None)
        .await;
    assert_eq!(response.status(), 200);
    let status: StorageStatus = response.json().await.expect("status json");
    assert!(status.encrypted);

    let plain = TestEnv::start().await;
    let response = plain
        .admin(reqwest::Method::GET, "/fleet/v1/admin/storage", None)
        .await;
    assert_eq!(response.status(), 200);
    let status: StorageStatus = response.json().await.expect("status json");
    assert!(!status.encrypted);

    let unauth = env
        .http
        .post(format!("{}/fleet/v1/admin/shutdown", env.base))
        .send()
        .await
        .expect("unauth shutdown");
    assert_eq!(unauth.status(), 401);

    let response = env
        .admin(reqwest::Method::POST, "/fleet/v1/admin/shutdown", None)
        .await;
    assert_eq!(response.status(), 202);
    let body: serde_json::Value = response.json().await.expect("shutdown json");
    assert_eq!(body["shuttingDown"], true);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while !env.is_stopped() && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(env.is_stopped());
    drop(env);
    cleanup(&dir);
}
