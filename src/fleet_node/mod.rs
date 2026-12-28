//! Fleet Node client bridge for the Courier admin profile.
//!
//! When `LUMON_FLEET_NODE_URL` and `LUMON_FLEET_ADMIN_TOKEN` are both present,
//! the desktop talks to a self-hosted LUMON Fleet Node: REST admin endpoints
//! for the roster, metrics, incidents, invites and audit, plus the
//! `/fleet/v1/admin/live` WebSocket for snapshots and deltas. The admin token
//! travels only in the HTTP/WebSocket `Authorization` header (never in a URL),
//! lives only in memory and is never persisted or logged.
//!
//! All network work runs on worker threads; the UI thread drains results in
//! [`poll`]. When the env vars are absent the app stays in the local fallback
//! mode and reports "Sin servicio" / "Solo datos locales".

mod actions;
mod client;
mod config;
mod managed;
mod model;
mod security;

pub use actions::{
    create_incident, create_invite, delete_courier, delete_invite, patch_incident, poll,
    request_refresh, request_retention, revoke_courier, revoke_invite, startup,
    sync_fleet_identity,
};
pub use config::{FleetConfig, FUTURE_SKEW_MS, LAST_KNOWN_AFTER_MS, STALE_AFTER_MS};
pub use managed::activate_local;
pub use security::{
    disable_protection, enable_protection, protection_view, retry_key_missing,
    retry_security_action, start_fresh_after_key_loss, ProtectionView,
};
pub use model::{
    ActionKind, CourierFix, CreatedInvite, FleetEvent, FleetState, FleetStatus, LastKnown,
    LiveFrame, RestBundle, courier_fix, courier_label, courier_last_known,
    courier_metrics_summary, courier_shared_contact_lines, courier_shared_summary,
    format_node_timestamp, node_category_label, node_incident_filter_matches,
    node_incident_status_label, node_invite_status, node_invite_status_label, node_severity,
    node_time_secs, parse_live_frame, qr_runs, relative_age_label, short_id, unix_ms, validate_qr,
};

#[cfg(test)]
mod tests;
