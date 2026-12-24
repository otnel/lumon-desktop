//! Admin WebSocket `/fleet/v1/admin/live`.
//!
//! Handshake authentication uses the `Authorization: Bearer` header only;
//! tokens in the URL are rejected. When the handshake carries an `Origin`
//! header it must be same-origin with `Host` or listed in
//! `FLEET_ALLOWED_ORIGINS`. After upgrade the server sends a full snapshot and
//! then live deltas plus heartbeats. Fan-out uses a bounded broadcast channel;
//! a client that falls behind is disconnected and must reconnect/resnapshot.

use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use fleet_protocol::tokens::unix_millis;
use fleet_protocol::types::{FleetEvent, LiveDelta, LiveHeartbeat, LivePong, LiveSnapshot};
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::sync::{broadcast, OwnedSemaphorePermit};
use tokio::time::MissedTickBehavior;

use crate::auth::{require_admin, validate_origin};
use crate::error::{with_request_id, ApiError, RequestId};
use crate::state::{blocking, AppState};

fn error_response(req: &RequestId, err: ApiError, instance: &str) -> Response {
    with_request_id(err.into_problem_response(&req.0, Some(instance)), req)
}

/// Reject JWT/session/admin credentials passed as query parameters. The admin
/// WebSocket authenticates at handshake via the Authorization header only.
fn reject_tokens_in_query(uri: &Uri) -> Result<(), ApiError> {
    if let Some(query) = uri.query() {
        for pair in query.split('&') {
            let name = pair.split('=').next().unwrap_or("").to_ascii_lowercase();
            if matches!(
                name.as_str(),
                "token" | "access_token" | "authorization" | "admin_token" | "bearer"
            ) {
                return Err(ApiError::bad_request(
                    "token_in_url_not_allowed",
                    "credentials must be sent in the Authorization header, never in the URL",
                ));
            }
        }
    }
    Ok(())
}

/// WebSocket upgrade handler. Authentication and Origin validation happen
/// before the protocol switch.
pub async fn admin_live(
    State(state): State<AppState>,
    req_id: RequestId,
    headers: HeaderMap,
    uri: Uri,
    ws: WebSocketUpgrade,
) -> Response {
    if let Err(err) = reject_tokens_in_query(&uri) {
        return error_response(&req_id, err, "/fleet/v1/admin/live");
    }
    if let Err(err) = require_admin(&state.config, &headers) {
        return error_response(&req_id, err, "/fleet/v1/admin/live");
    }
    if let Err(err) = validate_origin(&state.config, &headers) {
        return error_response(&req_id, err, "/fleet/v1/admin/live");
    }
    let permit = match state.live_permits.clone().try_acquire_owned() {
        Ok(permit) => permit,
        Err(_) => {
            let err = ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "too_many_live_connections",
                "live dashboard connection limit reached; retry later",
            )
            .retryable();
            let mut response = error_response(&req_id, err, "/fleet/v1/admin/live");
            response
                .headers_mut()
                .insert("retry-after", axum::http::HeaderValue::from_static("5"));
            return response;
        }
    };
    // Subscribe before snapshot creation so committed events cannot slip
    // between the snapshot read and the live loop.
    let receiver = state.live.subscribe();
    let snapshot_state = state.clone();
    ws.on_upgrade(move |socket| handle_socket(socket, snapshot_state, receiver, permit))
        .into_response()
}

async fn send_json(
    sink: &mut futures_util::stream::SplitSink<WebSocket, Message>,
    value: &impl serde::Serialize,
) -> bool {
    match serde_json::to_string(value) {
        Ok(text) => sink.send(Message::Text(text.into())).await.is_ok(),
        Err(_) => false,
    }
}

async fn handle_socket(
    socket: WebSocket,
    state: AppState,
    mut receiver: broadcast::Receiver<FleetEvent>,
    _permit: OwnedSemaphorePermit,
) {
    let (mut sink, mut stream) = socket.split();
    let now = unix_millis();
    let store = state.store.clone();
    let snapshot_result = blocking(move || store.snapshot(now)).await;
    let snapshot: LiveSnapshot = match snapshot_result {
        Ok(Ok(outcome)) => outcome.snapshot,
        Ok(Err(err)) => {
            let api = ApiError::from(err);
            let problem = fleet_protocol::Problem::new(
                api.status.as_u16(),
                api.code,
                "Snapshot unavailable",
                api.detail,
                "",
                api.retryable,
            );
            let _ = send_json(&mut sink, &problem).await;
            let _ = sink.send(Message::Close(None)).await;
            return;
        }
        Err(err) => {
            let problem = fleet_protocol::Problem::new(
                err.status.as_u16(),
                err.code,
                "Snapshot unavailable",
                err.detail,
                "",
                err.retryable,
            );
            let _ = send_json(&mut sink, &problem).await;
            let _ = sink.send(Message::Close(None)).await;
            return;
        }
    };
    let snapshot_cursor = snapshot.cursor;
    let mut last_cursor = snapshot_cursor;
    if !send_json(&mut sink, &snapshot).await {
        return;
    }

    let heartbeat_secs = state.config.heartbeat_secs.max(1);
    let mut heartbeat = tokio::time::interval(Duration::from_secs(heartbeat_secs));
    heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);
    heartbeat.tick().await; // consume the immediate first tick

    loop {
        tokio::select! {
            biased;
            incoming = stream.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        let is_ping = serde_json::from_str::<serde_json::Value>(text.as_str())
                            .ok()
                            .and_then(|v| v.get("type").and_then(|t| t.as_str()).map(|t| t == "ping"))
                            .unwrap_or(false);
                        if is_ping {
                            let pong = LivePong {
                                frame_type: "pong".into(),
                                cursor: last_cursor,
                                server_time: unix_millis(),
                            };
                            if !send_json(&mut sink, &pong).await {
                                break;
                            }
                        }
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        if sink.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Pong(_))) => {}
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(Message::Binary(_))) => {
                        let _ = sink
                            .send(Message::Close(Some(CloseFrame {
                                code: 1003, // unsupported data
                                reason: "text frames only".into(),
                            })))
                            .await;
                        break;
                    }
                    Some(Err(_)) => break,
                }
            }
            event = receiver.recv() => {
                match event {
                    Ok(event) => {
                        last_cursor = last_cursor.max(event.id);
                        if event.id <= snapshot_cursor {
                            continue;
                        }
                        let delta = LiveDelta {
                            frame_type: "delta".into(),
                            cursor: event.id,
                            event,
                            server_time: unix_millis(),
                        };
                        if !send_json(&mut sink, &delta).await {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(skipped)) => {
                        // Slow consumer: drop it; the client reconnects and
                        // receives a fresh snapshot. Never buffer unboundedly.
                        let _ = sink
                            .send(Message::Close(Some(CloseFrame {
                                code: 1013, // try again later: slow consumer
                                reason: format!("slow consumer; {} events skipped", skipped).into(),
                            })))
                            .await;
                        break;
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            _ = heartbeat.tick() => {
                let store = state.store.clone();
                let cursor = match blocking(move || store.latest_event_cursor()).await {
                    Ok(Ok(cursor)) => cursor,
                    _ => last_cursor,
                };
                last_cursor = last_cursor.max(cursor);
                let frame = LiveHeartbeat {
                    frame_type: "heartbeat".into(),
                    cursor: last_cursor,
                    server_time: unix_millis(),
                };
                if !send_json(&mut sink, &frame).await {
                    break;
                }
            }
        }
    }
}
