//! Background manifest check and artifact download. All network and disk work
//! runs on a worker thread; events are drained by `updater::poll`.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Once;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use reqwest::blocking::Client;
use ring::digest::{Context, SHA256};

use super::install::{self, DESKTOP_FILE, FLEET_FILE};
use super::manifest::{self, Artifact, UpdateInfo, CURRENT_VERSION, MAX_MANIFEST_BYTES, MAX_SIGNATURE_BYTES};
use super::state::UpdaterEvent;
use super::verify::{hex_encode, verify_manifest_signature};
use crate::State;

fn install_tls() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

fn http_client() -> Result<Client, String> {
    install_tls();
    Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .map_err(|_| "No se pudo iniciar el cliente de actualizaciones.".to_string())
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn emit(tx: &Sender<UpdaterEvent>, event: UpdaterEvent) {
    let _ = tx.send(event);
}

fn fetch_limited(
    client: &Client,
    url: &str,
    limit: usize,
    timeout: Duration,
) -> Result<Vec<u8>, String> {
    let response = client
        .get(url)
        .timeout(timeout)
        .header(reqwest::header::ACCEPT, "application/json, text/plain, */*")
        .send()
        .map_err(|_| "No se pudo consultar el servidor de actualizaciones.".to_string())?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!(
            "El servidor de actualizaciones respondió HTTP {status}."
        ));
    }
    if let Some(length) = response.content_length()
        && length > limit as u64
    {
        return Err("La respuesta del servidor de actualizaciones es demasiado grande.".to_string());
    }
    let mut buffer = Vec::new();
    response
        .take(limit as u64 + 1)
        .read_to_end(&mut buffer)
        .map_err(|_| "No se pudo leer la respuesta del servidor de actualizaciones.".to_string())?;
    if buffer.len() > limit {
        return Err("La respuesta del servidor de actualizaciones es demasiado grande.".to_string());
    }
    Ok(buffer)
}

fn download_artifact(
    client: &Client,
    artifact: &Artifact,
    destination: &Path,
    completed_before: u64,
    total: u64,
    tx: &Sender<UpdaterEvent>,
) -> Result<u64, String> {
    let mut response = client
        .get(&artifact.url)
        .timeout(Duration::from_secs(300))
        .send()
        .map_err(|_| "No se pudo descargar la actualización.".to_string())?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!(
            "La descarga de la actualización respondió HTTP {status}."
        ));
    }
    let mut file = File::create(destination)
        .map_err(|_| "No se pudo preparar el archivo de la actualización.".to_string())?;
    let mut hasher = Context::new(&SHA256);
    let mut buffer = [0u8; 64 * 1024];
    let mut size = 0u64;
    let mut last_emit = Instant::now();
    loop {
        let read = response
            .read(&mut buffer)
            .map_err(|_| "Se interrumpió la descarga de la actualización.".to_string())?;
        if read == 0 {
            break;
        }
        size = size.saturating_add(read as u64);
        if size > artifact.size {
            return Err("La descarga excede el tamaño indicado en el manifiesto.".to_string());
        }
        hasher.update(&buffer[..read]);
        file.write_all(&buffer[..read])
            .map_err(|_| "No se pudo guardar la actualización descargada.".to_string())?;
        if last_emit.elapsed() >= Duration::from_millis(100) {
            emit(
                tx,
                UpdaterEvent::Progress {
                    downloaded: completed_before.saturating_add(size).min(total),
                    total,
                },
            );
            last_emit = Instant::now();
        }
    }
    file.sync_all()
        .map_err(|_| "No se pudo guardar la actualización descargada.".to_string())?;
    if size != artifact.size {
        return Err("El tamaño de la actualización no coincide con el manifiesto.".to_string());
    }
    let digest = hex_encode(hasher.finish().as_ref());
    if digest != artifact.sha256 {
        return Err("La verificación SHA-256 de la actualización falló.".to_string());
    }
    emit(
        tx,
        UpdaterEvent::Progress {
            downloaded: completed_before.saturating_add(size).min(total),
            total,
        },
    );
    Ok(size)
}

fn run_check(
    tx: Sender<UpdaterEvent>,
    root: Result<std::path::PathBuf, String>,
    manifest_url: String,
    signature_url: String,
) {
    run_check_verified(tx, root, manifest_url, signature_url, verify_manifest_signature);
}

pub(super) fn run_check_verified<F>(
    tx: Sender<UpdaterEvent>,
    root: Result<std::path::PathBuf, String>,
    manifest_url: String,
    signature_url: String,
    verify_signature: F,
) where
    F: Fn(&[u8], &str) -> Result<(), String>,
{
    if !cfg!(target_os = "windows") {
        emit(
            &tx,
            UpdaterEvent::Failed(
                "Las actualizaciones automáticas están disponibles solo para Windows x64.".to_string(),
            ),
        );
        return;
    }
    let client = match http_client() {
        Ok(client) => client,
        Err(message) => {
            emit(&tx, UpdaterEvent::Failed(message));
            return;
        }
    };
    let manifest_bytes = match fetch_limited(
        &client,
        &manifest_url,
        MAX_MANIFEST_BYTES,
        Duration::from_secs(20),
    ) {
        Ok(bytes) => bytes,
        Err(message) => {
            emit(&tx, UpdaterEvent::Failed(message));
            return;
        }
    };
    let signature_bytes = match fetch_limited(
        &client,
        &signature_url,
        MAX_SIGNATURE_BYTES,
        Duration::from_secs(15),
    ) {
        Ok(bytes) => bytes,
        Err(message) => {
            emit(&tx, UpdaterEvent::Failed(message));
            return;
        }
    };
    let signature_text = match std::str::from_utf8(&signature_bytes) {
        Ok(text) => text,
        Err(_) => {
            emit(
                &tx,
                UpdaterEvent::Failed("La firma de actualización no es válida.".to_string()),
            );
            return;
        }
    };
    if let Err(message) = verify_signature(&manifest_bytes, signature_text) {
        emit(&tx, UpdaterEvent::Failed(message));
        return;
    }
    let info = match manifest::newer_update(&manifest_bytes, CURRENT_VERSION) {
        Ok(Some(info)) => info,
        Ok(None) => {
            emit(
                &tx,
                UpdaterEvent::UpToDate {
                    checked_at: now_unix(),
                },
            );
            return;
        }
        Err(message) => {
            emit(&tx, UpdaterEvent::Failed(message));
            return;
        }
    };
    emit(&tx, UpdaterEvent::UpdateFound(info.clone()));
    let root = match root {
        Ok(root) => root,
        Err(message) => {
            emit(&tx, UpdaterEvent::Failed(message));
            return;
        }
    };
    let total = info.total_bytes();
    let staging = match install::staging_dir(&root, &info.version) {
        Ok(staging) => staging,
        Err(message) => {
            emit(&tx, UpdaterEvent::Failed(message));
            return;
        }
    };
    if let Err(error) = fs::create_dir_all(&staging) {
        emit(
            &tx,
            UpdaterEvent::Failed(format!(
                "No se pudo preparar la descarga de la actualización: {error}"
            )),
        );
        return;
    }
    let downloaded = match download_artifact(
        &client,
        &info.desktop,
        &staging.join(DESKTOP_FILE),
        0,
        total,
        &tx,
    ) {
        Ok(size) => size,
        Err(message) => {
            install::discard_staging(&staging);
            emit(&tx, UpdaterEvent::Failed(message));
            return;
        }
    };
    if let Err(message) = download_artifact(
        &client,
        &info.fleet_node,
        &staging.join(FLEET_FILE),
        downloaded,
        total,
        &tx,
    ) {
        install::discard_staging(&staging);
        emit(&tx, UpdaterEvent::Failed(message));
        return;
    }
    emit(
        &tx,
        UpdaterEvent::Ready(install::make_prepared(info, &root, &staging)),
    );
}

/// Start a manifest check + background download. Refuses to overlap another
/// check/download or replace an already prepared update.
pub(super) fn start_check(state: &mut State) {
    if state.updater.is_busy() || state.updater.prepared.is_some() {
        return;
    }
    state.updater.status = super::state::UpdaterStatus::Checking;
    state.updater.error = None;
    state.updater.downloaded = 0;
    state.updater.total = 0;
    let tx = state.updater.tx.clone();
    let root = install::install_root();
    let manifest_url = manifest::manifest_url();
    let signature_url = manifest::signature_url_for(&manifest_url);
    thread::spawn(move || run_check(tx, root, manifest_url, signature_url));
}

/// Drain updater events into state. Returns true when state changed so the
/// poll hook redraws. While a check or download is in flight, the poll loop is
/// kept awake at ~120 ms to pick up worker events promptly.
pub(super) fn poll(state: &mut State, tx: &mut rune::Tx) -> bool {
    let events: Vec<UpdaterEvent> = {
        let mut events = Vec::new();
        while let Ok(event) = state.updater.rx.try_recv() {
            events.push(event);
        }
        events
    };
    let mut changed = false;
    for event in events {
        changed = true;
        match event {
            UpdaterEvent::UpdateFound(info) => {
                state.updater.total = info.total_bytes();
                state.updater.downloaded = 0;
                state.updater.error = None;
                state.updater.status = super::state::UpdaterStatus::Downloading;
                state.updater.available = Some(info);
            }
            UpdaterEvent::Progress { downloaded, total } => {
                state.updater.downloaded = downloaded;
                state.updater.total = total;
            }
            UpdaterEvent::Ready(prepared) => {
                let version = prepared.info.version.clone();
                state.updater.total = prepared.info.total_bytes();
                state.updater.downloaded = state.updater.total;
                state.updater.available = Some(prepared.info.clone());
                state.updater.prepared = Some(prepared);
                state.updater.status = super::state::UpdaterStatus::Ready;
                state.updater.error = None;
                state.updater.last_checked = Some(now_unix());
                state.update_available = true;
                crate::toasts::push(
                    state,
                    tx,
                    format!("Actualización v{version} lista"),
                    crate::toasts::ToastKind::Info,
                );
            }
            UpdaterEvent::UpToDate { checked_at } => {
                state.updater.status = super::state::UpdaterStatus::UpToDate;
                state.updater.available = None;
                state.updater.error = None;
                state.updater.downloaded = 0;
                state.updater.total = 0;
                state.updater.last_checked = Some(checked_at);
                if state.updater.prepared.is_none() {
                    state.update_available = false;
                }
            }
            UpdaterEvent::Failed(message) => {
                state.updater.status = super::state::UpdaterStatus::Error;
                state.updater.error = Some(message);
                state.updater.downloaded = 0;
                state.updater.last_checked = Some(now_unix());
            }
        }
    }
    if state.updater.is_busy() {
        tx.wake_after(Duration::from_millis(120));
    }
    changed
}

/// Periodic health: when automatic checks are on, check at launch and at most
/// every 6 hours. Errors also wait for the interval; the settings button
/// retries immediately.
pub(super) fn maybe_auto_check(state: &mut State) {
    if rune::is_headless() {
        return;
    }
    if !state.updater.auto_check || state.updater.is_busy() || state.updater.prepared.is_some() {
        return;
    }
    if !matches!(
        state.updater.status,
        super::state::UpdaterStatus::Idle
            | super::state::UpdaterStatus::UpToDate
            | super::state::UpdaterStatus::Error
    ) {
        return;
    }
    let stale = state
        .updater
        .last_checked
        .is_none_or(|checked| now_unix().saturating_sub(checked) >= 6 * 60 * 60);
    if stale {
        start_check(state);
    }
}

/// Called from interactive setup.
pub(super) fn startup(state: &mut State) {
    if state.updater.auto_check {
        start_check(state);
    }
}

/// Exposed for the settings button: starts immediately even when automatic
/// checks are disabled.
pub(super) fn check_now(state: &mut State) {
    start_check(state);
}
