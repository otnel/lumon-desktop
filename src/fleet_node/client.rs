//! Blocking REST and WebSocket workers for the Fleet Node admin API.

use std::sync::Once;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

use fleet_protocol::types::{
    AuditListResponse, Capabilities, CourierListResponse, IncidentListResponse,
    InviteListResponse, LiveDelta, LiveHeartbeat, LiveSnapshot, Metrics, StorageStatus,
};
use fleet_protocol::Problem;
use reqwest::blocking::Client;
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE};
use tungstenite::client::IntoClientRequest;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{ClientRequestBuilder, Message};

use super::config::{FleetConfig, WS_PATH};
use super::model::{FleetEvent, LiveFrame, RestBundle, parse_live_frame};

pub(super) fn install_tls() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

pub(super) fn http_client() -> Result<Client, String> {
    install_tls();
    Client::builder()
        .timeout(Duration::from_secs(15))
        .connect_timeout(Duration::from_secs(5))
        .build()
        .map_err(|_| "No se pudo iniciar el cliente HTTP del Fleet Node.".to_string())
}

fn problem_message(status: u16, body: &str) -> String {
    if let Ok(problem) = serde_json::from_str::<Problem>(body) {
        let detail = problem.detail.trim();
        if !detail.is_empty() {
            return detail.to_string();
        }
        return problem.title;
    }
    match status {
        401 => "Token de administración rechazado por el Fleet Node.".to_string(),
        403 => "Acceso denegado por el Fleet Node.".to_string(),
        404 => "Ruta del Fleet Node no encontrada.".to_string(),
        429 => "El Fleet Node limitó las solicitudes; intenta más tarde.".to_string(),
        500..=599 => "El Fleet Node respondió con un error interno.".to_string(),
        _ => format!("El Fleet Node respondió HTTP {status}."),
    }
}

pub(super) fn get_json<T: serde::de::DeserializeOwned>(
    client: &Client,
    config: &FleetConfig,
    path: &str,
) -> Result<T, String> {
    let response = client
        .get(format!("{}{}", config.base_url, path))
        .header(AUTHORIZATION, config.bearer())
        .header(ACCEPT, "application/json")
        .send()
        .map_err(|_| "No se pudo conectar con el Fleet Node.".to_string())?;
    let status = response.status().as_u16();
    let body = response
        .text()
        .map_err(|_| "No se pudo leer la respuesta del Fleet Node.".to_string())?;
    if !(200..300).contains(&status) {
        return Err(problem_message(status, &body));
    }
    serde_json::from_str(&body).map_err(|_| "Respuesta inválida del Fleet Node.".to_string())
}

pub(super) fn send_json<T: serde::de::DeserializeOwned>(
    client: &Client,
    config: &FleetConfig,
    method: reqwest::Method,
    path: &str,
    body: &impl serde::Serialize,
) -> Result<T, String> {
    let payload = serde_json::to_string(body)
        .map_err(|_| "No se pudo preparar la solicitud al Fleet Node.".to_string())?;
    let response = client
        .request(method, format!("{}{}", config.base_url, path))
        .header(AUTHORIZATION, config.bearer())
        .header(ACCEPT, "application/json")
        .header(CONTENT_TYPE, "application/json")
        .body(payload)
        .send()
        .map_err(|_| "No se pudo conectar con el Fleet Node.".to_string())?;
    let status = response.status().as_u16();
    let body = response
        .text()
        .map_err(|_| "No se pudo leer la respuesta del Fleet Node.".to_string())?;
    if !(200..300).contains(&status) {
        return Err(problem_message(status, &body));
    }
    serde_json::from_str(&body).map_err(|_| "Respuesta inválida del Fleet Node.".to_string())
}

fn fetch_audit_all(
    client: &Client,
    config: &FleetConfig,
) -> Result<AuditListResponse, String> {
    const PAGE: usize = 500;
    const MAX_EVENTS: usize = 10_000;
    let mut events = Vec::new();
    let mut after = 0i64;
    let mut server_time = 0i64;
    for _ in 0..32 {
        let path = format!("/fleet/v1/admin/audit?after={after}&limit={PAGE}");
        let page = get_json::<AuditListResponse>(client, config, &path)?;
        server_time = page.server_time;
        let next = page
            .next_cursor
            .as_deref()
            .and_then(|cursor| cursor.parse::<i64>().ok())
            .or_else(|| page.events.last().map(|event| event.id));
        events.extend(page.events);
        if next.is_none_or(|cursor| cursor <= after) {
            break;
        }
        after = next.unwrap_or(after);
    }
    if events.len() > MAX_EVENTS {
        events.drain(0..events.len() - MAX_EVENTS);
    }
    Ok(AuditListResponse {
        events,
        next_cursor: None,
        server_time,
    })
}

pub(super) fn fetch_all(config: &FleetConfig) -> Result<RestBundle, String> {
    let client = http_client()?;
    let capabilities = get_json::<Capabilities>(&client, config, "/fleet/v1/capabilities").ok();
    let couriers = get_json::<CourierListResponse>(&client, config, "/fleet/v1/admin/couriers")?;
    let metrics = get_json::<Metrics>(&client, config, "/fleet/v1/admin/metrics")?;
    let incidents =
        get_json::<IncidentListResponse>(&client, config, "/fleet/v1/admin/incidents?limit=200")?;
    let invites = get_json::<InviteListResponse>(&client, config, "/fleet/v1/admin/invites")?;
    let audit = fetch_audit_all(&client, config)?;
    let storage = get_json::<StorageStatus>(&client, config, "/fleet/v1/admin/storage").ok();
    Ok(RestBundle {
        capabilities,
        couriers,
        metrics,
        incidents,
        invites,
        audit,
        storage,
    })
}

pub(super) fn spawn_rest_fetch(config: FleetConfig, tx: Sender<FleetEvent>, revision: u64) {
    thread::spawn(move || match fetch_all(&config) {
        Ok(bundle) => {
            let _ = tx.send(FleetEvent::RestLoaded(Box::new(bundle), revision));
        }
        Err(message) => {
            let _ = tx.send(FleetEvent::RestError(message));
        }
    });
}

fn ws_error_text(err: tungstenite::Error) -> String {
    match err {
        tungstenite::Error::Http(response) => match response.status().as_u16() {
            401 => "Token de administración rechazado por el Fleet Node.".to_string(),
            403 => "Origen rechazado por el Fleet Node.".to_string(),
            404 => "Ruta WebSocket no encontrada en el Fleet Node.".to_string(),
            429 => "El Fleet Node alcanzó el límite de conexiones en vivo.".to_string(),
            code => format!("El Fleet Node rechazó el WebSocket con HTTP {code}."),
        },
        tungstenite::Error::Url(_) => "URL del WebSocket del Fleet Node inválida.".to_string(),
        tungstenite::Error::Io(_) => "No se pudo conectar con el Fleet Node.".to_string(),
        tungstenite::Error::Tls(_) => {
            "No se pudo establecer TLS con el Fleet Node.".to_string()
        }
        tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed => {
            "Conexión con el Fleet Node cerrada.".to_string()
        }
        _ => "Conexión con el Fleet Node interrumpida.".to_string(),
    }
}

fn set_ws_timeout(socket: &mut tungstenite::WebSocket<MaybeTlsStream<std::net::TcpStream>>) {
    match socket.get_ref() {
        MaybeTlsStream::Plain(stream) => {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
        }
        MaybeTlsStream::Rustls(stream) => {
            let _ = stream.sock.set_read_timeout(Some(Duration::from_millis(800)));
        }
        _ => {}
    }
}

/// Returns `(got_snapshot, error_message)`.
fn run_ws_session(config: &FleetConfig, tx: &Sender<FleetEvent>) -> (bool, String) {
    install_tls();
    let uri: tungstenite::http::Uri = match config.ws_url.parse() {
        Ok(uri) => uri,
        Err(_) => return (false, "URL del WebSocket del Fleet Node inválida.".to_string()),
    };
    // Credentials travel only in the Authorization header, never in the URL.
    let request = ClientRequestBuilder::new(uri)
        .with_header("Authorization", config.bearer())
        .into_client_request();
    let request = match request {
        Ok(request) => request,
        Err(_) => return (false, "No se pudo preparar el WebSocket del Fleet Node.".to_string()),
    };
    let (mut socket, _) = match tungstenite::connect(request) {
        Ok(pair) => pair,
        Err(err) => return (false, ws_error_text(err)),
    };
    set_ws_timeout(&mut socket);
    let mut got_snapshot = false;
    let mut last_ping = std::time::Instant::now();
    loop {
        match socket.read() {
            Ok(Message::Text(text)) => match parse_live_frame(text.as_str()) {
                Ok(LiveFrame::Snapshot(snapshot)) => {
                    got_snapshot = true;
                    if tx
                        .send(FleetEvent::WsSnapshot(Box::new(snapshot)))
                        .is_err()
                    {
                        return (got_snapshot, "La interfaz cerró la conexión.".to_string());
                    }
                }
                Ok(LiveFrame::Delta(delta)) => {
                    if tx.send(FleetEvent::WsDelta(Box::new(delta))).is_err() {
                        return (got_snapshot, "La interfaz cerró la conexión.".to_string());
                    }
                }
                Ok(LiveFrame::Heartbeat(heartbeat)) => {
                    let _ = tx.send(FleetEvent::WsHeartbeat {
                        cursor: heartbeat.cursor,
                        server_time: heartbeat.server_time,
                    });
                }
                Ok(LiveFrame::Pong) | Ok(LiveFrame::Ignore) => {}
                Ok(LiveFrame::Problem(message)) => return (got_snapshot, message),
                Err(message) => return (got_snapshot, message),
            },
            Ok(Message::Ping(payload)) => {
                if socket.send(Message::Pong(payload)).is_err() {
                    return (got_snapshot, "Conexión con el Fleet Node cerrada.".to_string());
                }
                let _ = socket.flush();
            }
            Ok(Message::Pong(_)) | Ok(Message::Frame(_)) => {}
            Ok(Message::Close(frame)) => {
                let message = match frame {
                    Some(frame) if frame.code == tungstenite::protocol::frame::coding::CloseCode::Again => {
                        "El Fleet Node pidió reconectar (consumidor lento).".to_string()
                    }
                    Some(_) => "El Fleet Node cerró la conexión en vivo.".to_string(),
                    None => "El Fleet Node cerró la conexión en vivo.".to_string(),
                };
                return (got_snapshot, message);
            }
            Ok(Message::Binary(_)) => {
                return (
                    got_snapshot,
                    "El Fleet Node envió un fotograma binario no admitido.".to_string(),
                );
            }
            Err(tungstenite::Error::Io(err))
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                if last_ping.elapsed() >= Duration::from_secs(25) {
                    last_ping = std::time::Instant::now();
                    if socket
                        .send(Message::Text("{\"type\":\"ping\"}".into()))
                        .is_err()
                    {
                        return (got_snapshot, "Conexión con el Fleet Node cerrada.".to_string());
                    }
                    let _ = socket.flush();
                }
            }
            Err(err) => return (got_snapshot, ws_error_text(err)),
        }
    }
}

pub(super) fn spawn_ws_worker(config: FleetConfig, tx: Sender<FleetEvent>) {
    thread::spawn(move || {
        let mut backoff_secs = 1u64;
        loop {
            let (got_snapshot, message) = run_ws_session(&config, &tx);
            if tx.send(FleetEvent::WsDisconnected(message)).is_err() {
                return;
            }
            backoff_secs = if got_snapshot {
                1
            } else {
                (backoff_secs * 2).min(15)
            };
            thread::sleep(Duration::from_secs(backoff_secs));
        }
    });
}
