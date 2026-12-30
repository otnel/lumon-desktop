//! Fleet Node DTO state, status, QR validation and mapping helpers.

use std::sync::mpsc::{self, Receiver, Sender};

use fleet_protocol::types::{
    AuditEvent, AuditListResponse, Capabilities, CourierDeleteResponse, CourierListResponse,
    CourierRevokeResponse, CourierSummary, Incident,
    IncidentListResponse, InviteCreated, InviteDeleteResponse, InviteListResponse,
    InviteRevokeResponse, InviteSummary,
    LiveDelta, LiveHeartbeat, LiveSnapshot, LocationSample, LocationTrailResponse, Metrics,
    RetentionReport, StorageStatus,
};
use fleet_protocol::Problem;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::config::{FleetConfig, FUTURE_SKEW_MS, LAST_KNOWN_AFTER_MS, STALE_AFTER_MS};
use crate::agency_ops;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FleetStatus {
    Disabled,
    Connecting,
    Online,
    Reconnecting,
    Error(String),
}

impl FleetStatus {
    pub fn badge_label(&self) -> &'static str {
        match self {
            Self::Disabled => "Sin servicio",
            Self::Connecting => "Conectando",
            Self::Online => "En línea",
            Self::Reconnecting => "Reconectando",
            Self::Error(_) => "Sin conexión",
        }
    }

    pub fn detail_label(&self) -> String {
        match self {
            Self::Disabled => "Solo datos locales".to_string(),
            Self::Connecting => "Conectando al Fleet Node".to_string(),
            Self::Online => "Fleet Node conectado".to_string(),
            Self::Reconnecting => "Reconectando con el Fleet Node".to_string(),
            Self::Error(message) => format!("Sin conexión: {message}"),
        }
    }

    pub fn is_online(&self) -> bool {
        matches!(self, Self::Online)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct CreatedInvite {
    pub id: String,
    pub token: String,
    pub join_url: String,
    pub expires_at: i64,
    pub created_at: i64,
    pub note: Option<String>,
    pub qr_size: usize,
    pub qr_modules: Vec<Vec<bool>>,
}

impl std::fmt::Debug for CreatedInvite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreatedInvite")
            .field("id", &self.id)
            .field("token", &"<redacted>")
            .field("join_url", &"<redacted>")
            .field("expires_at", &self.expires_at)
            .field("created_at", &self.created_at)
            .field("qr_size", &self.qr_size)
            .finish()
    }
}

impl CreatedInvite {
    pub fn from_dto(dto: InviteCreated) -> Result<Self, String> {
        if dto.id.trim().is_empty()
            || dto.token.trim().is_empty()
            || dto.join_url.trim().is_empty()
            || dto.expires_at <= 0
        {
            return Err("El Fleet Node devolvió una invitación incompleta.".to_string());
        }
        validate_qr(&dto.qr_modules, dto.qr_size)?;
        Ok(Self {
            id: dto.id,
            token: dto.token,
            join_url: dto.join_url,
            expires_at: dto.expires_at,
            created_at: dto.created_at,
            note: dto.note,
            qr_size: dto.qr_size,
            qr_modules: dto.qr_modules,
        })
    }
}

pub fn validate_qr(modules: &[Vec<bool>], size: usize) -> Result<(), String> {
    if size < 21 || modules.len() != size || modules.iter().any(|row| row.len() != size) {
        return Err("El Fleet Node devolvió una matriz QR inválida.".to_string());
    }
    if !modules.iter().flatten().any(|module| *module) {
        return Err("El Fleet Node devolvió un QR vacío.".to_string());
    }
    Ok(())
}

/// Run-length encode every QR row (`(dark, count)`) so the UI can draw an
/// exact module grid with a bounded number of Rune blocks.
pub fn qr_runs(modules: &[Vec<bool>]) -> Vec<Vec<(bool, usize)>> {
    let mut out = Vec::with_capacity(modules.len());
    for row in modules {
        let mut runs: Vec<(bool, usize)> = Vec::new();
        for &module in row {
            if let Some(last) = runs.last_mut()
                && last.0 == module
            {
                last.1 += 1;
                continue;
            }
            runs.push((module, 1));
        }
        out.push(runs);
    }
    out
}

/// LUMON order/delivery KPIs attributed to this agency's Fleet shifts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderMetricsTotals {
    #[serde(default)]
    pub completed_deliveries: i64,
    #[serde(default)]
    pub active_deliveries: i64,
    #[serde(default)]
    pub cancelled_deliveries: i64,
    #[serde(default)]
    pub offers_received: i64,
    #[serde(default)]
    pub offers_accepted: i64,
    #[serde(default)]
    pub offers_declined: i64,
    #[serde(default)]
    pub offers_expired: i64,
    #[serde(default)]
    pub offers_pending: i64,
    #[serde(default)]
    pub acceptance_rate: Option<f64>,
    #[serde(default)]
    pub avg_accept_to_pickup_ms: Option<f64>,
    #[serde(default)]
    pub avg_pickup_to_delivery_ms: Option<f64>,
    #[serde(default)]
    pub avg_total_ms: Option<f64>,
    #[serde(default)]
    pub rating_average: Option<f64>,
    #[serde(default)]
    pub rating_count: i64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderMetricsEnvelope {
    pub totals: OrderMetricsTotals,
    #[serde(default)]
    pub retention_days: i64,
    #[serde(default)]
    pub from: i64,
    #[serde(default)]
    pub to: i64,
}

#[derive(Clone, Debug)]
pub struct RestBundle {
    pub capabilities: Option<Capabilities>,
    pub couriers: CourierListResponse,
    pub metrics: Metrics,
    pub incidents: IncidentListResponse,
    pub invites: InviteListResponse,
    pub audit: AuditListResponse,
    pub storage: Option<StorageStatus>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    InviteCreate,
    InviteRevoke,
    InviteDelete,
    IncidentCreate,
    IncidentResolve,
    IncidentTriage,
    Retention,
    CourierRevoke,
    CourierDelete,
}

pub enum FleetEvent {
    RestLoaded(Box<RestBundle>, u64),
    RestError(String),
    WsSnapshot(Box<LiveSnapshot>),
    WsDelta(Box<LiveDelta>),
    WsHeartbeat { cursor: i64, server_time: i64 },
    WsDisconnected(String),
    InviteCreated(Box<InviteCreated>),
    InviteRevoked(Box<InviteRevokeResponse>),
    InviteDeleted(Box<InviteDeleteResponse>),
    CourierRevoked(Box<CourierRevokeResponse>),
    CourierDeleted(Box<CourierDeleteResponse>),
    IncidentUpdated(Box<Incident>),
    RetentionApplied(RetentionReport),
    OrderMetricsLoaded(Result<Box<OrderMetricsEnvelope>, String>),
    TrailLoaded {
        member_id: String,
        result: Result<Box<LocationTrailResponse>, String>,
    },
    ActionFailed { kind: ActionKind, message: String },
    FleetProfileUpdated(Result<Box<fleet_protocol::types::FleetProfileResponse>, String>),
}

pub struct FleetState {
    pub(super) activation: Option<Receiver<Result<super::managed::ManagedConfig, String>>>,
    pub config: Option<FleetConfig>,
    pub config_error: Option<String>,
    pub status: FleetStatus,
    pub rest_busy: bool,
    pub rest_loaded: bool,
    pub snapshot_loaded: bool,
    pub live: bool,
    pub node_id: Option<String>,
    pub agency_id: Option<String>,
    /// Database encryption reported by the node's admin storage endpoint.
    pub db_encrypted: Option<bool>,
    /// Public fleet identity & place last reported by the node's capabilities.
    pub fleet_profile: Option<fleet_protocol::types::FleetProfile>,
    /// Last agency name sent to the node, to avoid repeated profile PUTs.
    pub identity_synced_name: Option<String>,
    pub couriers: Vec<CourierSummary>,
    pub metrics: Option<Metrics>,
    pub incidents: Vec<Incident>,
    pub invites: Vec<InviteSummary>,
    pub audit: Vec<AuditEvent>,
    pub server_time_ms: Option<i64>,
    pub last_sync_ms: Option<i64>,
    pub last_error: Option<String>,
    pub rest_error: Option<String>,
    pub cursor: i64,
    pub selected_member: Option<String>,
    /// Clear-text invite token/QR: memory only, never persisted or logged.
    pub created_invite: Option<CreatedInvite>,
    pub action_pending: Option<ActionKind>,
    pub action_error: Option<String>,
    pub pending_invite_note: Option<String>,
    /// Set when the session/invite secret is cleared while an invite POST is
    /// still in flight; the late response is discarded instead of restoring a
    /// one-time token into memory.
    pub discard_invite_result: bool,
    pub retention_last_ms: Option<i64>,
    pub retention_deleted: u32,
    pub order_metrics: Option<OrderMetricsTotals>,
    pub order_metrics_retention_days: Option<i64>,
    pub order_metrics_last_ms: Option<i64>,
    pub order_metrics_error: Option<String>,
    pub order_metrics_busy: bool,
    /// Rolling ten-minute traces fetched from the node for map rendering.
    pub trails: std::collections::HashMap<String, Vec<LocationSample>>,
    pub trail_member: Option<String>,
    pub trail_last_ms: Option<i64>,
    pub trail_busy: bool,
    pub trail_error: Option<String>,
    pub needs_refresh: bool,
    /// Incremented whenever live WS data or an action result changes State so
    /// an older in-flight REST response cannot suppress a fresh fetch.
    pub live_revision: u64,
    pub last_auto_refresh_ms: i64,
    clock_server_ms: Option<i64>,
    clock_local_ms: Option<i64>,
    pub(super) freshness_signature: Vec<(String, u8)>,
    pub(super) invite_signature: Vec<(String, String)>,
    pub(super) rx: Receiver<FleetEvent>,
    pub(super) tx: Sender<FleetEvent>,
}

impl Default for FleetState {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            activation: None,
            config: None,
            config_error: None,
            status: FleetStatus::Disabled,
            rest_busy: false,
            rest_loaded: false,
            snapshot_loaded: false,
            live: false,
            node_id: None,
            agency_id: None,
            db_encrypted: None,
            fleet_profile: None,
            identity_synced_name: None,
            couriers: Vec::new(),
            metrics: None,
            incidents: Vec::new(),
            invites: Vec::new(),
            audit: Vec::new(),
            server_time_ms: None,
            last_sync_ms: None,
            last_error: None,
            rest_error: None,
            cursor: 0,
            selected_member: None,
            created_invite: None,
            action_pending: None,
            action_error: None,
            pending_invite_note: None,
            discard_invite_result: false,
            retention_last_ms: None,
            retention_deleted: 0,
            order_metrics: None,
            order_metrics_retention_days: None,
            order_metrics_last_ms: None,
            order_metrics_error: None,
            order_metrics_busy: false,
            trails: std::collections::HashMap::new(),
            trail_member: None,
            trail_last_ms: None,
            trail_busy: false,
            trail_error: None,
            needs_refresh: false,
            live_revision: 0,
            last_auto_refresh_ms: 0,
            clock_server_ms: None,
            clock_local_ms: None,
            freshness_signature: Vec::new(),
            invite_signature: Vec::new(),
            rx,
            tx,
        }
    }
}

impl FleetState {
    pub fn activating(&self) -> bool {
        self.activation.is_some()
    }

    /// True when the desktop is bound to a node configuration (valid or
    /// invalid). UI panels then use node/empty states instead of local data.
    pub fn configured(&self) -> bool {
        self.config.is_some() || self.config_error.is_some()
    }

    /// True only with a live WebSocket snapshot and successful connection.
    pub fn online(&self) -> bool {
        self.live && matches!(self.status, FleetStatus::Online)
    }

    pub fn has_data(&self) -> bool {
        self.rest_loaded || self.snapshot_loaded
    }

    pub fn base_url(&self) -> Option<&str> {
        self.config.as_ref().map(|config| config.base_url.as_str())
    }

    pub fn node_now_ms(&self) -> i64 {
        match (self.clock_server_ms, self.clock_local_ms) {
            (Some(server), Some(local)) => {
                server.saturating_add(unix_ms().saturating_sub(local))
            }
            _ => unix_ms(),
        }
    }

    fn anchor_clock(&mut self, server_ms: i64) {
        if server_ms > 0 {
            self.clock_server_ms = Some(server_ms);
            self.clock_local_ms = Some(unix_ms());
        }
    }

    /// Attach a node configuration without starting threads (startup uses
    /// this before spawning workers; tests use it directly).
    pub fn set_config(&mut self, config: FleetConfig) {
        self.config = Some(config);
        self.config_error = None;
        self.status = FleetStatus::Connecting;
    }

    pub fn apply_rest(&mut self, bundle: RestBundle) {
        if let Some(caps) = &bundle.capabilities {
            self.node_id = Some(caps.node_id.clone());
            self.agency_id = Some(caps.agency_id.clone());
            self.fleet_profile = caps.fleet.clone();
            self.anchor_clock(caps.server_time);
        }
        self.couriers = bundle.couriers.couriers;
        self.metrics = Some(bundle.metrics);
        self.incidents = bundle.incidents.incidents;
        self.invites = bundle.invites.invites;
        self.audit = bundle.audit.events;
        self.db_encrypted = bundle.storage.map(|status| status.encrypted);
        self.audit.sort_by_key(|event| event.id);
        let server_time = self
            .metrics
            .as_ref()
            .map(|metrics| metrics.generated_at)
            .unwrap_or(bundle.couriers.server_time);
        self.server_time_ms = Some(server_time);
        self.last_sync_ms = Some(server_time);
        self.anchor_clock(server_time);
        self.rest_loaded = true;
        self.rest_error = None;
        self.last_error = None;
        if self.live {
            self.status = FleetStatus::Online;
        } else if matches!(self.status, FleetStatus::Error(_)) {
            self.status = FleetStatus::Reconnecting;
        }
    }

    pub fn apply_snapshot(&mut self, snapshot: LiveSnapshot) {
        self.live_revision = self.live_revision.wrapping_add(1);
        self.cursor = self.cursor.max(snapshot.cursor);
        self.couriers = snapshot.couriers;
        // The live snapshot carries only open incidents (open/acknowledged/
        // in_progress). Keep already-loaded resolved/dismissed history so the
        // "Resueltos" filter and reports do not lose rows until the next REST
        // refresh; snapshot rows always win for any incident id it contains.
        let mut incidents = snapshot.open_incidents;
        for existing in self.incidents.drain(..) {
            let closed = matches!(existing.status.as_str(), "resolved" | "dismissed");
            if closed && incidents.iter().all(|incident| incident.id != existing.id) {
                incidents.push(existing);
            }
        }
        self.incidents = incidents;
        self.metrics = Some(snapshot.metrics);
        self.server_time_ms = Some(snapshot.server_time);
        self.last_sync_ms = Some(snapshot.server_time);
        self.anchor_clock(snapshot.server_time);
        self.snapshot_loaded = true;
        self.live = true;
        self.last_error = None;
        self.status = FleetStatus::Online;
        self.needs_refresh = true;
    }

    pub fn apply_delta(&mut self, delta: LiveDelta) {
        self.live_revision = self.live_revision.wrapping_add(1);
        self.cursor = self.cursor.max(delta.cursor);
        self.server_time_ms = Some(delta.server_time);
        self.anchor_clock(delta.server_time);
        self.live = true;
        match delta.event.kind.as_str() {
            "location.updated" => {
                if let Ok(location) =
                    serde_json::from_value::<fleet_protocol::types::LatestLocation>(
                        delta.event.payload.clone(),
                    )
                {
                    if let Some(courier) = self
                        .couriers
                        .iter_mut()
                        .find(|courier| courier.member.id == location.member_id)
                    {
                        courier.latest_location = Some(location);
                    }
                }
            }
            "incident.created" | "incident.updated" => {
                if let Some(value) = delta.event.payload.get("incident")
                    && let Ok(incident) = serde_json::from_value::<Incident>(value.clone())
                {
                    upsert_incident(&mut self.incidents, incident);
                }
                self.needs_refresh = true;
            }
            "member.profile_updated" => {
                // Apply the shared profile immediately so the roster label
                // switches from the Courier ID to the name without waiting for
                // the REST reconciliation below.
                let Some(member_id) = delta.event.payload.get("memberId").and_then(Value::as_str)
                else {
                    self.needs_refresh = true;
                    return;
                };
                if let Some(courier) = self
                    .couriers
                    .iter_mut()
                    .find(|courier| courier.member.id == member_id)
                {
                    let value = delta
                        .event
                        .payload
                        .get("profile")
                        .cloned()
                        .unwrap_or(Value::Null);
                    if let Ok(profile) = serde_json::from_value::<
                        Option<fleet_protocol::types::MemberProfile>,
                    >(value)
                    {
                        courier.member.profile = profile;
                    }
                }
                self.needs_refresh = true;
            }
            _ => {
                self.needs_refresh = true;
            }
        }
    }

    pub fn apply_heartbeat(&mut self, cursor: i64, server_time: i64) {
        self.cursor = self.cursor.max(cursor);
        self.server_time_ms = Some(server_time);
        self.anchor_clock(server_time);
        self.live = true;
        if self.snapshot_loaded && !matches!(self.status, FleetStatus::Online) {
            self.status = FleetStatus::Online;
        }
    }

    pub fn mark_disconnected(&mut self, message: impl Into<String>) {
        let message = message.into();
        self.live = false;
        self.last_error = Some(message.clone());
        if self.has_data() {
            self.status = FleetStatus::Reconnecting;
        } else {
            self.status = FleetStatus::Error(message);
        }
    }

    pub fn mark_rest_error(&mut self, message: impl Into<String>) {
        let message = message.into();
        self.rest_error = Some(message.clone());
        if !self.live {
            if self.has_data() {
                self.status = FleetStatus::Reconnecting;
            } else {
                self.status = FleetStatus::Error(message);
            }
        }
    }

    /// Drop the clear-text invite token from memory. If an invite request is
    /// still in flight, ignore its late result as well.
    pub fn clear_secret(&mut self) {
        if self.action_pending == Some(ActionKind::InviteCreate) {
            self.discard_invite_result = true;
        }
        self.created_invite = None;
        self.pending_invite_note = None;
    }

    pub fn selected_courier(&self) -> Option<&CourierSummary> {
        let id = self.selected_member.as_deref()?;
        self.couriers
            .iter()
            .find(|courier| courier.member.id == id)
    }

    /// One effective selection shared by the map, trail and detail card:
    /// the explicit member if still present, otherwise the first courier.
    /// Read-only: rendering never mutates selected_member.
    pub fn effective_selected_courier(&self) -> Option<&CourierSummary> {
        self.selected_courier().or_else(|| self.couriers.first())
    }

    pub fn effective_selected_index(&self) -> Option<usize> {
        let selected = self.effective_selected_courier()?;
        self.couriers
            .iter()
            .position(|courier| courier.member.id == selected.member.id)
    }
}

pub(super) fn upsert_incident(incidents: &mut Vec<Incident>, incident: Incident) {
    if let Some(existing) = incidents
        .iter_mut()
        .find(|current| current.id == incident.id)
    {
        *existing = incident;
    } else {
        incidents.push(incident);
    }
}

pub fn unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// UTC timestamp with seconds for GPS freshness markers.
pub fn format_node_timestamp(ms: i64) -> String {
    if ms <= 0 {
        return "-".to_string();
    }
    let secs = (ms / 1000) as u64;
    let days = (secs / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    let rem = secs % 86_400;
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Human age for a GPS observation: "hace unos segundos", "hace 3 min",
/// "hace 2 h". Relative labels avoid timezone ambiguity between the node's
/// UTC timestamps and the operator's local clock.
pub fn relative_age_label(now_ms: i64, observed_at: i64) -> String {
    let age = now_ms.saturating_sub(observed_at).max(0);
    if age < 10_000 {
        "hace unos segundos".to_string()
    } else if age < 60_000 {
        format!("hace {} s", age / 1000)
    } else if age < 3_600_000 {
        format!("hace {} min", age / 60_000)
    } else if age < 86_400_000 {
        format!("hace {} h", age / 3_600_000)
    } else {
        format!("hace {} días", age / 86_400_000)
    }
}

pub fn node_time_secs(ms: i64) -> u64 {
    (ms.max(0) / 1000) as u64
}

pub fn short_id(value: &str) -> String {
    value.chars().take(8).collect()
}

pub fn courier_label(courier: &CourierSummary) -> String {
    if let Some(profile) = &courier.member.profile {
        let name = profile.display_name.trim();
        if !name.is_empty() {
            return name.to_string();
        }
    }
    format!("Courier {}", short_id(&courier.member.id))
}

/// Secondary roster line: shared vehicle, plate, ID document and zone, or
/// nothing when the courier has not shared a profile.
pub fn courier_shared_summary(courier: &CourierSummary) -> Option<String> {
    let profile = courier.member.profile.as_ref()?;
    let mut parts: Vec<String> = Vec::new();
    if let Some(area) = profile
        .service_area
        .as_deref()
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        parts.push(area.to_string());
    }
    if let Some(vehicle) = profile
        .vehicle_name
        .as_deref()
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        parts.push(vehicle.to_string());
    }
    if let Some(plate) = profile
        .vehicle_plate
        .as_deref()
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        parts.push(format!("Placa {plate}"));
    }
    if let Some(cedula) = profile
        .cedula
        .as_deref()
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        parts.push(format!("Cédula {cedula}"));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// Compact metrics line for the detail panel: deliveries, last 30 days, rating.
pub fn courier_metrics_summary(courier: &CourierSummary) -> Option<String> {
    let metrics = courier.member.profile.as_ref()?.metrics.as_ref()?;
    let mut parts = Vec::new();
    if let Some(total) = metrics.deliveries_total {
        parts.push(format!("{total} entregas"));
    }
    if let Some(recent) = metrics.deliveries_last_30_days {
        parts.push(format!("{recent} en 30 días"));
    }
    if let Some(rating) = metrics.rating_average {
        let count = metrics
            .rating_count
            .map(|count| format!(" ({count})"))
            .unwrap_or_default();
        parts.push(format!("★ {rating:.1}{count}"));
    } else if let Some(count) = metrics.rating_count {
        parts.push(format!("{count} valoraciones"));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// Contact lines shared by the courier for the detail panel.
pub fn courier_shared_contact_lines(courier: &CourierSummary) -> Vec<String> {
    let Some(profile) = courier.member.profile.as_ref() else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    match profile.cedula.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        Some(cedula) => lines.push(format!("Cédula: {cedula}")),
        None => lines.push("Cédula: no compartida".to_string()),
    }
    if let Some(email) = profile.email.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        lines.push(format!("Correo: {email}"));
    }
    if let Some(phone) = profile.phone.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        lines.push(format!("Teléfono: {phone}"));
    }
    if let Some(vehicle) = profile
        .vehicle_name
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        lines.push(format!("Vehículo: {vehicle}"));
    }
    if let Some(plate) = profile
        .vehicle_plate
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        lines.push(format!("Placa: {plate}"));
    }
    if let Some(area) = profile
        .service_area
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        lines.push(format!("Zona: {area}"));
    }
    lines
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CourierFix {
    Live { lat: f64, lng: f64 },
    Stale {
        lat: f64,
        lng: f64,
        observed_at: i64,
    },
    None,
}

/// Decide whether a node courier position may be drawn as current. A stale
/// observation or a lost connection always yields `Stale` (never live).
pub fn courier_fix(courier: &CourierSummary, now_ms: i64, online: bool) -> CourierFix {
    let Some(location) = &courier.latest_location else {
        return CourierFix::None;
    };
    let fresh = online
        && courier.member.status == "active"
        && courier.active_shift.is_some()
        && location.observed_at <= now_ms.saturating_add(FUTURE_SKEW_MS)
        && now_ms.saturating_sub(location.observed_at) <= STALE_AFTER_MS;
    if fresh {
        CourierFix::Live {
            lat: location.lat,
            lng: location.lng,
        }
    } else {
        CourierFix::Stale {
            lat: location.lat,
            lng: location.lng,
            observed_at: location.observed_at,
        }
    }
}

/// A last known position that may still be drawn as an explicitly stale
/// marker: valid, not from the future, and within the rolling ten-minute
/// window. Independent of `online`/shift so Desktop can stop hiding the pin
/// after two minutes, while every caller treats it as historical and never
/// as a live position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LastKnown {
    pub lat: f64,
    pub lng: f64,
    pub observed_at: i64,
}

pub fn courier_last_known(courier: &CourierSummary, now_ms: i64) -> Option<LastKnown> {
    let location = courier.latest_location.as_ref()?;
    if location.observed_at > now_ms.saturating_add(FUTURE_SKEW_MS) {
        return None;
    }
    if now_ms.saturating_sub(location.observed_at) > LAST_KNOWN_AFTER_MS {
        return None;
    }
    if !location.lat.is_finite()
        || !location.lng.is_finite()
        || !(-90.0..=90.0).contains(&location.lat)
        || !(-180.0..=180.0).contains(&location.lng)
    {
        return None;
    }
    Some(LastKnown {
        lat: location.lat,
        lng: location.lng,
        observed_at: location.observed_at,
    })
}

pub fn node_invite_status(invite: &InviteSummary, now_ms: i64) -> &'static str {
    if invite.revoked_at.is_some() || invite.status == "revoked" {
        "revoked"
    } else if invite.consumed_at.is_some() || invite.status == "consumed" {
        "consumed"
    } else if invite.expires_at <= now_ms || invite.status == "expired" {
        "expired"
    } else {
        "active"
    }
}

pub fn node_invite_status_label(status: &str) -> &'static str {
    match status {
        "active" => "Pendiente",
        "consumed" => "Consumida",
        "revoked" => "Revocada",
        "expired" => "Vencida",
        _ => "Desconocida",
    }
}

pub fn node_incident_status_label(status: &str) -> &'static str {
    match status {
        "open" => "Abierto",
        "acknowledged" => "Reconocido",
        "in_progress" => "En revisión",
        "resolved" => "Resuelto",
        "dismissed" => "Descartado",
        _ => "Desconocido",
    }
}

pub fn node_incident_filter_matches(filter: agency_ops::IncidentFilter, status: &str) -> bool {
    use agency_ops::IncidentFilter;
    match filter {
        IncidentFilter::All => true,
        IncidentFilter::Open => status == "open",
        IncidentFilter::Review => matches!(status, "acknowledged" | "in_progress"),
        IncidentFilter::Resolved => matches!(status, "resolved" | "dismissed"),
    }
}

pub fn node_category_label(category: &str) -> String {
    match agency_ops::IncidentCategory::from_code(category) {
        Some(category) => category.label().to_string(),
        None => category.trim().to_string(),
    }
}

pub fn node_severity(code: &str) -> agency_ops::IncidentSeverity {
    agency_ops::IncidentSeverity::from_code(code).unwrap_or(agency_ops::IncidentSeverity::Medium)
}

pub enum LiveFrame {
    Snapshot(LiveSnapshot),
    Delta(LiveDelta),
    Heartbeat(LiveHeartbeat),
    Pong,
    Problem(String),
    Ignore,
}

pub fn parse_live_frame(text: &str) -> Result<LiveFrame, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|_| "Fotograma inválido del Fleet Node.".to_string())?;
    if value.get("type").and_then(Value::as_str).is_none()
        || value.get("code").is_some() && value.get("detail").is_some() && value.get("status").is_some()
    {
        if let Ok(problem) = serde_json::from_value::<Problem>(value) {
            return Ok(LiveFrame::Problem(problem.detail));
        }
        return Ok(LiveFrame::Problem("Error del Fleet Node.".to_string()));
    }
    let kind = value
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match kind {
        "snapshot" => serde_json::from_value::<LiveSnapshot>(value)
            .map(LiveFrame::Snapshot)
            .map_err(|_| "Snapshot inválido del Fleet Node.".to_string()),
        "delta" => serde_json::from_value::<LiveDelta>(value)
            .map(LiveFrame::Delta)
            .map_err(|_| "Delta inválido del Fleet Node.".to_string()),
        "heartbeat" => serde_json::from_value::<LiveHeartbeat>(value)
            .map(LiveFrame::Heartbeat)
            .map_err(|_| "Latido inválido del Fleet Node.".to_string()),
        "pong" => Ok(LiveFrame::Pong),
        _ => Ok(LiveFrame::Ignore),
    }
}

