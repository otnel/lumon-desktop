//! Shared application state and live event fan-out.

use fleet_protocol::tokens::unix_millis;
use fleet_protocol::types::FleetEvent;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::{broadcast, Notify, Semaphore};
use tokio::task::JoinError;

use crate::auth::IssuerKeys;
use crate::config::Config;
use crate::error::ApiError;
use crate::store::Store;

/// Bounded broadcast fan-out for committed admin live events.
#[derive(Clone)]
pub struct LiveHub {
    tx: broadcast::Sender<FleetEvent>,
}

impl LiveHub {
    /// Create a bounded hub. Capacity is bounded below by one.
    pub fn new(capacity: usize) -> Self {
        let (tx, _rx) = broadcast::channel(capacity.max(1));
        Self { tx }
    }

    /// Subscribe a live client. Must be called before taking a snapshot so no
    /// committed event between snapshot read and live loop is missed.
    pub fn subscribe(&self) -> broadcast::Receiver<FleetEvent> {
        self.tx.subscribe()
    }

    /// Publish a committed event. Returns the number of live receivers that
    /// accepted it; zero receivers is not an error.
    pub fn publish(&self, event: FleetEvent) -> usize {
        self.tx.send(event).unwrap_or(0)
    }

    /// Publish several events in order.
    pub fn publish_all(&self, events: Vec<FleetEvent>) {
        for event in events {
            let _ = self.publish(event);
        }
    }

    /// Number of currently subscribed live receivers.
    pub fn receiver_count(&self) -> usize {
        self.tx.receiver_count()
    }
}

/// Cloneable state handed to every Axum handler.
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub store: Arc<Store>,
    pub keys: Arc<IssuerKeys>,
    pub live: LiveHub,
    /// Bounded concurrent admin WebSocket connections.
    pub live_permits: Arc<Semaphore>,
    /// Graceful shutdown trigger used by the admin maintenance endpoint.
    pub shutdown: Arc<Notify>,
    pub started_at: Instant,
}

impl AppState {
    /// Build state, load/refresh issuer keys and initialize `node_config`.
    pub async fn new(config: Config, store: Store) -> Result<Self, ApiError> {
        config.validate().map_err(|e| {
            ApiError::internal(
                "invalid_configuration",
                format!("invalid configuration: {e}"),
            )
        })?;
        let keys = IssuerKeys::from_config(&config).await?;
        let now = unix_millis();
        store
            .initialize_node(&config.node_id, &config.agency_id, now)
            .map_err(|e| {
                ApiError::internal(
                    "storage_init_failed",
                    format!("could not initialize node storage: {e}"),
                )
            })?;
        let live = LiveHub::new(config.live_channel_capacity);
        let permits = Arc::new(Semaphore::new(config.max_live_connections.max(1)));
        Ok(Self {
            config: Arc::new(config),
            store: Arc::new(store),
            keys: Arc::new(keys),
            live,
            live_permits: permits,
            shutdown: Arc::new(Notify::new()),
            started_at: Instant::now(),
        })
    }

    /// Publish committed events to live dashboards.
    pub fn publish(&self, events: Vec<FleetEvent>) {
        self.live.publish_all(events);
    }

    /// Current courier policy derived from configuration.
    pub fn courier_policy(&self) -> fleet_protocol::types::CourierPolicy {
        fleet_protocol::types::CourierPolicy {
            location_interval_seconds: self.config.location_interval_seconds,
            max_batch_events: fleet_protocol::MAX_LOCATION_BATCH_EVENTS,
            max_batch_bytes: fleet_protocol::MAX_LOCATION_BATCH_BYTES,
            session_ttl_seconds: self.config.session_ttl_secs,
            location_scope: "active_shift_only".into(),
            location_retention_ttl_seconds: self.config.location_ttl_ms / 1000,
            foreground_only: true,
        }
    }
}

/// Run a blocking store closure on Tokio's blocking pool.
pub async fn blocking<F, T>(f: F) -> Result<T, ApiError>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    match tokio::task::spawn_blocking(f).await {
        Ok(value) => Ok(value),
        Err(JoinError { .. }) => Err(ApiError::internal(
            "storage_error",
            "the fleet node could not complete a storage operation",
        )
        .retryable()),
    }
}

/// Convenience: run a `StoreResult` closure on the blocking pool, mapping
/// domain failures to API errors.
pub async fn blocking_store<F, T>(f: F) -> Result<T, ApiError>
where
    F: FnOnce() -> Result<T, crate::store::StoreError> + Send + 'static,
    T: Send + 'static,
{
    blocking(f).await.and_then(|r| r.map_err(ApiError::from))
}
