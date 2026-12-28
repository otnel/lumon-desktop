//! JSON DTOs for the `/fleet/v1` HTTP API, admin API and live WebSocket.
//!
//! All JSON uses camelCase. JWT timestamps are Unix seconds; operational
//! events use Unix epoch milliseconds. Server timestamps (`serverTime`,
//! `receivedAt`) are kept distinct from sensor timestamps (`observedAt`).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Allowed incident severities.
pub const SEVERITIES: [&str; 4] = ["low", "medium", "high", "critical"];
/// Allowed incident workflow statuses.
pub const INCIDENT_STATUSES: [&str; 5] = [
    "open",
    "acknowledged",
    "in_progress",
    "resolved",
    "dismissed",
];

/// Whether `value` is a supported severity string.
pub fn is_valid_severity(value: &str) -> bool {
    SEVERITIES.contains(&value)
}

/// Whether `value` is a supported incident status string.
pub fn is_valid_incident_status(value: &str) -> bool {
    INCIDENT_STATUSES.contains(&value)
}

/// Minimal health response.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
    pub server_time: i64,
}

/// Admin-only storage status (never includes keys, paths or file names).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StorageStatus {
    pub encrypted: bool,
}

/// Admin-only acknowledgement for a graceful shutdown request.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShutdownResponse {
    pub shutting_down: bool,
}

/// Public capability limits.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CapabilitiesLimits {
    pub location_batch_events: usize,
    pub location_batch_bytes: usize,
    pub invite_ttl_seconds: i64,
    pub session_ttl_seconds: i64,
    pub clock_skew_seconds: i64,
    pub dpop_replay_ttl_seconds: i64,
    pub max_accuracy_meters: f64,
    pub location_interval_seconds: u32,
    pub max_live_connections: usize,
}

/// Public authentication algorithm descriptor.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CapabilitiesAuth {
    pub credential_alg: String,
    pub credential_typ: String,
    pub dpop_alg: String,
    pub dpop_typ: String,
    pub dpop_header: String,
    pub authorization_scheme: String,
    pub admin_scheme: String,
}

/// Public feature switches.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CapabilitiesFeatures {
    pub join: bool,
    pub session: bool,
    pub shifts: bool,
    pub locations: bool,
    pub incidents: bool,
    pub admin_http: bool,
    pub admin_live: bool,
    pub qr: bool,
}

/// Public identity & place of a fleet, published in capabilities and written
/// by the fleet operator through the admin API.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FleetProfile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agency_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operator_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

impl FleetProfile {
    /// True when every field is absent or blank.
    pub fn is_empty(&self) -> bool {
        [&self.agency_name, &self.node_name, &self.operator_name, &self.location]
            .into_iter()
            .all(|value| value.as_deref().map(str::trim).unwrap_or("").is_empty())
    }
}

/// `PUT /fleet/v1/admin/profile` response.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FleetProfileResponse {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fleet: Option<FleetProfile>,
    pub server_time: i64,
}

/// Operational numbers the courier chose to share alongside their profile.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SharedMetrics {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deliveries_total: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deliveries_last_30_days: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating_average: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating_count: Option<i64>,
}

impl SharedMetrics {
    /// True when every metric is absent.
    pub fn is_empty(&self) -> bool {
        self.deliveries_total.is_none()
            && self.deliveries_last_30_days.is_none()
            && self.rating_average.is_none()
            && self.rating_count.is_none()
    }
}

/// Personal details a courier opted in to share with their fleet's desktop.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MemberProfile {
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cedula: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vehicle_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vehicle_plate: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_area: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metrics: Option<SharedMetrics>,
    /// Unix epoch milliseconds when the courier last shared these details.
    pub shared_at: i64,
}

/// `PUT /fleet/v1/me/profile` request. `profile: null` withdraws sharing.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileUpdateRequest {
    #[serde(default)]
    pub profile: Option<SharedProfileInput>,
}

/// What a courier can choose to share; every field is length-checked.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharedProfileInput {
    pub display_name: String,
    #[serde(default)]
    pub cedula: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub vehicle_name: Option<String>,
    #[serde(default)]
    pub vehicle_plate: Option<String>,
    #[serde(default)]
    pub service_area: Option<String>,
    #[serde(default)]
    pub metrics: Option<SharedMetrics>,
}

/// `PUT /fleet/v1/me/profile` response.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileUpdateResponse {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<MemberProfile>,
    pub server_time: i64,
}

/// Public node descriptor returned by `GET /fleet/v1/capabilities`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub service: String,
    pub protocol: String,
    pub node_id: String,
    pub agency_id: String,
    pub descriptor_epoch: i64,
    pub issuer: String,
    /// Fleet identity & place, when the operator configured it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fleet: Option<FleetProfile>,
    pub server_time: i64,
    pub limits: CapabilitiesLimits,
    pub auth: CapabilitiesAuth,
    pub features: CapabilitiesFeatures,
}

/// Local policy shared with a linked courier.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CourierPolicy {
    pub location_interval_seconds: u32,
    pub max_batch_events: usize,
    pub max_batch_bytes: usize,
    pub session_ttl_seconds: i64,
    pub location_scope: String,
    pub location_retention_ttl_seconds: i64,
    pub foreground_only: bool,
}

/// `POST /fleet/v1/join` request body. The credential and DPoP proof travel in
/// headers; the actor and tenant are derived from the credential.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JoinRequest {
    pub invite_token: String,
}

impl std::fmt::Debug for JoinRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JoinRequest")
            .field("invite_token", &"<redacted>")
            .finish()
    }
}

/// `POST /fleet/v1/join` response. Retrying the same invite with a fresh DPoP
/// proof returns the same member and device ids.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JoinResponse {
    pub member_id: String,
    pub device_id: String,
    pub status: String,
    pub joined_at: i64,
    pub agency_id: String,
    pub node_id: String,
    pub policy: CourierPolicy,
    pub server_time: i64,
}

/// `POST /fleet/v1/session` response. The opaque `sessionToken` is returned
/// once and only its SHA-256 hash is persisted.
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionResponse {
    pub session_token: String,
    pub expires_at: i64,
    pub credential_expires_at: i64,
    pub member_id: String,
    pub device_id: String,
    pub agency_id: String,
    pub node_id: String,
    pub policy: CourierPolicy,
    pub server_time: i64,
}

impl std::fmt::Debug for SessionResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionResponse")
            .field("session_token", &"<redacted>")
            .field("expires_at", &self.expires_at)
            .field("credential_expires_at", &self.credential_expires_at)
            .field("member_id", &self.member_id)
            .field("device_id", &self.device_id)
            .field("agency_id", &self.agency_id)
            .field("node_id", &self.node_id)
            .field("policy", &self.policy)
            .field("server_time", &self.server_time)
            .finish()
    }
}

/// Shift status.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ShiftStatus {
    Active,
    Ended,
}

impl ShiftStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            ShiftStatus::Active => "active",
            ShiftStatus::Ended => "ended",
        }
    }
}

/// Private work shift. There is at most one active shift per member.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Shift {
    pub id: String,
    pub member_id: String,
    pub device_id: String,
    pub status: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub last_heartbeat_at: Option<i64>,
    pub last_accepted_seq: u64,
}

/// `POST /fleet/v1/shifts` response. `resumed` is true when an active shift
/// already existed and was returned instead of creating another one.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StartShiftResponse {
    pub shift: Shift,
    pub resumed: bool,
    pub server_time: i64,
}

/// `POST /fleet/v1/shifts/{id}/end` response.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EndShiftResponse {
    pub shift: Shift,
    pub server_time: i64,
}

/// GPS sample as declared by the mobile device.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LocationEvent {
    pub event_id: String,
    pub seq: u64,
    /// Sensor timestamp, Unix epoch milliseconds.
    pub observed_at: i64,
    pub lat: f64,
    pub lng: f64,
    pub accuracy_meters: f64,
}

/// `POST /fleet/v1/locations/batch` request. Max 20 events and 32 KiB of raw
/// JSON; `shiftId` must be the courier's active shift.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LocationBatchRequest {
    pub batch_id: String,
    pub shift_id: String,
    pub events: Vec<LocationEvent>,
}

/// A per-event validation failure in a location batch ACK.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RejectedLocationEvent {
    pub event_id: String,
    pub code: String,
    pub detail: String,
}

/// Location batch acknowledgement. `lastAcceptedSeq` is the highest sequence
/// observed for the active shift so far; stale accepted observations never
/// move it backwards or replace the latest position.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocationBatchAck {
    pub batch_id: String,
    pub shift_id: String,
    pub accepted: Vec<String>,
    pub duplicate: Vec<String>,
    pub rejected: Vec<RejectedLocationEvent>,
    pub last_accepted_seq: u64,
    pub server_time: i64,
}

/// Latest position for a member (latest-only storage).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LatestLocation {
    pub member_id: String,
    pub shift_id: String,
    pub seq: u64,
    pub observed_at: i64,
    pub received_at: i64,
    pub lat: f64,
    pub lng: f64,
    pub accuracy_meters: f64,
}

/// `POST /fleet/v1/incidents` request. `memberId` is always derived from the
/// courier session, never from the body.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IncidentCreateRequest {
    #[serde(default)]
    pub shift_id: Option<String>,
    pub severity: String,
    pub category: String,
    pub description: String,
    /// Optional explicit location; `lat` and `lng` must be supplied together.
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lng: Option<f64>,
    #[serde(default)]
    pub accuracy_meters: Option<f64>,
}

/// Admin incident creation request (may name a member; location optional).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AdminIncidentCreateRequest {
    #[serde(default)]
    pub member_id: Option<String>,
    #[serde(default)]
    pub shift_id: Option<String>,
    pub severity: String,
    pub category: String,
    pub description: String,
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lng: Option<f64>,
    #[serde(default)]
    pub accuracy_meters: Option<f64>,
}

/// Incident record.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Incident {
    pub id: String,
    pub member_id: Option<String>,
    pub shift_id: Option<String>,
    pub severity: String,
    pub category: String,
    pub description: String,
    pub status: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub resolved_at: Option<i64>,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    pub accuracy_meters: Option<f64>,
    pub created_by: String,
}

/// Admin incident triage patch. At least one mutable field is required.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IncidentPatchRequest {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub severity: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// Optional operator reason; recorded in audit, never in logs.
    #[serde(default)]
    pub reason: Option<String>,
}

/// Incident list response.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IncidentListResponse {
    pub incidents: Vec<Incident>,
    pub server_time: i64,
}

/// Member summary exposed to admin and to the member themselves.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MemberSummary {
    pub id: String,
    pub pairwise_sub: String,
    pub status: String,
    pub verification_epoch: u64,
    pub joined_at: i64,
    pub revoked_at: Option<i64>,
    /// Personal details the courier chose to share with the fleet's desktop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<MemberProfile>,
}

/// Device binding (one P-256 thumbprint per device epoch).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceSummary {
    pub id: String,
    pub member_id: String,
    pub key_thumbprint: String,
    pub epoch: i64,
    pub created_at: i64,
    pub revoked_at: Option<i64>,
}

/// Non-secret session metadata.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub id: String,
    pub created_at: i64,
    pub expires_at: i64,
    pub revoked_at: Option<i64>,
    pub last_seen_at: i64,
}

/// One point of the rolling 10-minute agency trail. Never history beyond the window.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LocationSample {
    pub seq: u64,
    pub observed_at: i64,
    pub lat: f64,
    pub lng: f64,
    pub accuracy_meters: f64,
}

/// `GET /fleet/v1/admin/couriers/{id}/trail` response.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LocationTrailResponse {
    pub member_id: String,
    pub samples: Vec<LocationSample>,
    pub window_seconds: u32,
    pub server_time: i64,
}

/// `GET /fleet/v1/me` response.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MeResponse {
    pub member: MemberSummary,
    pub device: DeviceSummary,
    pub session: SessionSummary,
    pub active_shift: Option<Shift>,
    pub latest_location: Option<LatestLocation>,
    pub server_time: i64,
}

/// `POST /fleet/v1/admin/invites` request.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InviteCreateRequest {
    #[serde(default)]
    pub note: Option<String>,
    /// Optional TTL in seconds (30–600); defaults to 600 (10 minutes).
    #[serde(default)]
    pub ttl_seconds: Option<u32>,
}

/// Response of invite creation. The clear-text `token` is shown exactly once.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InviteCreated {
    pub id: String,
    pub token: String,
    pub join_url: String,
    pub expires_at: i64,
    pub created_at: i64,
    pub note: Option<String>,
    pub qr_size: usize,
    pub qr_modules: Vec<Vec<bool>>,
    pub qr_svg: String,
}

impl std::fmt::Debug for InviteCreated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InviteCreated")
            .field("id", &self.id)
            .field("token", &"<redacted>")
            .field("join_url", &"<redacted>")
            .field("expires_at", &self.expires_at)
            .field("created_at", &self.created_at)
            .field("note", &self.note)
            .field("qr_size", &self.qr_size)
            .field("qr_modules", &"<omitted>")
            .field("qr_svg", &"<omitted>")
            .finish()
    }
}

/// Invite metadata without any secret. `status` is derived from timestamps.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InviteSummary {
    pub id: String,
    pub status: String,
    pub created_at: i64,
    pub expires_at: i64,
    pub consumed_at: Option<i64>,
    pub consumed_by_member_id: Option<String>,
    pub revoked_at: Option<i64>,
    pub created_by: String,
    pub note: Option<String>,
}

/// Invite list response.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InviteListResponse {
    pub invites: Vec<InviteSummary>,
    pub server_time: i64,
}

/// Invite revocation response.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InviteRevokeResponse {
    pub invite: InviteSummary,
    pub server_time: i64,
}

/// Response of permanently deleting an invite record from the node.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InviteDeleteResponse {
    pub invite_id: String,
    pub server_time: i64,
}

/// Courier roster row used by admin list, snapshots and live frames.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CourierSummary {
    pub member: MemberSummary,
    pub devices: Vec<DeviceSummary>,
    pub active_shift: Option<Shift>,
    pub latest_location: Option<LatestLocation>,
    pub active_session_count: i64,
}

/// `GET /fleet/v1/admin/couriers` response.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CourierListResponse {
    pub couriers: Vec<CourierSummary>,
    pub server_time: i64,
}

/// `POST /fleet/v1/admin/couriers/{id}/revoke` optional body.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RevokeCourierRequest {
    #[serde(default)]
    pub reason: Option<String>,
}

/// `PATCH /fleet/v1/admin/couriers/{id}`; currently only `status: "revoked"`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PatchCourierRequest {
    pub status: String,
    #[serde(default)]
    pub reason: Option<String>,
}

/// Admin revocation response.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CourierRevokeResponse {
    pub courier: CourierSummary,
    pub server_time: i64,
}

/// Response of permanently deleting a revoked courier record from the node.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CourierDeleteResponse {
    pub member_id: String,
    pub server_time: i64,
}

/// Aggregated operational metrics. No GPS trail or courier PII is included.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    pub couriers_total: i64,
    pub couriers_active: i64,
    pub couriers_revoked: i64,
    pub invites_total: i64,
    pub invites_pending: i64,
    pub invites_consumed: i64,
    pub invites_revoked: i64,
    pub invites_expired: i64,
    pub active_shifts: i64,
    pub shifts_started: i64,
    pub shifts_ended: i64,
    pub active_minutes: i64,
    pub shift_duration_p50_ms: Option<i64>,
    pub shift_duration_p95_ms: Option<i64>,
    pub locations_current: i64,
    pub location_events_accepted: i64,
    pub incidents_total: i64,
    pub incidents_open: i64,
    pub incidents_by_severity: BTreeMap<String, i64>,
    pub incidents_by_status: BTreeMap<String, i64>,
    pub outbox_pending: i64,
    pub events_total: i64,
    pub revocation_cursor: String,
    pub revocation_age_seconds: Option<i64>,
    pub generated_at: i64,
}

/// Audit record. Never contains GPS, tokens, credentials or documents.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AuditEvent {
    pub id: i64,
    pub actor_id: String,
    pub action: String,
    pub target_id: Option<String>,
    pub reason: Option<String>,
    pub created_at: i64,
}

/// `GET /fleet/v1/admin/audit` response.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AuditListResponse {
    pub events: Vec<AuditEvent>,
    pub next_cursor: Option<String>,
    pub server_time: i64,
}

/// Durable event feed row used by `/admin/events` and the live WebSocket.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FleetEvent {
    pub id: i64,
    #[serde(rename = "type")]
    pub kind: String,
    pub payload: Value,
    pub created_at: i64,
}

/// `GET /fleet/v1/admin/events?cursor=<id>&limit=<n>` response.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EventsResponse {
    pub events: Vec<FleetEvent>,
    pub next_cursor: Option<String>,
    pub latest_cursor: i64,
    pub retained_from: i64,
    /// True when the supplied cursor is older than retained history (or ahead
    /// of the feed); clients must discard local state and take a new snapshot.
    pub resync_required: bool,
    pub server_time: i64,
}

/// Which retained tables a manual purge should visit. Sparse JSON fields
/// default to `false` so `{"events": true}` deletes only events; an omitted
/// `scopes` object keeps the legacy full sweep via `RetentionApplyRequest`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RetentionScopes {
    #[serde(default)]
    pub locations: bool,
    #[serde(default)]
    pub sessions: bool,
    #[serde(default)]
    pub replays: bool,
    #[serde(default)]
    pub idempotency: bool,
    #[serde(default)]
    pub invites: bool,
    #[serde(default)]
    pub events: bool,
    #[serde(default)]
    pub audit: bool,
    #[serde(default)]
    pub incidents: bool,
}

impl Default for RetentionScopes {
    fn default() -> Self {
        Self {
            locations: true,
            sessions: true,
            replays: true,
            idempotency: true,
            invites: true,
            events: true,
            audit: true,
            incidents: true,
        }
    }
}

impl RetentionScopes {
    pub fn any(self) -> bool {
        self.locations
            || self.sessions
            || self.replays
            || self.idempotency
            || self.invites
            || self.events
            || self.audit
            || self.incidents
    }
}

/// `POST /fleet/v1/admin/retention/apply` request. `now` is for deterministic
/// testing/maintenance only; ordinary callers omit it. `scopes` allows the
/// admin to delete only selected retained datasets manually.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RetentionApplyRequest {
    #[serde(default)]
    pub now: Option<i64>,
    #[serde(default)]
    pub scopes: Option<RetentionScopes>,
}

/// Per-table row counts removed by a retention sweep.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RetentionReport {
    pub server_time: i64,
    pub locations_deleted: i64,
    pub sessions_deleted: i64,
    pub replays_deleted: i64,
    pub idempotency_deleted: i64,
    pub invites_deleted: i64,
    pub events_deleted: i64,
    pub audit_deleted: i64,
    pub incidents_deleted: i64,
    pub total_deleted: i64,
}

/// Live WebSocket frame sent first after a successful handshake.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveSnapshot {
    #[serde(rename = "type")]
    pub frame_type: String,
    pub cursor: i64,
    /// True: the client must replace local state with this snapshot.
    pub resync: bool,
    pub server_time: i64,
    pub couriers: Vec<CourierSummary>,
    pub open_incidents: Vec<Incident>,
    pub metrics: Metrics,
}

/// Live WebSocket delta emitted after a committed event.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveDelta {
    #[serde(rename = "type")]
    pub frame_type: String,
    pub cursor: i64,
    pub event: FleetEvent,
    pub server_time: i64,
}

/// Live WebSocket heartbeat.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LiveHeartbeat {
    #[serde(rename = "type")]
    pub frame_type: String,
    pub cursor: i64,
    pub server_time: i64,
}

/// Reply to a client `{"type":"ping"}` message.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LivePong {
    #[serde(rename = "type")]
    pub frame_type: String,
    pub cursor: i64,
    pub server_time: i64,
}
