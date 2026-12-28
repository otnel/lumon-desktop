//! Axum router, listener bootstrap and graceful shutdown.

use axum::middleware;
use axum::routing::{delete, get, patch, post, put};
use axum::Router;
use fleet_protocol::tokens::unix_millis;
use fleet_transport::TransportProvider;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;

use crate::config::Config;
use crate::error::request_id_middleware;
use crate::handlers::{admin, courier, health, method_not_allowed, not_found, public};
use crate::live;
use crate::state::AppState;
use crate::store::Store;

/// Build the complete `/fleet/v1` + `/healthz` router.
pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(health))
        .route("/fleet/v1/capabilities", get(public::capabilities))
        .route("/fleet/v1/join", post(courier::join))
        .route("/fleet/v1/session", post(courier::create_session))
        .route("/fleet/v1/shifts", post(courier::start_shift))
        .route("/fleet/v1/shifts/{id}/end", post(courier::end_shift))
        .route("/fleet/v1/locations/batch", post(courier::locations_batch))
        .route(
            "/fleet/v1/incidents",
            post(courier::create_incident).get(courier::list_my_incidents),
        )
        .route("/fleet/v1/me", get(courier::me))
        .route("/fleet/v1/me/profile", put(courier::update_profile))
        .route("/fleet/v1/admin/profile", put(admin::set_profile))
        .route(
            "/fleet/v1/admin/invites",
            post(admin::create_invite).get(admin::list_invites),
        )
        .route(
            "/fleet/v1/admin/invites/{id}/revoke",
            post(admin::revoke_invite),
        )
        .route(
            "/fleet/v1/admin/invites/{id}/delete",
            post(admin::delete_invite),
        )
        .route("/fleet/v1/admin/invites/{id}", delete(admin::revoke_invite))
        .route("/fleet/v1/admin/couriers", get(admin::list_couriers))
        .route(
            "/fleet/v1/admin/couriers/{id}/trail",
            get(admin::courier_trail),
        )
        .route(
            "/fleet/v1/admin/couriers/{id}/revoke",
            post(admin::revoke_courier),
        )
        .route(
            "/fleet/v1/admin/couriers/{id}/delete",
            post(admin::delete_courier),
        )
        .route(
            "/fleet/v1/admin/couriers/{id}",
            patch(admin::patch_courier).delete(admin::revoke_courier),
        )
        .route("/fleet/v1/admin/metrics", get(admin::metrics))
        .route(
            "/fleet/v1/admin/incidents",
            get(admin::list_incidents).post(admin::create_incident),
        )
        .route(
            "/fleet/v1/admin/incidents/{id}",
            patch(admin::patch_incident),
        )
        .route("/fleet/v1/admin/audit", get(admin::audit))
        .route("/fleet/v1/admin/events", get(admin::events))
        .route(
            "/fleet/v1/admin/retention/apply",
            post(admin::retention_apply),
        )
        .route("/fleet/v1/admin/storage", get(admin::storage))
        .route("/fleet/v1/admin/shutdown", post(admin::shutdown))
        .route("/fleet/v1/admin/live", get(live::admin_live))
        .layer(middleware::from_fn(request_id_middleware))
        .layer(TraceLayer::new_for_http())
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .with_state(state)
}

/// Open storage, build state and serve until shutdown.
pub async fn run(mut config: Config) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    config.validate()?;
    // Resolve the key and open/migrate storage before binding or starting any
    // transport, so a missing/wrong key or failed migration never exposes a
    // half-started node.
    let db_key = config.resolve_db_key()?;
    let store = Store::open_with_key(&config.db_path, db_key.as_ref())?;
    if !store.is_encrypted() {
        tracing::warn!(
            "Fleet Node database is not encrypted; set FLEET_DB_KEY_FILE or FLEET_DB_KEY to enable SQLCipher"
        );
    }
    let listener = TcpListener::bind(&config.bind_addr).await?;
    let local_addr = listener.local_addr()?;
    let transport: Option<std::sync::Arc<dyn fleet_transport::TransportProvider>> =
        if config.transport_provider == "opentunnel" {
            let target = local_target(&config.bind_addr, local_addr.port());
            let provider = fleet_transport::OpenTunnelTransport::new(
                config.opentunnel_profile.clone(),
                config.opentunnel_route.clone(),
                target,
                config.opentunnel_proxy_protocol,
            )?;
            let status = provider.start().await?;
            if let Some(endpoint) = &status.endpoint {
                config.public_url = Some(endpoint.clone());
            }
            tracing::info!(
                provider = provider.name(),
                endpoint = ?status.endpoint,
                "Fleet transport attached"
            );
            Some(std::sync::Arc::new(provider))
        } else {
            let provider =
                fleet_transport::DirectTransport::new(config.public_url.clone());
            let _ = provider.start().await?;
            Some(std::sync::Arc::new(provider))
        };
    let state = AppState::new(config, store).await?;
    let shutdown = state.shutdown.clone();
    spawn_origin_report(&state);
    spawn_core_relay(&state);
    tracing::info!(
        address = %local_addr,
        node_id = %state.config.node_id,
        agency_id = %state.config.agency_id,
        "LUMON Fleet Node listening"
    );
    axum::serve(listener, build_router(state))
        .with_graceful_shutdown(async move {
            tokio::select! {
                _ = shutdown_signal() => {}
                _ = shutdown.notified() => {
                    tracing::info!("shutdown requested by admin");
                }
            }
        })
        .await?;
    if let Some(transport) = transport {
        let _ = transport.stop().await;
    }
    Ok(())
}

/// Publish the node's current public origin to LUMON Core so already-linked
/// couriers can rediscover it if the tunnel hostname ever changes. Uses the
/// existing per-node bearer token; retries briefly without blocking startup.
fn spawn_origin_report(state: &AppState) {
    let (Some(base_url), Some(token), Some(origin)) = (
        state.config.core_url.clone(),
        state.config.core_token.clone(),
        state.config.public_url.clone(),
    ) else {
        return;
    };
    let endpoint = format!("{}/fleet/v1/nodes/origin", base_url.trim_end_matches('/'));
    tokio::spawn(async move {
        let client = match reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
        {
            Ok(client) => client,
            Err(_) => return,
        };
        for attempt in 0..12u8 {
            let response = client
                .post(&endpoint)
                .bearer_auth(&token)
                .json(&json!({ "origin": origin }))
                .send()
                .await;
            if response.is_ok_and(|res| res.status().is_success()) {
                return;
            }
            if attempt < 11 {
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
        tracing::warn!("could not publish Fleet Node origin to LUMON");
    });
}

/// Replicate report outbox rows to LUMON Core when both URL and node token are
/// configured. Reports only; raw GPS samples and the 10-minute trail stay local.
fn spawn_core_relay(state: &AppState) {
    let (Some(base_url), Some(token)) = (
        state.config.core_url.clone(),
        state.config.core_token.clone(),
    ) else {
        return;
    };
    let store = state.store.clone();
    let endpoint = format!("{}/fleet/v1/ingest", base_url.trim_end_matches('/'));
    tokio::spawn(async move {
        let client = match reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
        {
            Ok(client) => client,
            Err(_) => return,
        };
        let mut ticker = tokio::time::interval(Duration::from_secs(5));
        let mut last_metrics_ms = 0i64;
        loop {
            ticker.tick().await;
            let now = unix_millis();
            if now.saturating_sub(last_metrics_ms) >= 60_000 {
                last_metrics_ms = now;
                let store_for_metrics = store.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    store_for_metrics.enqueue_metrics_snapshot(now)
                })
                .await;
            }
            let store_for_read = store.clone();
            let rows = match tokio::task::spawn_blocking(move || {
                store_for_read.due_outbox(now, 50)
            })
            .await
            {
                Ok(Ok(rows)) => rows,
                _ => continue,
            };
            if rows.is_empty() {
                continue;
            }
            let events: Vec<Value> = rows
                .iter()
                .map(|row| {
                    json!({
                        "id": format!("outbox-{}", row.id),
                        "type": row.kind,
                        "payload": row.payload,
                        "occurredAt": row.created_at,
                    })
                })
                .collect();
            let response = client
                .post(&endpoint)
                .bearer_auth(&token)
                .json(&json!({ "events": events }))
                .send()
                .await;
            let accepted = matches!(response, Ok(ref resp) if resp.status().is_success());
            if accepted {
                let ids: Vec<i64> = rows.iter().map(|row| row.id).collect();
                let store_for_ack = store.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    store_for_ack.acknowledge_outbox(&ids)
                })
                .await;
            } else {
                let retries: Vec<(i64, i64)> = rows
                    .iter()
                    .map(|row| (row.id, row.attempts))
                    .collect();
                let store_for_retry = store.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    store_for_retry.retry_outbox(&retries, unix_millis())
                })
                .await;
            }
        }
    });
}

fn local_target(bind_addr: &str, port: u16) -> String {
    let host = bind_addr
        .rsplit_once(':')
        .map(|(host, _)| host)
        .unwrap_or(bind_addr);
    let host = match host {
        "" | "0.0.0.0" => "127.0.0.1",
        "[::]" | "::" => "[::1]",
        other => other,
    };
    format!("{host}:{port}")
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutdown signal received");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::KeySource;
    use axum::extract::State as AxumState;
    use axum::http::StatusCode;
    use axum::routing::post;
    use axum::{Json, Router};
    use fleet_protocol::test_keys::EphemeralP256Key;
    use serde_json::{json, Value};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    type MockCore = (Arc<Mutex<Vec<Value>>>, Arc<AtomicUsize>);

    async fn mock_ingest(
        AxumState((captured, attempts)): AxumState<MockCore>,
        Json(body): Json<Value>,
    ) -> (StatusCode, Json<Value>) {
        captured.lock().unwrap().push(body);
        let attempt = attempts.fetch_add(1, Ordering::SeqCst);
        if attempt == 0 {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "core unavailable" })),
            )
        } else {
            (StatusCode::OK, Json(json!({ "accepted": true })))
        }
    }

    #[tokio::test]
    async fn core_5xx_retries_same_outbox_event_ids_until_acknowledged() {
        let issuer = EphemeralP256Key::generate(Some("issuer-test-1"));
        let captured: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
        let attempts = Arc::new(AtomicUsize::new(0));
        let app = Router::new()
            .route("/fleet/v1/ingest", post(mock_ingest))
            .with_state((captured.clone(), attempts.clone()));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let core_addr = listener.local_addr().unwrap();
        let mock_server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let mut config = Config::local(
            "agency-1",
            "node-1",
            "https://identity.test",
            KeySource::Static(issuer.public_jwks_json()),
        );
        config.db_path = ":memory:".into();
        config.admin_token = Some("admin-token".into());
        config.core_url = Some(format!("http://{core_addr}"));
        config.core_token = Some("core-token".into());
        let state = AppState::new(config, Store::open_in_memory().unwrap())
            .await
            .unwrap();
        let now = fleet_protocol::unix_millis();
        state.store.enqueue_metrics_snapshot(now).unwrap();
        state.store.enqueue_metrics_snapshot(now + 1).unwrap();
        let initial_pending = state.store.metrics(now).unwrap().outbox_pending;
        assert_eq!(initial_pending, 2);

        spawn_core_relay(&state);

        // First relay tick receives the 5xx from Core. The rows must stay in
        // the outbox with the same stable report ids and a retry scheduled.
        let deadline = Instant::now() + Duration::from_secs(4);
        while captured.lock().unwrap().is_empty() {
            assert!(Instant::now() < deadline, "Core never received the first batch");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let first_body = captured.lock().unwrap()[0].clone();
        let first_events = first_body["events"].as_array().unwrap().clone();
        assert!(!first_events.is_empty());
        let first_ids: Vec<String> = first_events
            .iter()
            .map(|event| event["id"].as_str().unwrap().to_string())
            .collect();
        let pending_after_5xx = state
            .store
            .metrics(fleet_protocol::unix_millis())
            .unwrap()
            .outbox_pending;
        assert!(
            pending_after_5xx >= first_events.len() as i64,
            "5xx must not acknowledge or lose outbox rows"
        );

        // The relay retries on its next 5s tick; Core now accepts with 200 and
        // the same event ids are delivered exactly as before (at-least-once,
        // stable ids for Core dedupe), then removed from the outbox.
        let deadline = Instant::now() + Duration::from_secs(10);
        while captured.lock().unwrap().len() < 2 {
            assert!(Instant::now() < deadline, "Core never received the retry");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let bodies = captured.lock().unwrap().clone();
        let retry_events = bodies[1]["events"].as_array().unwrap();
        let retry_ids: Vec<String> = retry_events
            .iter()
            .map(|event| event["id"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            retry_ids, first_ids,
            "retry must replay the same stable outbox ids"
        );
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let pending = state
                .store
                .metrics(fleet_protocol::unix_millis())
                .unwrap()
                .outbox_pending;
            if pending == 0 {
                break;
            }
            assert!(Instant::now() < deadline, "acknowledged outbox rows were not removed");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        mock_server.abort();
    }
}
