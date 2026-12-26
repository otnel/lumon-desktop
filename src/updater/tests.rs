use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use ring::digest::{Context, SHA256};
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};

use super::install::{DESKTOP_FILE, FLEET_FILE, PreparedUpdate, commit_prepared};
use super::manifest::{Artifact, UpdateInfo};
use super::state::UpdaterEvent;
use super::verify::{hex_encode, verify_with_key};
use super::worker::run_check_verified;
use crate::State;

static TEST_SEQ: AtomicU64 = AtomicU64::new(1);

fn temp_root(name: &str) -> std::path::PathBuf {
    let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "lumon-worker-{name}-{}-{seq}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create temp root");
    root
}

fn sha256_bytes(bytes: &[u8]) -> String {
    let mut context = Context::new(&SHA256);
    context.update(bytes);
    hex_encode(context.finish().as_ref())
}

fn handle_request(stream: &mut TcpStream, routes: &HashMap<String, Vec<u8>>) {
    // On Windows an accepted socket can inherit the listener's nonblocking
    // mode; force blocking reads before arming the short request timeout.
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut request = Vec::new();
    let mut buffer = [0u8; 1024];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => {
                request.extend_from_slice(&buffer[..read]);
                if request.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let first_line = String::from_utf8_lossy(&request)
        .lines()
        .next()
        .unwrap_or_default()
        .to_string();
    let path = first_line
        .split_whitespace()
        .nth(1)
        .map(str::to_string)
        .unwrap_or_default();
    let (status, body): (&str, &[u8]) = match routes.get(&path) {
        Some(body) => ("200 OK", body.as_slice()),
        None => ("404 Not Found", b"not found"),
    };
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\nContent-Type: application/octet-stream\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
}

fn serve_on(
    listener: TcpListener,
    routes: HashMap<String, Vec<u8>>,
) -> (Arc<AtomicBool>, thread::JoinHandle<()>) {
    listener.set_nonblocking(true).expect("nonblocking");
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = Arc::clone(&stop);
    let handle = thread::spawn(move || {
        while !stop_thread.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => handle_request(&mut stream, &routes),
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(_) => break,
            }
        }
    });
    (stop, handle)
}

fn local_listener() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local port");
    let port = listener.local_addr().expect("local addr").port();
    (listener, port)
}

#[test]
fn signed_manifest_downloads_verifies_and_commits() {
    let root = temp_root("e2e");
    fs::write(root.join(DESKTOP_FILE), b"launcher").expect("launcher");
    let desktop_bytes = b"desktop-artifact-9.9.9";
    let fleet_bytes = b"fleet-artifact-9.9.9";
    let rng = SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).expect("key");
    let key_pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).expect("keypair");
    let public_key = key_pair.public_key().as_ref().to_vec();

    let (listener, port) = local_listener();
    let manifest = format!(
        r#"{{
          "schema": 1,
          "version": "9.9.9",
          "channel": "stable",
          "files": {{
            "windows-x64": {{
              "desktop": {{
                "url": "http://127.0.0.1:{port}/desktop.exe",
                "sha256": "{}",
                "size": {}
              }},
              "fleetNode": {{
                "url": "http://127.0.0.1:{port}/fleet.exe",
                "sha256": "{}",
                "size": {}
              }}
            }}
          }}
        }}"#,
        sha256_bytes(desktop_bytes),
        desktop_bytes.len(),
        sha256_bytes(fleet_bytes),
        fleet_bytes.len()
    );
    let signature = hex_encode(key_pair.sign(manifest.as_bytes()).as_ref());
    let mut routes = HashMap::new();
    routes.insert("/manifest.json".to_string(), manifest.into_bytes());
    routes.insert("/manifest.sig".to_string(), signature.into_bytes());
    routes.insert("/desktop.exe".to_string(), desktop_bytes.to_vec());
    routes.insert("/fleet.exe".to_string(), fleet_bytes.to_vec());
    let (stop, handle) = serve_on(listener, routes);

    let (tx, rx) = std::sync::mpsc::channel();
    run_check_verified(
        tx,
        Ok(root.clone()),
        format!("http://127.0.0.1:{port}/manifest.json"),
        format!("http://127.0.0.1:{port}/manifest.sig"),
        move |manifest, signature| verify_with_key(&public_key, manifest, signature),
    );
    stop.store(true, Ordering::Relaxed);
    let _ = handle.join();

    let mut prepared = None;
    let mut found = false;
    while let Ok(event) = rx.try_recv() {
        match event {
            UpdaterEvent::UpdateFound(info) => {
                found = true;
                assert_eq!(info.version, "9.9.9");
            }
            UpdaterEvent::Progress { downloaded, total } => {
                assert!(downloaded <= total);
            }
            UpdaterEvent::Ready(value) => prepared = Some(value),
            UpdaterEvent::UpToDate { .. } => panic!("expected update"),
            UpdaterEvent::Failed(message) => panic!("update failed: {message}"),
        }
    }
    assert!(found, "UpdateFound event emitted");
    let prepared = prepared.expect("Ready event emitted");
    assert!(Path::new(&prepared.staging).join(DESKTOP_FILE).is_file());
    let commit = commit_prepared(&prepared).expect("commit");
    assert_eq!(commit.version, "9.9.9");
    assert!(
        root.join("versions")
            .join("9.9.9")
            .join(DESKTOP_FILE)
            .is_file()
    );
    assert!(
        root.join("versions")
            .join("9.9.9")
            .join(FLEET_FILE)
            .is_file()
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn invalid_signature_fails_before_download() {
    let root = temp_root("bad-sig");
    let manifest = br#"{"schema":1,"version":"0.2.0","files":{"windows-x64":{"desktop":{"url":"https://example.com/a.exe","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","size":1},"fleetNode":{"url":"https://example.com/b.exe","sha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","size":1}}}}"#;
    let mut routes = HashMap::new();
    routes.insert("/manifest.json".to_string(), manifest.to_vec());
    routes.insert("/manifest.sig".to_string(), vec![b'0'; 128]);
    let (listener, port) = local_listener();
    let (stop, handle) = serve_on(listener, routes);
    let (tx, rx) = std::sync::mpsc::channel();
    run_check_verified(
        tx,
        Ok(root.clone()),
        format!("http://127.0.0.1:{port}/manifest.json"),
        format!("http://127.0.0.1:{port}/manifest.sig"),
        |manifest, signature| verify_with_key(&[0u8; 32], manifest, signature),
    );
    stop.store(true, Ordering::Relaxed);
    let _ = handle.join();
    let events: Vec<_> = rx.try_iter().collect();
    assert!(matches!(events.as_slice(), [UpdaterEvent::Failed(_)]));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn accepting_prepared_update_marks_apply_pending_without_launching() {
    let artifact = Artifact {
        url: "https://example.com/lumon-desktop.exe".to_string(),
        sha256: "a".repeat(64),
        size: 1,
    };
    let fleet = Artifact {
        url: "https://example.com/fleet-node.exe".to_string(),
        sha256: "b".repeat(64),
        size: 1,
    };
    let prepared = PreparedUpdate {
        info: UpdateInfo {
            version: "0.2.0".to_string(),
            notes_url: None,
            desktop: artifact,
            fleet_node: fleet,
        },
        root: "root".to_string(),
        staging: "root/staging/0.2.0".to_string(),
    };
    let mut state = State {
        update_available: true,
        ..State::default()
    };
    state.updater.prepared = Some(prepared);
    state.accept_update();
    assert!(!state.update_available);
    assert!(state.update_apply_pending);
    assert_eq!(state.swap_kind, Some(crate::transition::SwapKind::Update));

    let mut reduced = State {
        update_available: true,
        reduce_motion: true,
        ..State::default()
    };
    reduced.updater.prepared = Some(PreparedUpdate {
        info: UpdateInfo {
            version: "0.2.0".to_string(),
            notes_url: None,
            desktop: Artifact {
                url: "https://example.com/lumon-desktop.exe".to_string(),
                sha256: "a".repeat(64),
                size: 1,
            },
            fleet_node: Artifact {
                url: "https://example.com/fleet-node.exe".to_string(),
                sha256: "b".repeat(64),
                size: 1,
            },
        },
        root: "root".to_string(),
        staging: "root/staging/0.2.0".to_string(),
    });
    reduced.accept_update();
    assert!(reduced.update_apply_pending);
    assert!(!reduced.update_notice_pending);
    assert!(!reduced.swap_active());
}
