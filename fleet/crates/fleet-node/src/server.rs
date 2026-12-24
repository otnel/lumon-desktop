//! Axum router, listener bootstrap and graceful shutdown.

use axum::middleware;
use axum::routing::{delete, get, patch, post};
use axum::Router;
use fleet_transport::TransportProvider;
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
        .route(
            "/fleet/v1/admin/invites",
            post(admin::create_invite).get(admin::list_invites),
        )
        .route(
            "/fleet/v1/admin/invites/{id}/revoke",
            post(admin::revoke_invite),
        )
        .route("/fleet/v1/admin/invites/{id}", delete(admin::revoke_invite))
        .route("/fleet/v1/admin/couriers", get(admin::list_couriers))
        .route(
            "/fleet/v1/admin/couriers/{id}/revoke",
            post(admin::revoke_courier),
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
    let store = Store::open(&config.db_path)?;
    let state = AppState::new(config, store).await?;
    tracing::info!(
        address = %local_addr,
        node_id = %state.config.node_id,
        agency_id = %state.config.agency_id,
        "LUMON Fleet Node listening"
    );
    axum::serve(listener, build_router(state))
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    if let Some(transport) = transport {
        let _ = transport.stop().await;
    }
    Ok(())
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
