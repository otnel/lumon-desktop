//! Fleet operations console for the Courier admin profile.
//!
//! Invitaciones, Incidentes, Reportes and Administración over `State`, the
//! local prefs file and an optional self-hosted Fleet Node (see
//! `src/fleet_node/`). Invitations are always real one-time Fleet Node
//! QR/code invites redeemed from an authenticated Lumon mobile session; there
//! is no local pre-invitation or manual courier path. Without
//! `LUMON_FLEET_NODE_URL` and `LUMON_FLEET_ADMIN_TOKEN` the console reports
//! "Sin servicio" / "Solo datos locales". When configured, roster, metrics,
//! invites/token QR, incidents and audit come from the node over REST and
//! `/fleet/v1/admin/live`. Administración uses persisted toggle switches to
//! select retained datasets for manual deletion (scoped node retention or
//! local policy). `role_view` remains a session-only permission preview, never
//! an OS security boundary; reports copy CSV to the clipboard with
//! formula-injection mitigation.

use rune::{Color, El, GrowthSpec, Icon, ScrollSpec, TextEdit, col, el, icon, row, text};

use crate::State;
use crate::fleet_node::{self, FleetStatus};
use crate::icons::{
    ACTIVITY_ICON, CHECK_ICON, CLOCK_ICON, COPY_ICON, DOWNLOAD_ICON, LIST_ICON, LOCK_ICON,
    MAIL_ICON, MAP_PIN_ICON, SHIELD_ICON, TRASH_ICON, X_ICON,
};
use crate::location;
use crate::merchant_ui::{self, Tone};
use crate::theme::{self, Tokens};
use crate::ui::{self, ButtonSize, ButtonTone};
use crate::toasts::{self, ToastKind};
use crate::view::{interactive, panel_shell};

pub const INVITE_TTL_SECS: u64 = 600;
pub const MAX_INVITES: usize = 64;
pub const MAX_INCIDENTS: usize = 128;
pub const MAX_AUDIT: usize = 256;
pub const MAX_REASON_CHARS: usize = 180;
pub const AUDIT_DAY_PRESETS: [u32; 3] = [90, 180, 365];
pub const INCIDENT_DAY_PRESETS: [u32; 4] = [30, 90, 180, 365];
pub const RETENTION_MIN_DAYS: u32 = 7;
pub const RETENTION_MAX_DAYS: u32 = 365;

const MAX_INVITE_LABEL: usize = 40;
const MAX_INCIDENT_DESCRIPTION: usize = 280;
const MAX_INCIDENT_RESOLUTION: usize = 240;
const AUDIT_ACTOR_MAX: usize = 120;
const AUDIT_TARGET_MAX: usize = 80;
const AUDIT_REASON_MAX: usize = MAX_REASON_CHARS;

/// Current UTC epoch in seconds. Wall-clock only; never used to force redraws.
pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn clean_text(value: &str, max_chars: usize) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_string()
}

fn refresh_now(s: &mut State) -> u64 {
    let now = unix_now();
    s.agency.now_epoch = now;
    now
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

pub fn format_timestamp(ts: u64) -> String {
    let days = (ts / 86_400) as i64;
    let secs = ts % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02} UTC",
        secs / 3600,
        (secs % 3600) / 60
    )
}

pub fn age_label(now: u64, ts: u64) -> String {
    if now <= ts {
        return "ahora".to_string();
    }
    match now - ts {
        secs if secs < 60 => format!("hace {secs} s"),
        secs if secs < 3600 => format!("hace {} min", secs / 60),
        secs if secs < 86_400 => format!("hace {} h", secs / 3600),
        secs => format!("hace {} d", secs / 86_400),
    }
}

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FleetRole {
    #[default]
    Owner,
    Dispatcher,
    Safety,
    Analyst,
    Auditor,
}

impl FleetRole {
    pub fn all() -> [Self; 5] {
        [
            Self::Owner,
            Self::Dispatcher,
            Self::Safety,
            Self::Analyst,
            Self::Auditor,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Owner => "Propietario",
            Self::Dispatcher => "Despachador",
            Self::Safety => "Seguridad",
            Self::Analyst => "Analista",
            Self::Auditor => "Auditor",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Dispatcher => "dispatcher",
            Self::Safety => "safety",
            Self::Analyst => "analyst",
            Self::Auditor => "auditor",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "owner" => Some(Self::Owner),
            "dispatcher" => Some(Self::Dispatcher),
            "safety" => Some(Self::Safety),
            "analyst" => Some(Self::Analyst),
            "auditor" => Some(Self::Auditor),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FleetAction {
    ViewFleetMap,
    ViewRoster,
    ManageCouriers,
    ManageAgency,
    ManageInvites,
    ViewIncidents,
    ManageIncidents,
    ReadAudit,
    RunDiagnostics,
    ApplyRetention,
    ExportFleetReport,
    ExportIncidentReport,
    ExportAuditReport,
}

impl FleetAction {
    pub fn all() -> [Self; 13] {
        [
            Self::ViewFleetMap,
            Self::ViewRoster,
            Self::ManageCouriers,
            Self::ManageAgency,
            Self::ManageInvites,
            Self::ViewIncidents,
            Self::ManageIncidents,
            Self::ReadAudit,
            Self::RunDiagnostics,
            Self::ApplyRetention,
            Self::ExportFleetReport,
            Self::ExportIncidentReport,
            Self::ExportAuditReport,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ViewFleetMap => "Ver mapa",
            Self::ViewRoster => "Ver couriers",
            Self::ManageCouriers => "Gestionar couriers",
            Self::ManageAgency => "Administrar agencia",
            Self::ManageInvites => "Gestionar invitaciones",
            Self::ViewIncidents => "Ver incidentes",
            Self::ManageIncidents => "Gestionar incidentes",
            Self::ReadAudit => "Leer auditoría",
            Self::RunDiagnostics => "Ejecutar diagnóstico",
            Self::ApplyRetention => "Aplicar retención",
            Self::ExportFleetReport => "Exportar reporte de flota",
            Self::ExportIncidentReport => "Exportar reporte de incidentes",
            Self::ExportAuditReport => "Exportar auditoría",
        }
    }
}

/// Single source of truth for the local permission preview.
pub fn can(role: FleetRole, action: FleetAction) -> bool {
    use FleetAction::*;
    match role {
        FleetRole::Owner => true,
        FleetRole::Dispatcher => matches!(action, ViewFleetMap | ViewRoster | ManageCouriers),
        FleetRole::Safety => matches!(
            action,
            ViewRoster | ViewIncidents | ManageIncidents | ExportIncidentReport
        ),
        FleetRole::Analyst => matches!(action, ExportFleetReport),
        FleetRole::Auditor => matches!(action, ReadAudit | RunDiagnostics | ExportAuditReport),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invite {
    pub id: u32,
    pub label: String,
    pub created_at: u64,
    pub expires_at: u64,
    pub revoked_at: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InviteStatus {
    Pending,
    Expired,
    Revoked,
}

impl InviteStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "Pendiente local",
            Self::Expired => "Vencida",
            Self::Revoked => "Revocada",
        }
    }
}

pub fn invite_status(invite: &Invite, now: u64) -> InviteStatus {
    if invite.revoked_at.is_some() {
        InviteStatus::Revoked
    } else if now >= invite.expires_at {
        InviteStatus::Expired
    } else {
        InviteStatus::Pending
    }
}

pub struct InviteDraft {
    pub label: TextEdit,
    pub error: Option<String>,
}

impl Default for InviteDraft {
    fn default() -> Self {
        Self {
            label: TextEdit::default(),
            error: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IncidentSeverity {
    Low,
    #[default]
    Medium,
    High,
    Critical,
}

impl IncidentSeverity {
    pub fn all() -> [Self; 4] {
        [Self::Low, Self::Medium, Self::High, Self::Critical]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Baja",
            Self::Medium => "Media",
            Self::High => "Alta",
            Self::Critical => "Crítica",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            "critical" => Some(Self::Critical),
            _ => None,
        }
    }

    /// Operational ordering: critical incidents sort before high, medium and low.
    pub fn rank(self) -> u8 {
        match self {
            Self::Low => 0,
            Self::Medium => 1,
            Self::High => 2,
            Self::Critical => 3,
        }
    }
}

fn node_incident_status_rank(status: &str) -> u8 {
    match status {
        "open" => 0,
        "acknowledged" | "in_progress" => 1,
        "resolved" | "dismissed" => 2,
        _ => 3,
    }
}

/// Order Fleet Node incidents by operational priority: open first, then in
/// review, then resolved; within each status critical/high severity first and
/// newest first. Ties fall back to the node id so the order stays stable.
pub fn sorted_node_incidents<'a>(
    incidents: &'a [fleet_protocol::types::Incident],
) -> Vec<&'a fleet_protocol::types::Incident> {
    let mut sorted: Vec<&fleet_protocol::types::Incident> = incidents.iter().collect();
    sorted.sort_by(|a, b| {
        node_incident_status_rank(&a.status)
            .cmp(&node_incident_status_rank(&b.status))
            .then_with(|| {
                IncidentSeverity::from_code(&b.severity)
                    .unwrap_or(IncidentSeverity::Medium)
                    .rank()
                    .cmp(
                        &IncidentSeverity::from_code(&a.severity)
                            .unwrap_or(IncidentSeverity::Medium)
                            .rank(),
                    )
            })
            .then_with(|| b.created_at.cmp(&a.created_at))
            .then_with(|| a.id.cmp(&b.id))
    });
    sorted
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IncidentCategory {
    RoadSafety,
    Customer,
    Package,
    Access,
    #[default]
    Other,
}

impl IncidentCategory {
    pub fn all() -> [Self; 5] {
        [
            Self::RoadSafety,
            Self::Customer,
            Self::Package,
            Self::Access,
            Self::Other,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::RoadSafety => "Seguridad vial",
            Self::Customer => "Cliente",
            Self::Package => "Paquete",
            Self::Access => "Acceso",
            Self::Other => "Otro",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::RoadSafety => "road_safety",
            Self::Customer => "customer",
            Self::Package => "package",
            Self::Access => "access",
            Self::Other => "other",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "road_safety" => Some(Self::RoadSafety),
            "customer" => Some(Self::Customer),
            "package" => Some(Self::Package),
            "access" => Some(Self::Access),
            "other" => Some(Self::Other),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncidentStatus {
    Open,
    Review,
    Resolved,
}

impl IncidentStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Abierto",
            Self::Review => "En revisión",
            Self::Resolved => "Resuelto",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Review => "review",
            Self::Resolved => "resolved",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "open" => Some(Self::Open),
            "review" => Some(Self::Review),
            "resolved" => Some(Self::Resolved),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IncidentFilter {
    #[default]
    All,
    Open,
    Review,
    Resolved,
}

impl IncidentFilter {
    pub fn all() -> [Self; 4] {
        [Self::All, Self::Open, Self::Review, Self::Resolved]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Todos",
            Self::Open => "Abiertos",
            Self::Review => "En revisión",
            Self::Resolved => "Resueltos",
        }
    }

    pub fn matches(self, status: IncidentStatus) -> bool {
        match self {
            Self::All => true,
            Self::Open => status == IncidentStatus::Open,
            Self::Review => status == IncidentStatus::Review,
            Self::Resolved => status == IncidentStatus::Resolved,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Incident {
    pub id: u32,
    pub courier_id: u32,
    pub severity: IncidentSeverity,
    pub category: IncidentCategory,
    pub description: String,
    pub status: IncidentStatus,
    pub created_at: u64,
    pub resolved_at: Option<u64>,
    pub resolution: String,
}

pub struct IncidentDraft {
    pub courier_id: Option<u32>,
    /// Fleet Node member id selected for a node-backed incident.
    pub courier_member: Option<String>,
    pub severity: IncidentSeverity,
    pub category: IncidentCategory,
    pub description: TextEdit,
    pub error: Option<String>,
}

impl Default for IncidentDraft {
    fn default() -> Self {
        Self {
            courier_id: None,
            courier_member: None,
            severity: IncidentSeverity::Medium,
            category: IncidentCategory::Other,
            description: TextEdit::default(),
            error: None,
        }
    }
}

pub struct IncidentResolveDraft {
    pub incident_id: u32,
    /// Fleet Node incident id when resolving a node-backed incident.
    pub node_incident_id: Option<String>,
    pub note: TextEdit,
    pub error: Option<String>,
}

pub enum IncidentModal {
    New(IncidentDraft),
    Resolve(IncidentResolveDraft),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfirmKind {
    RevokeInvite(u32),
    RevokeNodeInvite(String),
    DeleteNodeInvite(String),
    RemoveCourier(u32),
    RemoveNodeCourier(String),
    DeleteNodeCourier(String),
    ApplyRetention,
    DisableProtection,
    StartFreshAfterKeyLoss,
}

pub struct ConfirmDraft {
    pub kind: ConfirmKind,
    pub reason: TextEdit,
    pub error: Option<String>,
}

impl ConfirmDraft {
    fn new(kind: ConfirmKind) -> Self {
        Self {
            kind,
            reason: TextEdit::default(),
            error: None,
        }
    }
}

/// Datasets selected for a manual retention purge. Persisted with the agency
/// preferences so the admin's chosen scope survives restarts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetentionScope {
    pub locations: bool,
    pub sessions: bool,
    pub invites: bool,
    pub events: bool,
    pub audit: bool,
    pub incidents: bool,
}

impl Default for RetentionScope {
    fn default() -> Self {
        Self {
            locations: true,
            sessions: true,
            invites: true,
            events: true,
            audit: true,
            incidents: true,
        }
    }
}

impl RetentionScope {
    pub fn any(self) -> bool {
        self.locations
            || self.sessions
            || self.invites
            || self.events
            || self.audit
            || self.incidents
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn toggle(&mut self, target: RetentionTarget) {
        match target {
            RetentionTarget::Locations => self.locations = !self.locations,
            RetentionTarget::Sessions => self.sessions = !self.sessions,
            RetentionTarget::Invites => self.invites = !self.invites,
            RetentionTarget::Events => self.events = !self.events,
            RetentionTarget::Audit => self.audit = !self.audit,
            RetentionTarget::Incidents => self.incidents = !self.incidents,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetentionTarget {
    Locations,
    Sessions,
    Invites,
    Events,
    Audit,
    Incidents,
}

impl RetentionTarget {
    pub fn all() -> [Self; 6] {
        [
            Self::Locations,
            Self::Sessions,
            Self::Invites,
            Self::Events,
            Self::Audit,
            Self::Incidents,
        ]
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Locations => "locations",
            Self::Sessions => "sessions",
            Self::Invites => "invites",
            Self::Events => "events",
            Self::Audit => "audit",
            Self::Incidents => "incidents",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Locations => "Ubicaciones vencidas",
            Self::Sessions => "Sesiones y pruebas DPoP",
            Self::Invites => "Invitaciones vencidas o revocadas",
            Self::Events => "Eventos antiguos",
            Self::Audit => "Auditoría antigua",
            Self::Incidents => "Incidentes resueltos antiguos",
        }
    }

    pub fn toggle_key(self) -> &'static str {
        match self {
            Self::Locations => "agency-retention-scope-locations",
            Self::Sessions => "agency-retention-scope-sessions",
            Self::Invites => "agency-retention-scope-invites",
            Self::Events => "agency-retention-scope-events",
            Self::Audit => "agency-retention-scope-audit",
            Self::Incidents => "agency-retention-scope-incidents",
        }
    }

    pub fn local_only(self) -> bool {
        matches!(self, Self::Audit | Self::Incidents | Self::Invites)
    }

    pub fn detail(self) -> &'static str {
        match self {
            Self::Locations => "Última posición vencida o de turnos cerrados.",
            Self::Sessions => "Sesiones expiradas, replays DPoP e idempotencia vencida.",
            Self::Invites => "Invitaciones fuera de su TTL de retención.",
            Self::Events => "Feed de eventos anterior al corte de retención.",
            Self::Audit => "Eventos de auditoría anteriores al corte.",
            Self::Incidents => "Incidentes cerrados anteriores al corte.",
        }
    }

    pub fn enabled(self, scope: RetentionScope) -> bool {
        match self {
            Self::Locations => scope.locations,
            Self::Sessions => scope.sessions,
            Self::Invites => scope.invites,
            Self::Events => scope.events,
            Self::Audit => scope.audit,
            Self::Incidents => scope.incidents,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetentionPolicy {
    pub audit_days: u32,
    pub incident_days: u32,
    pub last_applied_at: Option<u64>,
    pub last_removed: u32,
}

impl Default for RetentionPolicy {
    fn default() -> Self {
        Self {
            audit_days: 180,
            incident_days: 90,
            last_applied_at: None,
            last_removed: 0,
        }
    }
}

impl RetentionPolicy {
    pub fn is_default(&self) -> bool {
        self.audit_days == 180
            && self.incident_days == 90
            && self.last_applied_at.is_none()
            && self.last_removed == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportKind {
    Fleet,
    Incidents,
    Audit,
}

impl ReportKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fleet => "Reporte de flota",
            Self::Incidents => "Reporte de incidentes",
            Self::Audit => "Auditoría",
        }
    }

    pub fn action(self) -> FleetAction {
        match self {
            Self::Fleet => FleetAction::ExportFleetReport,
            Self::Incidents => FleetAction::ExportIncidentReport,
            Self::Audit => FleetAction::ExportAuditReport,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditAction {
    InviteCreate,
    InviteRevoke,
    IncidentCreate,
    IncidentReview,
    IncidentResolve,
    ReportExport,
    RetentionPolicy,
    RetentionApply,
    DiagnosticsRun,
    RoleView,
    CourierAdd,
    CourierRemove,
    AgencyRename,
    SampleLoad,
}

impl AuditAction {
    pub fn code(self) -> &'static str {
        match self {
            Self::InviteCreate => "invite.create",
            Self::InviteRevoke => "invite.revoke",
            Self::IncidentCreate => "incident.create",
            Self::IncidentReview => "incident.review",
            Self::IncidentResolve => "incident.resolve",
            Self::ReportExport => "report.export",
            Self::RetentionPolicy => "retention.policy",
            Self::RetentionApply => "retention.apply",
            Self::DiagnosticsRun => "diagnostics.run",
            Self::RoleView => "role.view",
            Self::CourierAdd => "courier.add",
            Self::CourierRemove => "courier.remove",
            Self::AgencyRename => "agency.rename",
            Self::SampleLoad => "sample.load",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::InviteCreate => "Invitación creada",
            Self::InviteRevoke => "Invitación revocada",
            Self::IncidentCreate => "Incidente creado",
            Self::IncidentReview => "Incidente en revisión",
            Self::IncidentResolve => "Incidente resuelto",
            Self::ReportExport => "Reporte exportado",
            Self::RetentionPolicy => "Política de retención",
            Self::RetentionApply => "Retención aplicada",
            Self::DiagnosticsRun => "Diagnóstico local",
            Self::RoleView => "Vista de permisos",
            Self::CourierAdd => "Courier agregado",
            Self::CourierRemove => "Courier quitado",
            Self::AgencyRename => "Agencia renombrada",
            Self::SampleLoad => "Flota de ejemplo",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "invite.create" => Some(Self::InviteCreate),
            "invite.revoke" => Some(Self::InviteRevoke),
            "incident.create" => Some(Self::IncidentCreate),
            "incident.review" => Some(Self::IncidentReview),
            "incident.resolve" => Some(Self::IncidentResolve),
            "report.export" => Some(Self::ReportExport),
            "retention.policy" => Some(Self::RetentionPolicy),
            "retention.apply" => Some(Self::RetentionApply),
            "diagnostics.run" => Some(Self::DiagnosticsRun),
            "role.view" => Some(Self::RoleView),
            "courier.add" => Some(Self::CourierAdd),
            "courier.remove" => Some(Self::CourierRemove),
            "agency.rename" => Some(Self::AgencyRename),
            "sample.load" => Some(Self::SampleLoad),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditEvent {
    pub id: u32,
    pub at: u64,
    pub actor: String,
    pub role: FleetRole,
    pub action: AuditAction,
    pub target: String,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeSnapshot {
    pub service: String,
    pub backend: String,
    pub storage: String,
    pub network: String,
    pub gps_history: String,
    pub owner_bound: bool,
    pub couriers: usize,
    pub pending_invites: usize,
    pub expired_invites: usize,
    pub revoked_invites: usize,
    pub open_incidents: usize,
    pub review_incidents: usize,
    pub resolved_incidents: usize,
    pub audit_events: usize,
    pub last_check: Option<u64>,
}

// ---------------------------------------------------------------------------
// Audit
// ---------------------------------------------------------------------------

fn actor_label(s: &State) -> String {
    if let Some(account) = &s.account {
        let email = clean_text(&account.email, 120);
        if !email.is_empty() {
            return email;
        }
    }
    if let Some(owner) = &s.agency.owner {
        let owner = clean_text(owner, 120);
        if !owner.is_empty() {
            return owner;
        }
    }
    "Administrador local".to_string()
}

pub fn record_audit(
    s: &mut State,
    action: AuditAction,
    target: impl Into<String>,
    reason: impl Into<String>,
) {
    let now = refresh_now(s);
    let actor = clean_text(&actor_label(s), AUDIT_ACTOR_MAX);
    let actor = if actor.is_empty() {
        "Administrador local".to_string()
    } else {
        actor
    };
    let target = clean_text(&target.into(), AUDIT_TARGET_MAX);
    let reason = clean_text(&reason.into(), AUDIT_REASON_MAX);
    let id = s.agency.next_audit_id.max(1);
    s.agency.next_audit_id = id.saturating_add(1);
    s.agency.audit.push(AuditEvent {
        id,
        at: now,
        actor,
        role: s.agency.role_view,
        action,
        target,
        reason,
    });
    while s.agency.audit.len() > MAX_AUDIT {
        s.agency.audit.remove(0);
    }
}

pub fn close_all_modals(s: &mut State) {
    s.agency.invite_modal = None;
    s.agency.invite_detail = None;
    s.agency.incident_modal = None;
    s.agency.incident_detail = None;
    s.agency.confirm_modal = None;
}

/// Clears operational records when the sample fleet is replaced or loaded.
/// Sequences and audit history are preserved.
pub fn clear_operational_records(s: &mut State) {
    s.agency.invites.clear();
    s.agency.incidents.clear();
    s.agency.incident_modal = None;
    s.agency.incident_detail = None;
    s.agency.incident_filter = IncidentFilter::All;
    s.agency.invite_modal = None;
    s.agency.invite_detail = None;
    s.agency.confirm_modal = None;
}

// ---------------------------------------------------------------------------
// Role view (session-only permission preview)
// ---------------------------------------------------------------------------

pub fn set_role_view(s: &mut State, role: FleetRole) -> bool {
    if s.agency.role_view != FleetRole::Owner {
        return false;
    }
    s.agency.role_view = role;
    record_audit(
        s,
        AuditAction::RoleView,
        "Vista de permisos local",
        role.label(),
    );
    true
}

pub fn exit_role_preview(s: &mut State) -> bool {
    if s.agency.role_view == FleetRole::Owner {
        return false;
    }
    s.agency.role_view = FleetRole::Owner;
    record_audit(
        s,
        AuditAction::RoleView,
        "Vista de permisos local",
        "Volver a propietario",
    );
    true
}

// ---------------------------------------------------------------------------
// Invitations
// ---------------------------------------------------------------------------

pub fn open_invite(s: &mut State) {
    if !can(s.agency.role_view, FleetAction::ManageInvites) {
        return;
    }
    s.agency.invite_detail = None;
    if !s.fleet.configured() {
        return;
    }
    s.agency.invite_modal = Some(InviteDraft::default());
}

pub fn close_invite(s: &mut State) {
    s.agency.invite_modal = None;
}

fn set_invite_error(s: &mut State, message: &str) {
    if let Some(draft) = s.agency.invite_modal.as_mut() {
        draft.error = Some(message.to_string());
    }
}

fn looks_like_phone(value: &str) -> bool {
    let digits = value.chars().filter(|c| c.is_ascii_digit()).count();
    digits >= 7
        && value
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '(' | ')' | '.' | ' '))
}

pub fn save_invite(s: &mut State) -> bool {
    if !can(s.agency.role_view, FleetAction::ManageInvites) {
        set_invite_error(s, "Sin permiso para invitaciones.");
        return false;
    }
    let now = refresh_now(s);
    let Some(label) = s
        .agency
        .invite_modal
        .as_ref()
        .map(|draft| draft.label.text.trim().to_string())
    else {
        return false;
    };
    if label.is_empty() {
        set_invite_error(s, "Ingresa una referencia.");
        return false;
    }
    if label.chars().count() > MAX_INVITE_LABEL {
        set_invite_error(s, "La referencia admite hasta 40 caracteres.");
        return false;
    }
    if label.contains('@') || looks_like_phone(&label) {
        set_invite_error(s, "Usa un alias, no un correo ni un teléfono.");
        return false;
    }
    if !s.fleet.configured() {
        set_invite_error(
            s,
            "Sin servicio: las invitaciones reales requieren Fleet Node y la app Lumon móvil.",
        );
        return false;
    }
    return match fleet_node::create_invite(s, label) {
        Ok(()) => true,
        Err(message) => {
            set_invite_error(s, &message);
            false
        }
    };
    #[allow(unreachable_code)]
    if s.agency.invites.len() >= MAX_INVITES {
        set_invite_error(s, "El límite local es de 64 invitaciones.");
        return false;
    }
    let id = s.agency.next_invite_id.max(1);
    s.agency.next_invite_id = id.saturating_add(1);
    s.agency.invites.push(Invite {
        id,
        label: label.clone(),
        created_at: now,
        expires_at: now.saturating_add(INVITE_TTL_SECS),
        revoked_at: None,
    });
    s.agency.invite_modal = None;
    record_audit(
        s,
        AuditAction::InviteCreate,
        format!("Invitación #{id}"),
        label,
    );
    true
}

pub fn open_confirm_revoke_invite(s: &mut State, id: u32) {
    if !can(s.agency.role_view, FleetAction::ManageInvites) {
        return;
    }
    let now = refresh_now(s);
    let pending = s
        .agency
        .invites
        .iter()
        .find(|invite| invite.id == id)
        .is_some_and(|invite| invite_status(invite, now) == InviteStatus::Pending);
    if pending {
        s.agency.confirm_modal = Some(ConfirmDraft::new(ConfirmKind::RevokeInvite(id)));
    }
}

pub fn open_confirm_revoke_node_invite(s: &mut State, id: &str) {
    if !can(s.agency.role_view, FleetAction::ManageInvites) {
        return;
    }
    refresh_now(s);
    let now = s.fleet.node_now_ms();
    let pending = s
        .fleet
        .invites
        .iter()
        .find(|invite| invite.id == id)
        .is_some_and(|invite| fleet_node::node_invite_status(invite, now) == "active");
    if pending {
        s.agency.confirm_modal = Some(ConfirmDraft::new(ConfirmKind::RevokeNodeInvite(
            id.to_string(),
        )));
    }
}

/// Open the read-only detail sheet for one Fleet Node invitation (pending or historical).
pub fn open_node_invite_detail(s: &mut State, id: &str) {
    if !can(s.agency.role_view, FleetAction::ManageInvites) {
        return;
    }
    refresh_now(s);
    if s.fleet.invites.iter().any(|invite| invite.id == id) {
        s.agency.invite_modal = None;
        s.agency.invite_detail = Some(id.to_string());
    }
}

pub fn close_node_invite_detail(s: &mut State) {
    s.agency.invite_detail = None;
}

pub fn open_confirm_delete_node_invite(s: &mut State, id: &str) {
    if !can(s.agency.role_view, FleetAction::ManageInvites) {
        return;
    }
    refresh_now(s);
    if s.fleet.invites.iter().any(|invite| invite.id == id) {
        s.agency.confirm_modal = Some(ConfirmDraft::new(ConfirmKind::DeleteNodeInvite(
            id.to_string(),
        )));
    }
}

pub fn revoke_invite(s: &mut State, id: u32, reason: &str) -> bool {
    if !can(s.agency.role_view, FleetAction::ManageInvites) {
        return false;
    }
    let reason = reason.trim();
    if reason.is_empty() || reason.chars().count() > MAX_REASON_CHARS {
        return false;
    }
    let now = refresh_now(s);
    let Some(invite) = s.agency.invites.iter_mut().find(|invite| invite.id == id) else {
        return false;
    };
    if invite_status(invite, now) != InviteStatus::Pending {
        return false;
    }
    invite.revoked_at = Some(now);
    record_audit(
        s,
        AuditAction::InviteRevoke,
        format!("Invitación #{id}"),
        reason,
    );
    true
}

pub fn invite_status_counts(s: &State) -> (usize, usize, usize) {
    let now = s.agency.now_epoch;
    let mut pending = 0;
    let mut expired = 0;
    let mut revoked = 0;
    for invite in &s.agency.invites {
        match invite_status(invite, now) {
            InviteStatus::Pending => pending += 1,
            InviteStatus::Expired => expired += 1,
            InviteStatus::Revoked => revoked += 1,
        }
    }
    (pending, expired, revoked)
}

// ---------------------------------------------------------------------------
// Incidents
// ---------------------------------------------------------------------------

pub fn set_incident_filter(s: &mut State, filter: IncidentFilter) {
    s.agency.incident_filter = filter;
}

pub fn open_incident_detail(s: &mut State, id: &str) {
    if !can(s.agency.role_view, FleetAction::ViewIncidents) {
        return;
    }
    if s.fleet.incidents.iter().any(|incident| incident.id == id) {
        s.agency.incident_detail = Some(id.to_string());
        s.agency.incident_modal = None;
        s.agency.confirm_modal = None;
    }
}

pub fn close_incident_detail(s: &mut State) {
    s.agency.incident_detail = None;
}

pub fn open_new_incident(s: &mut State) {
    if !can(s.agency.role_view, FleetAction::ManageIncidents) {
        return;
    }
    s.agency.incident_detail = None;
    if s.fleet.configured() {
        let first = s.fleet.couriers.first().map(|c| c.member.id.clone());
        s.agency.incident_modal = Some(IncidentModal::New(IncidentDraft {
            courier_member: first,
            ..IncidentDraft::default()
        }));
        return;
    }
    let Some(first) = s.agency.couriers.first().map(|courier| courier.id) else {
        return;
    };
    s.agency.incident_modal = Some(IncidentModal::New(IncidentDraft {
        courier_id: Some(first),
        ..IncidentDraft::default()
    }));
}

pub fn close_incident(s: &mut State) {
    s.agency.incident_modal = None;
}

fn set_incident_error(s: &mut State, message: &str) {
    if let Some(IncidentModal::New(draft)) = s.agency.incident_modal.as_mut() {
        draft.error = Some(message.to_string());
    }
}

fn set_resolve_error(s: &mut State, message: &str) {
    if let Some(IncidentModal::Resolve(draft)) = s.agency.incident_modal.as_mut() {
        draft.error = Some(message.to_string());
    }
}

pub fn save_incident(s: &mut State) -> bool {
    if !can(s.agency.role_view, FleetAction::ManageIncidents) {
        set_incident_error(s, "Sin permiso para incidentes.");
        return false;
    }
    let now = refresh_now(s);
    let Some((courier_id, courier_member, severity, category, description)) =
        s.agency.incident_modal.as_ref().and_then(|modal| match modal {
            IncidentModal::New(draft) => Some((
                draft.courier_id,
                draft.courier_member.clone(),
                draft.severity,
                draft.category,
                draft.description.text.trim().to_string(),
            )),
            IncidentModal::Resolve(_) => None,
        })
    else {
        return false;
    };
    if description.is_empty() {
        set_incident_error(s, "Describe el incidente.");
        return false;
    }
    if description.chars().count() > MAX_INCIDENT_DESCRIPTION {
        set_incident_error(s, "La descripción admite hasta 280 caracteres.");
        return false;
    }
    if s.fleet.configured() {
        if let Some(member_id) = &courier_member
            && !s.fleet.couriers.iter().any(|c| c.member.id == *member_id)
        {
            set_incident_error(s, "El courier elegido ya no existe en el Fleet Node.");
            return false;
        }
        let request = fleet_protocol::types::AdminIncidentCreateRequest {
            member_id: courier_member,
            shift_id: None,
            severity: severity.code().to_string(),
            category: category.code().to_string(),
            description,
            lat: None,
            lng: None,
            accuracy_meters: None,
        };
        return match fleet_node::create_incident(s, request) {
            Ok(()) => true,
            Err(message) => {
                set_incident_error(s, &message);
                false
            }
        };
    }
    let Some(courier_id) = courier_id else {
        set_incident_error(s, "Elige un courier.");
        return false;
    };
    if !s.agency.couriers.iter().any(|c| c.id == courier_id) {
        set_incident_error(s, "El courier elegido ya no existe.");
        return false;
    }
    if s.agency.incidents.len() >= MAX_INCIDENTS {
        set_incident_error(s, "El límite local es de 128 incidentes.");
        return false;
    }
    let id = s.agency.next_incident_id.max(1);
    s.agency.next_incident_id = id.saturating_add(1);
    s.agency.incidents.push(Incident {
        id,
        courier_id,
        severity,
        category,
        description,
        status: IncidentStatus::Open,
        created_at: now,
        resolved_at: None,
        resolution: String::new(),
    });
    s.agency.incident_modal = None;
    // Only the category label is audited; never the free-form description.
    record_audit(
        s,
        AuditAction::IncidentCreate,
        format!("Incidente #{id}"),
        category.label(),
    );
    true
}

pub fn start_incident_review(s: &mut State, id: u32) -> bool {
    if !can(s.agency.role_view, FleetAction::ManageIncidents) {
        return false;
    }
    refresh_now(s);
    let Some(incident) = s.agency.incidents.iter_mut().find(|inc| inc.id == id) else {
        return false;
    };
    if incident.status != IncidentStatus::Open {
        return false;
    }
    incident.status = IncidentStatus::Review;
    record_audit(
        s,
        AuditAction::IncidentReview,
        format!("Incidente #{id}"),
        "",
    );
    true
}

pub fn open_resolve_incident(s: &mut State, id: u32) {
    if !can(s.agency.role_view, FleetAction::ManageIncidents) {
        return;
    }
    refresh_now(s);
    let review = s
        .agency
        .incidents
        .iter()
        .find(|incident| incident.id == id)
        .is_some_and(|incident| incident.status == IncidentStatus::Review);
    if review {
        s.agency.incident_modal = Some(IncidentModal::Resolve(IncidentResolveDraft {
            incident_id: id,
            node_incident_id: None,
            note: TextEdit::default(),
            error: None,
        }));
    }
}

pub fn open_resolve_node_incident(s: &mut State, id: &str) {
    if !can(s.agency.role_view, FleetAction::ManageIncidents) {
        return;
    }
    refresh_now(s);
    let resolvable = s
        .fleet
        .incidents
        .iter()
        .find(|incident| incident.id == id)
        .is_some_and(|incident| !matches!(incident.status.as_str(), "resolved" | "dismissed"));
    if resolvable {
        s.agency.incident_detail = None;
        s.agency.incident_modal = Some(IncidentModal::Resolve(IncidentResolveDraft {
            incident_id: 0,
            node_incident_id: Some(id.to_string()),
            note: TextEdit::default(),
            error: None,
        }));
    }
}

fn node_incident_patch(
    s: &mut State,
    id: &str,
    status: &str,
    reason: Option<String>,
    kind: fleet_node::ActionKind,
) -> bool {
    if !can(s.agency.role_view, FleetAction::ManageIncidents) {
        return false;
    }
    let request = fleet_protocol::types::IncidentPatchRequest {
        status: Some(status.to_string()),
        severity: None,
        category: None,
        description: None,
        reason,
    };
    match fleet_node::patch_incident(s, id.to_string(), request, kind) {
        Ok(()) => true,
        Err(message) => {
            s.fleet.action_error = Some(message);
            false
        }
    }
}

pub fn start_node_incident_review(s: &mut State, id: &str) -> bool {
    node_incident_patch(s, id, "in_progress", None, fleet_node::ActionKind::IncidentTriage)
}

pub fn acknowledge_node_incident(s: &mut State, id: &str) -> bool {
    node_incident_patch(s, id, "acknowledged", None, fleet_node::ActionKind::IncidentTriage)
}

pub fn dismiss_node_incident(s: &mut State, id: &str) -> bool {
    node_incident_patch(s, id, "dismissed", None, fleet_node::ActionKind::IncidentTriage)
}

pub fn reopen_node_incident(s: &mut State, id: &str) -> bool {
    node_incident_patch(s, id, "open", None, fleet_node::ActionKind::IncidentTriage)
}

pub fn save_incident_resolve(s: &mut State) -> bool {
    if !can(s.agency.role_view, FleetAction::ManageIncidents) {
        set_resolve_error(s, "Sin permiso para incidentes.");
        return false;
    }
    let now = refresh_now(s);
    let Some((incident_id, node_incident_id, note)) =
        s.agency.incident_modal.as_ref().and_then(|modal| match modal {
            IncidentModal::Resolve(draft) => Some((
                draft.incident_id,
                draft.node_incident_id.clone(),
                draft.note.text.trim().to_string(),
            )),
            IncidentModal::New(_) => None,
        })
    else {
        return false;
    };
    if note.is_empty() {
        set_resolve_error(s, "Escribe una resolución.");
        return false;
    }
    if note.chars().count() > MAX_INCIDENT_RESOLUTION {
        set_resolve_error(s, "La resolución admite hasta 240 caracteres.");
        return false;
    }
    if s.fleet.configured() {
        let Some(node_id) = node_incident_id else {
            set_resolve_error(s, "El incidente del Fleet Node ya no está identificado.");
            return false;
        };
        return match fleet_node::patch_incident(
            s,
            node_id,
            fleet_protocol::types::IncidentPatchRequest {
                status: Some("resolved".to_string()),
                severity: None,
                category: None,
                description: None,
                reason: Some(note),
            },
            fleet_node::ActionKind::IncidentResolve,
        ) {
            Ok(()) => true,
            Err(message) => {
                set_resolve_error(s, &message);
                false
            }
        };
    }
    let Some(incident) = s
        .agency
        .incidents
        .iter_mut()
        .find(|incident| incident.id == incident_id)
    else {
        set_resolve_error(s, "El incidente ya no existe.");
        return false;
    };
    if incident.status != IncidentStatus::Review {
        set_resolve_error(s, "Solo se resuelven incidentes en revisión.");
        return false;
    }
    incident.status = IncidentStatus::Resolved;
    incident.resolved_at = Some(now);
    incident.resolution = note.clone();
    s.agency.incident_modal = None;
    record_audit(
        s,
        AuditAction::IncidentResolve,
        format!("Incidente #{incident_id}"),
        note,
    );
    true
}

pub fn incident_status_counts(s: &State) -> (usize, usize, usize) {
    let mut open = 0;
    let mut review = 0;
    let mut resolved = 0;
    for incident in &s.agency.incidents {
        match incident.status {
            IncidentStatus::Open => open += 1,
            IncidentStatus::Review => review += 1,
            IncidentStatus::Resolved => resolved += 1,
        }
    }
    (open, review, resolved)
}

// ---------------------------------------------------------------------------
// Reports (CSV copy, formula-injection safe)
// ---------------------------------------------------------------------------

fn dangerous_cell(value: &str) -> bool {
    if matches!(value.chars().next(), Some('\t' | '\r')) {
        return true;
    }
    let rest = value.trim_start_matches(|c: char| {
        c.is_whitespace() || matches!(c, '\u{200B}' | '\u{2060}' | '\u{FEFF}')
    });
    matches!(rest.chars().next(), Some('=' | '+' | '-' | '@'))
}

fn csv_cell(value: &str) -> String {
    let neutral = if dangerous_cell(value) {
        format!("'{value}")
    } else {
        value.to_string()
    };
    format!("\"{}\"", neutral.replace('"', "\"\""))
}

fn csv_line(cells: &[String]) -> String {
    let mut line = String::new();
    for (idx, cell) in cells.iter().enumerate() {
        if idx > 0 {
            line.push(',');
        }
        line.push_str(&csv_cell(cell));
    }
    line.push('\n');
    line
}

fn courier_name(s: &State, id: u32) -> String {
    s.agency
        .couriers
        .iter()
        .find(|courier| courier.id == id)
        .map(|courier| courier.name.clone())
        .unwrap_or_else(|| format!("Courier eliminado (#{id})"))
}

fn report_rows(s: &State, kind: ReportKind) -> (Vec<&'static str>, Vec<Vec<String>>) {
    match kind {
        ReportKind::Fleet => {
            let headers = vec![
                "courier_id",
                "name",
                "zone",
                "presence",
                "offers_accepted",
                "offers_denied",
                "offers_pending",
                "deliveries_completed",
                "acceptance_rate",
            ];
            let rows = s
                .agency
                .couriers
                .iter()
                .map(|courier| {
                    let zone = format!("{:.4},{:.4}", courier.lat, courier.lng);
                    let rate = crate::agency::acceptance_rate(courier)
                        .map(|rate| format!("{rate:.2}"))
                        .unwrap_or_default();
                    vec![
                        courier.id.to_string(),
                        courier.name.clone(),
                        zone,
                        courier.presence.label().to_string(),
                        courier.offers_accepted.to_string(),
                        courier.offers_denied.to_string(),
                        courier.offers_pending.to_string(),
                        courier.deliveries_completed.to_string(),
                        rate,
                    ]
                })
                .collect();
            (headers, rows)
        }
        ReportKind::Incidents => {
            let headers = vec![
                "incident_id",
                "courier_id",
                "courier_name",
                "severity",
                "category",
                "status",
                "description",
                "created_at",
                "resolved_at",
                "resolution",
            ];
            let rows = s
                .agency
                .incidents
                .iter()
                .map(|incident| {
                    vec![
                        incident.id.to_string(),
                        incident.courier_id.to_string(),
                        courier_name(s, incident.courier_id),
                        incident.severity.label().to_string(),
                        incident.category.label().to_string(),
                        incident.status.label().to_string(),
                        incident.description.clone(),
                        incident.created_at.to_string(),
                        incident
                            .resolved_at
                            .map(|t| t.to_string())
                            .unwrap_or_default(),
                        incident.resolution.clone(),
                    ]
                })
                .collect();
            (headers, rows)
        }
        ReportKind::Audit => {
            let headers = vec!["event_id", "at", "actor", "role", "action", "target", "reason"];
            let rows = s
                .agency
                .audit
                .iter()
                .map(|event| {
                    vec![
                        event.id.to_string(),
                        event.at.to_string(),
                        event.actor.clone(),
                        event.role.label().to_string(),
                        event.action.label().to_string(),
                        event.target.clone(),
                        event.reason.clone(),
                    ]
                })
                .collect();
            (headers, rows)
        }
    }
}

fn node_report_rows(s: &State, kind: ReportKind) -> (Vec<&'static str>, Vec<Vec<String>>) {
    let now = s.fleet.node_now_ms();
    let online = s.fleet.online();
    match kind {
        ReportKind::Fleet => {
            let headers = vec![
                "member_id",
                "label",
                "status",
                "active_shift",
                "devices",
                "active_sessions",
                "fix",
                "last_fix",
            ];
            let rows = s
                .fleet
                .couriers
                .iter()
                .map(|courier| {
                    let fix = fleet_node::courier_fix(courier, now, online);
                    let (fix_code, last_fix) = match fix {
                        fleet_node::CourierFix::Live { .. } => (
                            "live",
                            courier
                                .latest_location
                                .as_ref()
                                .map(|location| {
                                    fleet_node::format_node_timestamp(location.observed_at)
                                })
                                .unwrap_or_default(),
                        ),
                        fleet_node::CourierFix::Stale { observed_at, .. } => (
                            "stale",
                            fleet_node::format_node_timestamp(observed_at),
                        ),
                        fleet_node::CourierFix::None => ("none", String::new()),
                    };
                    vec![
                        courier.member.id.clone(),
                        fleet_node::courier_label(courier),
                        courier.member.status.clone(),
                        if courier.active_shift.is_some() {
                            "active".to_string()
                        } else {
                            "none".to_string()
                        },
                        courier.devices.len().to_string(),
                        courier.active_session_count.max(0).to_string(),
                        fix_code.to_string(),
                        last_fix,
                    ]
                })
                .collect();
            (headers, rows)
        }
        ReportKind::Incidents => {
            let headers = vec![
                "incident_id",
                "member_id",
                "severity",
                "category",
                "status",
                "description",
                "created_at",
                "updated_at",
                "resolved_at",
            ];
            let rows = s
                .fleet
                .incidents
                .iter()
                .map(|incident| {
                    vec![
                        incident.id.clone(),
                        incident.member_id.clone().unwrap_or_default(),
                        incident.severity.clone(),
                        incident.category.clone(),
                        incident.status.clone(),
                        incident.description.clone(),
                        fleet_node::format_node_timestamp(incident.created_at),
                        fleet_node::format_node_timestamp(incident.updated_at),
                        incident
                            .resolved_at
                            .map(fleet_node::format_node_timestamp)
                            .unwrap_or_default(),
                    ]
                })
                .collect();
            (headers, rows)
        }
        ReportKind::Audit => {
            let headers = vec![
                "event_id",
                "actor_id",
                "action",
                "target_id",
                "reason",
                "created_at",
            ];
            let rows = s
                .fleet
                .audit
                .iter()
                .map(|event| {
                    vec![
                        event.id.to_string(),
                        event.actor_id.clone(),
                        event.action.clone(),
                        event.target_id.clone().unwrap_or_default(),
                        event.reason.clone().unwrap_or_default(),
                        fleet_node::format_node_timestamp(event.created_at),
                    ]
                })
                .collect();
            (headers, rows)
        }
    }
}

fn node_report_columns(kind: ReportKind) -> &'static str {
    match kind {
        ReportKind::Fleet => {
            "member_id, label, status, active_shift, devices, active_sessions, fix, last_fix"
        }
        ReportKind::Incidents => {
            "incident_id, member_id, severity, category, status, description, created_at, updated_at, resolved_at"
        }
        ReportKind::Audit => "event_id, actor_id, action, target_id, reason, created_at",
    }
}

/// Summary line that always matches the active CSV header (local or node).
pub fn report_columns_for(s: &State, kind: ReportKind) -> &'static str {
    if s.fleet.configured() {
        node_report_columns(kind)
    } else {
        report_columns(kind)
    }
}

/// Pure CSV builder. No mutation, no network.
pub fn report_csv(s: &State, kind: ReportKind) -> String {
    let (headers, rows) = if s.fleet.configured() {
        node_report_rows(s, kind)
    } else {
        report_rows(s, kind)
    };
    let mut out = csv_line(
        &headers
            .into_iter()
            .map(|h| h.to_string())
            .collect::<Vec<_>>(),
    );
    for row in rows {
        out.push_str(&csv_line(&row));
    }
    out
}

pub fn report_row_count(s: &State, kind: ReportKind) -> usize {
    if s.fleet.configured() {
        match kind {
            ReportKind::Fleet => s.fleet.couriers.len(),
            ReportKind::Incidents => s.fleet.incidents.len(),
            ReportKind::Audit => s.fleet.audit.len(),
        }
    } else {
        report_rows(s, kind).1.len()
    }
}

pub fn report_columns(kind: ReportKind) -> &'static str {
    match kind {
        ReportKind::Fleet => {
            "courier_id, name, zone, presence, offers_accepted, offers_denied, offers_pending, deliveries_completed, acceptance_rate"
        }
        ReportKind::Incidents => {
            "incident_id, courier_id, courier_name, severity, category, status, description, created_at, resolved_at, resolution"
        }
        ReportKind::Audit => "event_id, at, actor, role, action, target, reason",
    }
}

/// Checks permission, records the export (label + row count only) and returns
/// the CSV for the clipboard.
pub fn export_report(s: &mut State, kind: ReportKind) -> Option<String> {
    if !can(s.agency.role_view, kind.action()) {
        return None;
    }
    let rows = report_row_count(s, kind);
    let csv = report_csv(s, kind);
    let row_label = if rows == 1 {
        "1 fila".to_string()
    } else {
        format!("{rows} filas")
    };
    record_audit(
        s,
        AuditAction::ReportExport,
        format!("{} · {row_label}", kind.label()),
        "",
    );
    Some(csv)
}

// ---------------------------------------------------------------------------
// Node status, retention, diagnostics
// ---------------------------------------------------------------------------

pub fn node_snapshot(s: &State) -> NodeSnapshot {
    if s.fleet.configured() {
        let now = s.fleet.node_now_ms();
        let (mut pending_invites, mut expired_invites, mut revoked_invites) = (0, 0, 0);
        for invite in &s.fleet.invites {
            match fleet_node::node_invite_status(invite, now) {
                "active" => pending_invites += 1,
                "expired" => expired_invites += 1,
                "revoked" => revoked_invites += 1,
                _ => {}
            }
        }
        let mut open_incidents = 0;
        let mut review_incidents = 0;
        let mut resolved_incidents = 0;
        for incident in &s.fleet.incidents {
            match incident.status.as_str() {
                "open" => open_incidents += 1,
                "acknowledged" | "in_progress" => review_incidents += 1,
                "resolved" | "dismissed" => resolved_incidents += 1,
                _ => {}
            }
        }
        let service = s
            .fleet
            .node_id
            .clone()
            .unwrap_or_else(|| "Fleet Node configurado".to_string());
        let backend = match s.fleet.base_url() {
            Some(url) => format!("REST + WebSocket · {url}"),
            None => "REST + WebSocket".to_string(),
        };
        return NodeSnapshot {
            service,
            backend,
            storage: "SQLite del nodo (solo última posición)".to_string(),
            network: "REST admin + WebSocket /fleet/v1/admin/live".to_string(),
            gps_history: "Solo última posición (sin historial)".to_string(),
            owner_bound: s.agency.owner.is_some(),
            couriers: s.fleet.couriers.len(),
            pending_invites,
            expired_invites,
            revoked_invites,
            open_incidents,
            review_incidents,
            resolved_incidents,
            audit_events: s.fleet.audit.len(),
            last_check: s.fleet.last_sync_ms.map(fleet_node::node_time_secs),
        };
    }
    let now = s.agency.now_epoch;
    let (mut pending_invites, mut expired_invites, mut revoked_invites) = (0, 0, 0);
    for invite in &s.agency.invites {
        match invite_status(invite, now) {
            InviteStatus::Pending => pending_invites += 1,
            InviteStatus::Expired => expired_invites += 1,
            InviteStatus::Revoked => revoked_invites += 1,
        }
    }
    let (open_incidents, review_incidents, resolved_incidents) = incident_status_counts(s);
    NodeSnapshot {
        service: "No instalado".to_string(),
        backend: "No configurado".to_string(),
        storage: "Archivo local de preferencias".to_string(),
        network: "Sin llamadas de red Fleet".to_string(),
        gps_history: "Sin historial GPS".to_string(),
        owner_bound: s.agency.owner.is_some(),
        couriers: s.agency.couriers.len(),
        pending_invites,
        expired_invites,
        revoked_invites,
        open_incidents,
        review_incidents,
        resolved_incidents,
        audit_events: s.agency.audit.len(),
        last_check: s.agency.diagnostics_last,
    }
}

pub fn run_diagnostics(s: &mut State) -> bool {
    if !can(s.agency.role_view, FleetAction::RunDiagnostics) {
        return false;
    }
    let now = refresh_now(s);
    s.agency.diagnostics_last = Some(now);
    if s.fleet.configured() {
        return fleet_node::request_refresh(s);
    }
    record_audit(s, AuditAction::DiagnosticsRun, "Nodo local", "");
    true
}

pub fn set_retention_days(s: &mut State, audit: Option<u32>, incident: Option<u32>) {
    if !can(s.agency.role_view, FleetAction::ApplyRetention) {
        return;
    }
    refresh_now(s);
    let new_audit = audit
        .map(|days| days.clamp(RETENTION_MIN_DAYS, RETENTION_MAX_DAYS))
        .unwrap_or(s.agency.retention.audit_days);
    let new_incident = incident
        .map(|days| days.clamp(RETENTION_MIN_DAYS, RETENTION_MAX_DAYS))
        .unwrap_or(s.agency.retention.incident_days);
    if new_audit == s.agency.retention.audit_days
        && new_incident == s.agency.retention.incident_days
    {
        return;
    }
    s.agency.retention.audit_days = new_audit;
    s.agency.retention.incident_days = new_incident;
    record_audit(
        s,
        AuditAction::RetentionPolicy,
        "Retención local",
        format!(
            "Auditoría {} días · incidentes {} días",
            new_audit, new_incident
        ),
    );
}

pub fn set_retention_scope_target(s: &mut State, target: RetentionTarget) {
    if !can(s.agency.role_view, FleetAction::ApplyRetention) {
        return;
    }
    refresh_now(s);
    s.agency.retention_scope.toggle(target);
    record_audit(
        s,
        AuditAction::RetentionPolicy,
        "Retención manual",
        format!(
            "{} · {}",
            target.label(),
            if target.enabled(s.agency.retention_scope) {
                "activada"
            } else {
                "desactivada"
            }
        ),
    );
}

fn retention_scope_has_work(s: &State) -> bool {
    let scope = s.agency.retention_scope;
    if s.fleet.configured() {
        scope.any()
    } else {
        scope.audit || scope.incidents || scope.invites
    }
}

pub fn apply_retention(s: &mut State, reason: &str) -> bool {
    if !can(s.agency.role_view, FleetAction::ApplyRetention) {
        return false;
    }
    let scope = s.agency.retention_scope;
    if !retention_scope_has_work(s) {
        return false;
    }
    if s.fleet.configured() {
        // The Fleet Node records its own `retention.applied` audit event.
        return match fleet_node::request_retention(s) {
            Ok(()) => true,
            Err(message) => {
                s.fleet.action_error = Some(message);
                false
            }
        };
    }
    let reason = reason.trim();
    if reason.is_empty() || reason.chars().count() > MAX_REASON_CHARS {
        return false;
    }
    let now = refresh_now(s);
    let audit_days = s
        .agency
        .retention
        .audit_days
        .clamp(RETENTION_MIN_DAYS, RETENTION_MAX_DAYS) as u64;
    let incident_days = s
        .agency
        .retention
        .incident_days
        .clamp(RETENTION_MIN_DAYS, RETENTION_MAX_DAYS) as u64;
    let audit_cutoff = now.saturating_sub(audit_days.saturating_mul(86_400));
    let incident_cutoff = now.saturating_sub(incident_days.saturating_mul(86_400));

    let removed_audit = if scope.audit {
        let before_audit = s.agency.audit.len();
        s.agency.audit.retain(|event| event.at >= audit_cutoff);
        before_audit - s.agency.audit.len()
    } else {
        0
    };

    let removed_incidents = if scope.incidents {
        let before_incidents = s.agency.incidents.len();
        s.agency.incidents.retain(|incident| match incident.status {
            IncidentStatus::Resolved => incident
                .resolved_at
                .map(|t| t >= incident_cutoff)
                .unwrap_or(false),
            IncidentStatus::Open | IncidentStatus::Review => true,
        });
        before_incidents - s.agency.incidents.len()
    } else {
        0
    };

    let removed_invites = if scope.invites {
        let before_invites = s.agency.invites.len();
        s.agency.invites.retain(|invite| {
            if invite_status(invite, now) == InviteStatus::Pending {
                return true;
            }
            invite.created_at >= audit_cutoff
        });
        before_invites - s.agency.invites.len()
    } else {
        0
    };

    let removed = (removed_audit + removed_incidents + removed_invites) as u32;
    s.agency.retention.last_applied_at = Some(now);
    s.agency.retention.last_removed = removed;
    record_audit(s, AuditAction::RetentionApply, "Retención local", reason);
    true
}

fn last_check_label(s: &State) -> String {
    if s.fleet.configured() {
        return match s.fleet.last_sync_ms {
            Some(ms) => format!(
                "Última sincronización: {}",
                fleet_node::format_node_timestamp(ms)
            ),
            None => "Sin sincronizar con el Fleet Node".to_string(),
        };
    }
    match s.agency.diagnostics_last {
        Some(ts) => format!("Última comprobación: {}", format_timestamp(ts)),
        None => "Sin comprobación todavía".to_string(),
    }
}

pub fn diagnostics_rows(s: &State) -> Vec<(&'static str, String)> {
    let snap = node_snapshot(s);
    let owner = if snap.owner_bound {
        s.agency
            .owner
            .clone()
            .unwrap_or_else(|| "Cuenta local".to_string())
    } else if s.fleet.configured() {
        "Token admin del entorno".to_string()
    } else {
        "Modo local".to_string()
    };
    if s.fleet.configured() {
        let retention = match s.fleet.retention_last_ms {
            Some(ms) => format!(
                "Nodo · última aplicación {} · {} eliminados",
                fleet_node::format_node_timestamp(ms),
                s.fleet.retention_deleted
            ),
            None => "Configurada en el Fleet Node".to_string(),
        };
        return vec![
            ("Cuenta propietaria", owner),
            ("Couriers", format!("{} en el nodo", snap.couriers)),
            (
                "Invitaciones",
                format!(
                    "{} · {} · {}",
                    plural(snap.pending_invites, "pendiente", "pendientes"),
                    plural(snap.expired_invites, "vencida", "vencidas"),
                    plural(snap.revoked_invites, "revocada", "revocadas")
                ),
            ),
            (
                "Incidentes",
                format!(
                    "{} · {} · {}",
                    plural(snap.open_incidents, "abierto", "abiertos"),
                    plural(snap.review_incidents, "en revisión", "en revisión"),
                    plural(snap.resolved_incidents, "resuelto", "resueltos")
                ),
            ),
            ("Auditoría", format!("{} en el nodo", snap.audit_events)),
            ("Retención", retention),
            (
                "Red Fleet",
                format!("Fleet Node · {}", s.fleet.status.detail_label()),
            ),
            ("Historial GPS", snap.gps_history),
            ("Almacenamiento", snap.storage),
            ("Última comprobación", last_check_label(s)),
        ];
    }
    vec![
        ("Cuenta propietaria", owner),
        ("Couriers", format!("{}/{}", snap.couriers, 64)),
        (
            "Invitaciones",
            format!(
                "{} · {} · {}",
                plural(snap.pending_invites, "pendiente", "pendientes"),
                plural(snap.expired_invites, "vencida", "vencidas"),
                plural(snap.revoked_invites, "revocada", "revocadas")
            ),
        ),
        (
            "Incidentes",
            format!(
                "{} · {} · {}",
                plural(snap.open_incidents, "abierto", "abiertos"),
                plural(snap.review_incidents, "en revisión", "en revisión"),
                plural(snap.resolved_incidents, "resuelto", "resueltos")
            ),
        ),
        (
            "Auditoría",
            format!("{}/{}", snap.audit_events, MAX_AUDIT),
        ),
        (
            "Retención",
            format!(
                "Auditoría {} días · incidentes {} días",
                s.agency.retention.audit_days, s.agency.retention.incident_days
            ),
        ),
        ("Red Fleet", "No usada".to_string()),
        ("Historial GPS", "Sin historial".to_string()),
        ("Almacenamiento", "Archivo local".to_string()),
        ("Última comprobación", last_check_label(s)),
    ]
}

// ---------------------------------------------------------------------------
// Generic confirmation modal actions
// ---------------------------------------------------------------------------

pub fn open_confirm_remove_courier(s: &mut State, id: u32) {
    if !can(s.agency.role_view, FleetAction::ManageCouriers) {
        return;
    }
    if !s.agency.couriers.iter().any(|courier| courier.id == id) {
        return;
    }
    s.agency.confirm_modal = Some(ConfirmDraft::new(ConfirmKind::RemoveCourier(id)));
}

pub fn open_confirm_remove_node_courier(s: &mut State, member_id: &str) {
    if !can(s.agency.role_view, FleetAction::ManageCouriers) {
        return;
    }
    let Some(courier) = s
        .fleet
        .couriers
        .iter()
        .find(|courier| courier.member.id == member_id)
    else {
        return;
    };
    if courier.member.status != "active" {
        return;
    }
    s.agency.confirm_modal = Some(ConfirmDraft::new(ConfirmKind::RemoveNodeCourier(
        member_id.to_string(),
    )));
}

/// Open the permanent-delete confirmation for an already revoked courier.
pub fn open_confirm_delete_node_courier(s: &mut State, member_id: &str) {
    if !can(s.agency.role_view, FleetAction::ManageCouriers) {
        return;
    }
    let Some(courier) = s
        .fleet
        .couriers
        .iter()
        .find(|courier| courier.member.id == member_id)
    else {
        return;
    };
    if courier.member.status != "revoked" {
        return;
    }
    s.agency.confirm_modal = Some(ConfirmDraft::new(ConfirmKind::DeleteNodeCourier(
        member_id.to_string(),
    )));
}

pub fn open_confirm_retention(s: &mut State) {
    if !can(s.agency.role_view, FleetAction::ApplyRetention) {
        return;
    }
    s.agency.confirm_modal = Some(ConfirmDraft::new(ConfirmKind::ApplyRetention));
}

pub fn close_confirm(s: &mut State) {
    s.agency.confirm_modal = None;
}

pub fn save_confirm(s: &mut State) -> bool {
    let Some(draft) = s.agency.confirm_modal.as_ref() else {
        return false;
    };
    let kind = draft.kind.clone();
    let reason = draft.reason.text.trim().to_string();
    // Node retention is applied with the server's own policy and takes no
    // operator reason, so the local reason requirement does not apply there.
    // Protection confirmations are also reason-less by design.
    let node_retention =
        matches!(&kind, ConfirmKind::ApplyRetention) && s.fleet.configured();
    let reason_optional = node_retention
        || matches!(
            &kind,
            ConfirmKind::DisableProtection | ConfirmKind::StartFreshAfterKeyLoss
        );
    if !reason_optional {
        if reason.is_empty() {
            if let Some(draft) = s.agency.confirm_modal.as_mut() {
                draft.error = Some("Ingresa un motivo.".to_string());
            }
            return false;
        }
        if reason.chars().count() > MAX_REASON_CHARS {
            if let Some(draft) = s.agency.confirm_modal.as_mut() {
                draft.error = Some("El motivo admite hasta 180 caracteres.".to_string());
            }
            return false;
        }
    }
    let keep_pending = s.fleet.configured()
        && matches!(
            &kind,
            ConfirmKind::RevokeNodeInvite(_)
                | ConfirmKind::DeleteNodeInvite(_)
                | ConfirmKind::RemoveNodeCourier(_)
                | ConfirmKind::DeleteNodeCourier(_)
                | ConfirmKind::ApplyRetention
        );
    let ok = match kind {
        ConfirmKind::RevokeInvite(id) => {
            if !can(s.agency.role_view, FleetAction::ManageInvites) {
                if let Some(draft) = s.agency.confirm_modal.as_mut() {
                    draft.error = Some("Sin permiso para revocar invitaciones.".to_string());
                }
                false
            } else if revoke_invite(s, id, &reason) {
                true
            } else {
                if let Some(draft) = s.agency.confirm_modal.as_mut() {
                    draft.error = Some("La invitación ya no está pendiente.".to_string());
                }
                false
            }
        }
        ConfirmKind::RevokeNodeInvite(id) => {
            if !can(s.agency.role_view, FleetAction::ManageInvites) {
                if let Some(draft) = s.agency.confirm_modal.as_mut() {
                    draft.error = Some("Sin permiso para revocar invitaciones.".to_string());
                }
                false
            } else {
                match fleet_node::revoke_invite(s, id, reason.clone()) {
                    Ok(()) => true,
                    Err(message) => {
                        if let Some(draft) = s.agency.confirm_modal.as_mut() {
                            draft.error = Some(message);
                        }
                        false
                    }
                }
            }
        }
        ConfirmKind::DeleteNodeInvite(id) => {
            if !can(s.agency.role_view, FleetAction::ManageInvites) {
                if let Some(draft) = s.agency.confirm_modal.as_mut() {
                    draft.error = Some("Sin permiso para eliminar invitaciones.".to_string());
                }
                false
            } else {
                match fleet_node::delete_invite(s, id, reason.clone()) {
                    Ok(()) => true,
                    Err(message) => {
                        if let Some(draft) = s.agency.confirm_modal.as_mut() {
                            draft.error = Some(message);
                        }
                        false
                    }
                }
            }
        }
        ConfirmKind::RemoveCourier(id) => {
            if !can(s.agency.role_view, FleetAction::ManageCouriers) {
                if let Some(draft) = s.agency.confirm_modal.as_mut() {
                    draft.error = Some("Sin permiso para quitar couriers.".to_string());
                }
                false
            } else if crate::agency::remove_courier_with_reason(s, id, &reason) {
                true
            } else {
                if let Some(draft) = s.agency.confirm_modal.as_mut() {
                    draft.error = Some("El courier ya no existe.".to_string());
                }
                false
            }
        }
        ConfirmKind::RemoveNodeCourier(id) => {
            if !can(s.agency.role_view, FleetAction::ManageCouriers) {
                if let Some(draft) = s.agency.confirm_modal.as_mut() {
                    draft.error = Some("Sin permiso para revocar couriers.".to_string());
                }
                false
            } else {
                match fleet_node::revoke_courier(s, id, reason.clone()) {
                    Ok(()) => true,
                    Err(message) => {
                        if let Some(draft) = s.agency.confirm_modal.as_mut() {
                            draft.error = Some(message);
                        }
                        false
                    }
                }
            }
        }
        ConfirmKind::DeleteNodeCourier(id) => {
            if !can(s.agency.role_view, FleetAction::ManageCouriers) {
                if let Some(draft) = s.agency.confirm_modal.as_mut() {
                    draft.error = Some("Sin permiso para eliminar couriers.".to_string());
                }
                false
            } else {
                match fleet_node::delete_courier(s, id, reason.clone()) {
                    Ok(()) => true,
                    Err(message) => {
                        if let Some(draft) = s.agency.confirm_modal.as_mut() {
                            draft.error = Some(message);
                        }
                        false
                    }
                }
            }
        }
        ConfirmKind::ApplyRetention => {
            if !can(s.agency.role_view, FleetAction::ApplyRetention) {
                if let Some(draft) = s.agency.confirm_modal.as_mut() {
                    draft.error = Some("Sin permiso para eliminar datos retenidos.".to_string());
                }
                false
            } else if !retention_scope_has_work(s) {
                if let Some(draft) = s.agency.confirm_modal.as_mut() {
                    draft.error =
                        Some("Selecciona al menos un conjunto de datos.".to_string());
                }
                false
            } else {
                let ok = apply_retention(s, &reason);
                if !ok
                    && let Some(error) = s.fleet.action_error.clone()
                    && let Some(draft) = s.agency.confirm_modal.as_mut()
                {
                    draft.error = Some(error);
                }
                ok
            }
        }
        ConfirmKind::DisableProtection => {
            if !can(s.agency.role_view, FleetAction::ManageAgency) {
                if let Some(draft) = s.agency.confirm_modal.as_mut() {
                    draft.error = Some("Sin permiso para cambiar la protección.".to_string());
                }
                false
            } else {
                match fleet_node::disable_protection(s) {
                    Ok(()) => true,
                    Err(message) => {
                        if let Some(draft) = s.agency.confirm_modal.as_mut() {
                            draft.error = Some(message);
                        }
                        false
                    }
                }
            }
        }
        ConfirmKind::StartFreshAfterKeyLoss => {
            if !can(s.agency.role_view, FleetAction::ManageAgency) {
                if let Some(draft) = s.agency.confirm_modal.as_mut() {
                    draft.error = Some("Sin permiso para cambiar la protección.".to_string());
                }
                false
            } else {
                match fleet_node::start_fresh_after_key_loss(s) {
                    Ok(()) => true,
                    Err(message) => {
                        if let Some(draft) = s.agency.confirm_modal.as_mut() {
                            draft.error = Some(message);
                        }
                        false
                    }
                }
            }
        }
    };
    if ok {
        if keep_pending {
            // Keep the confirmation open in a pending state until the Fleet
            // Node result arrives; ActionFailed can then surface its error in
            // the same modal and success closes it from the event handler.
            if let Some(draft) = s.agency.confirm_modal.as_mut() {
                draft.error = None;
            }
        } else {
            s.agency.confirm_modal = None;
        }
    }
    ok
}

// ---------------------------------------------------------------------------
// Scene/test fixture — seeded through the same actions so caps and audit apply
// ---------------------------------------------------------------------------

#[cfg(test)]
pub fn seed_scene_data(s: &mut State) {
    for label in [
        "Turno tarde · Andrea",
        "Refuerzo fin de semana",
        "Courier zona centro",
    ] {
        open_invite(s);
        if let Some(draft) = s.agency.invite_modal.as_mut() {
            draft.label.replace_text(label);
        }
        save_invite(s);
    }
    let now = refresh_now(s);
    if let Some(invite) = s.agency.invites.get_mut(1) {
        invite.expires_at = now.saturating_sub(60);
    }
    if let Some(id) = s.agency.invites.get(2).map(|invite| invite.id) {
        revoke_invite(s, id, "Solicitud duplicada");
    }

    let couriers: Vec<u32> = s
        .agency
        .couriers
        .iter()
        .take(3)
        .map(|courier| courier.id)
        .collect();
    if couriers.len() >= 3 {
        open_new_incident(s);
        if let Some(IncidentModal::New(draft)) = s.agency.incident_modal.as_mut() {
            draft.courier_id = Some(couriers[0]);
            draft.severity = IncidentSeverity::High;
            draft.category = IncidentCategory::RoadSafety;
            draft
                .description
                .replace_text("Cruce sin visibilidad en la ruta de la mañana.");
        }
        save_incident(s);

        open_new_incident(s);
        if let Some(IncidentModal::New(draft)) = s.agency.incident_modal.as_mut() {
            draft.courier_id = Some(couriers[1]);
            draft.severity = IncidentSeverity::Medium;
            draft.category = IncidentCategory::Customer;
            draft
                .description
                .replace_text("Cliente no contestó al llegar al punto.");
        }
        save_incident(s);
        if let Some(id) = s.agency.incidents.last().map(|incident| incident.id) {
            start_incident_review(s, id);
        }

        open_new_incident(s);
        if let Some(IncidentModal::New(draft)) = s.agency.incident_modal.as_mut() {
            draft.courier_id = Some(couriers[2]);
            draft.severity = IncidentSeverity::Low;
            draft.category = IncidentCategory::Package;
            draft
                .description
                .replace_text("Empaque reacomodado antes de entregar.");
        }
        save_incident(s);
        if let Some(id) = s.agency.incidents.last().map(|incident| incident.id) {
            start_incident_review(s, id);
            open_resolve_incident(s, id);
            if let Some(IncidentModal::Resolve(draft)) = s.agency.incident_modal.as_mut() {
                draft.note.replace_text("Se confirmó la entrega sin daños.");
            }
            save_incident_resolve(s);
        }
    }
    let _ = run_diagnostics(s);
}

// ---------------------------------------------------------------------------
// UI helpers
// ---------------------------------------------------------------------------

fn tonal_card(key: impl Into<String> + rune::IntoMemoKey, t: &Tokens) -> El {
    col()
        .key(key)
        .w_full()
        .min_w(0.0)
        .padding(merchant_ui::CARD_PAD)
        .gap(12.0)
        .radius(merchant_ui::CARD_RADIUS)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
}

fn keyed_badge(key: String, label: &str, tone: Tone, t: &Tokens) -> El {
    let (fill, fg, dot) = match tone {
        Tone::Neutral => (t.control_strong, t.text_secondary, t.text_secondary),
        Tone::Success => (t.success_soft, t.success, t.success),
        Tone::Warning => (t.warning_soft, t.warning, t.warning),
        Tone::Accent => (t.accent_soft, t.accent_text, t.accent_border),
        Tone::Danger => (t.danger_soft, t.danger, t.danger),
    };
    row()
        .key(key)
        .h(24.0)
        .px(9.0)
        .radius(12.0)
        .center_y()
        .gap(5.0)
        .shrink()
        .fill(fill)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(el().size(6.0, 6.0).radius(3.0).fill(dot))
        .child(
            text(label.to_string())
                .font(theme::CHIP_SUB)
                .color(fg)
                .truncate(),
        )
}

fn count_chip(key: String, label: String, t: &Tokens) -> El {
    row()
        .key(key)
        .h(26.0)
        .px(10.0)
        .radius(13.0)
        .center_y()
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(text(label).font(theme::CHIP_SUB).color(t.text_secondary))
}

/// DESIGN selected pill: accent_soft fill, accent_text label and accent
/// hairline border with sufficient non-text contrast (never a filled accent
/// block or accent-only border).
fn radio_pill_colors(selected: bool, t: &Tokens) -> (Color, Color, Color) {
    if selected {
        (t.accent_soft, t.accent_text, t.accent_border)
    } else {
        (t.control, t.text, t.control_border)
    }
}

fn radio_pill(
    key: String,
    label: String,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    ui::choice_pill(key, label.clone(), label, selected, t, on_press)
}

fn tx_button(
    key: String,
    label: &'static str,
    glyph: Option<&'static Icon>,
    primary: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State, &mut rune::Tx) + 'static,
) -> El {
    use crate::ui::{ButtonSize, ButtonTone, button_tx};
    let tone = if primary {
        ButtonTone::Primary
    } else {
        ButtonTone::Secondary
    };
    button_tx(
        key,
        label,
        glyph,
        tone,
        ButtonSize::Regular,
        None,
        t,
        on_press,
    )
}

fn denied_row(key: &'static str, copy: &'static str, t: &Tokens) -> El {
    row()
        .key(key)
        .w_full()
        .padding(12.0)
        .radius(12.0)
        .fill(t.control_strong)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            text(copy)
                .font(theme::CHIP_SUB)
                .color(t.text_secondary)
                .wrap(),
        )
}

fn card_header_row(
    glyph: &'static Icon,
    title: &'static str,
    trailing: Option<El>,
    t: &Tokens,
) -> El {
    let mut row = row()
        .w_full()
        .center_y()
        .gap(10.0)
        .child(merchant_ui::icon_tile(glyph, 34.0, t))
        .child(
            text(title)
                .font(theme::PANEL_TITLE)
                .color(t.text)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if let Some(trailing) = trailing {
        row = row.child(trailing);
    }
    row
}

fn field_label(label: &'static str, t: &Tokens) -> El {
    text(label).font(theme::CARD_TITLE).color(t.text)
}

fn hint(copy: impl Into<String>, t: &Tokens) -> El {
    text(copy.into())
        .font(theme::CHIP_SUB)
        .color(t.text_secondary)
        .wrap()
}

fn plural(count: usize, singular: &str, plural: &str) -> String {
    if count == 1 {
        format!("{count} {singular}")
    } else {
        format!("{count} {plural}")
    }
}

fn modal_scrim(key: &'static str, t: &Tokens, body: El) -> El {
    row()
        .key(key)
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .backdrop_blur(rune::BackdropBlur::new(10.0))
        .fill(t.scrim)
        .child(body)
}

// ---------------------------------------------------------------------------
// Invitaciones panel + modal
// ---------------------------------------------------------------------------

pub fn invites_panel(s: &State, t: &Tokens) -> El {
    if s.fleet.configured() {
        return node_invites_panel(s, t);
    }
    let can_manage = can(s.agency.role_view, FleetAction::ManageInvites);
    let mut scroll = merchant_ui::page_scroll("agency-invites-scroll").child(
        merchant_ui::page_header(
            "agency-invites-head",
            "INVITACIONES",
            "Invitaciones",
            "Couriers vinculados con QR o código desde la app Lumon móvil.",
            None,
            t,
        ),
    );
    if !can_manage {
        scroll = scroll.child(merchant_ui::empty_state(
            "agency-invites-denied",
            &LOCK_ICON,
            "Sin permiso para invitaciones",
            "Tu rol local no puede ver ni crear invitaciones. Vuelve a la vista de propietario en Administración para gestionarlas.",
            None,
            t,
        ));
        return panel_shell("panel-left", t).child(scroll);
    }
    scroll = scroll.child(merchant_ui::empty_state(
        "agency-invites-empty",
        &MAIL_ICON,
        "Sin servicio",
        "Las invitaciones requieren Fleet Node. Un courier autenticado en la app Lumon móvil canjea el QR o código.",
        Some(merchant_ui::button(
            "agency-invites-open-admin",
            "Abrir Administración",
            Some(&ACTIVITY_ICON),
            false,
            t,
            |state| state.selected = 6,
        )),
        t,
    ));
    panel_shell("panel-left", t).child(scroll)
}

/// Inline invite modal shell selector. Real invites only exist in Fleet Node
/// mode; without a node there is no local pre-invite form.
pub fn invite_modal(s: &State, t: &Tokens) -> El {
    if s.fleet.configured() {
        node_invite_modal(s, t)
    } else {
        col()
    }
}

// ---------------------------------------------------------------------------
// Fleet Node invitations panel/modal (real token + QR in memory only)
// ---------------------------------------------------------------------------

fn qr_grid(modules: &[Vec<bool>], t: &Tokens) -> El {
    let cell = 5.0;
    let runs = fleet_node::qr_runs(modules);
    let mut grid = col()
        .key("agency-invite-qr")
        .gap(0.0)
        .padding(10.0)
        .radius(14.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout();
    for (row_idx, row_runs) in runs.iter().enumerate() {
        let mut row_el = row()
            .key(format!("agency-invite-qr-row-{row_idx}"))
            .gap(0.0)
            .h(cell);
        for (dark, count) in row_runs {
            row_el = row_el.child(
                el()
                    .size(cell * *count as f32, cell)
                    .fill(if *dark { t.text } else { t.panel }),
            );
        }
        grid = grid.child(row_el);
    }
    grid
}

fn node_created_invite_card(
    created: &fleet_node::CreatedInvite,
    fleet: &fleet_node::FleetState,
    t: &Tokens,
) -> El {
    let now = fleet.node_now_ms();
    let status = fleet
        .invites
        .iter()
        .find(|invite| invite.id == created.id)
        .map(|invite| fleet_node::node_invite_status(invite, now).to_string())
        .unwrap_or_else(|| {
            if created.expires_at > now {
                "active".to_string()
            } else {
                "expired".to_string()
            }
        });
    let active = status == "active";
    let status_label = fleet_node::node_invite_status_label(&status);
    let tone = match status.as_str() {
        "active" => Tone::Warning,
        "consumed" => Tone::Success,
        "revoked" => Tone::Danger,
        _ => Tone::Neutral,
    };
    let schedule = if active {
        let left = created.expires_at.saturating_sub(now);
        format!(
            "Vence en {} min · {}",
            (left / 60_000).max(1),
            fleet_node::format_node_timestamp(created.expires_at)
        )
    } else if status == "consumed" {
        "Invitación ya consumida por un courier.".to_string()
    } else if status == "revoked" {
        "Invitación revocada; ya no es canjeable.".to_string()
    } else {
        format!(
            "Vencida · {}",
            fleet_node::format_node_timestamp(created.expires_at)
        )
    };
    let note = created
        .note
        .clone()
        .unwrap_or_else(|| "Sin referencia".to_string());
    let mut card = tonal_card("agency-invite-created", t)
        .child(card_header_row(
            &MAIL_ICON,
            "Invitación creada en el Fleet Node",
            Some(merchant_ui::badge(status_label, tone, t)),
            t,
        ))
        .child(hint(format!("#{} · {note}", fleet_node::short_id(&created.id)), t))
        .child(hint(schedule, t))
        .child(
            row()
                .key("agency-invite-one-time-warning")
                .w_full()
                .padding(12.0)
                .gap(8.0)
                .radius(12.0)
                .fill(t.warning_soft)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(
                    text("El código se muestra una sola vez. Vive solo en memoria; no se guarda en preferencias ni se registra. Si descartas o cierras la app, crea otra invitación.")
                        .font(theme::CHIP_SUB)
                        .color(t.warning)
                        .wrap(),
                ),
        );
    if active {
        card = card
            .child(
                row()
                    .w_full()
                    .flex_wrap()
                    .center_y()
                    .gap(14.0)
                    .child(qr_grid(&created.qr_modules, t))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(180.0)
                            .gap(8.0)
                            .child(
                                text("En la app Lumon móvil, el courier inicia sesión con su cuenta y escanea este QR o ingresa el código para vincularse a tu agencia. Sin esa sesión autenticada no se agrega.")
                                    .font(theme::CHIP_SUB)
                                    .color(t.text_secondary)
                                    .wrap(),
                            )
                            .child(
                                row()
                                    .flex_wrap()
                                    .gap(8.0)
                                    .child(tx_button(
                                        "agency-invite-copy-link".to_string(),
                                        "Copiar enlace",
                                        Some(&COPY_ICON),
                                        false,
                                        t,
                                        |state, tx| {
                                            let Some(created) = state.fleet.created_invite.as_ref() else {
                                                return;
                                            };
                                            let link = created.join_url.clone();
                                            tx.copy(link);
                                            toasts::push(
                                                state,
                                                tx,
                                                "Enlace de invitación copiado",
                                                ToastKind::Success,
                                            );
                                        },
                                    ))
                                    .child(tx_button(
                                        "agency-invite-copy-token".to_string(),
                                        "Copiar código",
                                        Some(&COPY_ICON),
                                        false,
                                        t,
                                        |state, tx| {
                                            let Some(created) = state.fleet.created_invite.as_ref() else {
                                                return;
                                            };
                                            let token = created.token.clone();
                                            tx.copy(token);
                                            toasts::push(
                                                state,
                                                tx,
                                                "Código de invitación copiado",
                                                ToastKind::Success,
                                            );
                                        },
                                    )),
                            ),
                    ),
            )
            .child(
                col()
                    .key("agency-invite-code")
                    .w_full()
                    .padding(12.0)
                    .gap(3.0)
                    .radius(12.0)
                    .fill(t.control)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .child(
                        text("CÓDIGO DE VINCULACIÓN")
                            .font(theme::EYEBROW)
                            .color(t.text_secondary),
                    )
                    .child(
                        text(created.token.clone())
                            .font(theme::CHIP_TITLE)
                            .color(t.text)
                            .wrap(),
                    ),
            );
    } else {
        card = card.child(hint(
            "La invitación ya no está activa; el código y el QR se ocultaron. Crea una nueva invitación.",
            t,
        ));
    }
    card.child(
        row().w_full().justify_end().child(merchant_ui::button(
            "agency-invite-dismiss",
            "Descartar token",
            None,
            false,
            t,
            |state| state.fleet.clear_secret(),
        )),
    )
}

fn node_invites_panel(s: &State, t: &Tokens) -> El {
    let can_manage = can(s.agency.role_view, FleetAction::ManageInvites);
    let fleet = &s.fleet;
    let now = fleet.node_now_ms();
    let mut pending = 0usize;
    let mut expired = 0usize;
    let mut revoked = 0usize;
    let mut consumed = 0usize;
    for invite in &fleet.invites {
        match fleet_node::node_invite_status(invite, now) {
            "active" => pending += 1,
            "expired" => expired += 1,
            "revoked" => revoked += 1,
            "consumed" => consumed += 1,
            _ => {}
        }
    }
    let mut scroll = merchant_ui::page_scroll("agency-invites-scroll");
    let header_action = if can_manage {
        Some(merchant_ui::button(
            "agency-invites-new",
            "Nueva invitación",
            Some(&MAIL_ICON),
            true,
            t,
            |state| open_invite(state),
        ))
    } else {
        None
    };
    scroll = scroll.child(merchant_ui::page_header(
        "agency-invites-head",
        "INVITACIONES",
        "Invitaciones del Fleet Node",
        "Tokens de un solo uso emitidos por el nodo; el token y el QR solo viven en memoria.",
        header_action,
        t,
    ));

    if !can_manage {
        scroll = scroll.child(merchant_ui::empty_state(
            "agency-invites-denied",
            &LOCK_ICON,
            "Sin permiso para invitaciones",
            "Tu rol local no puede ver ni crear invitaciones. Vuelve a la vista de propietario en Administración para gestionarlas.",
            None,
            t,
        ));
        return panel_shell("panel-left", t).child(scroll);
    }

    if let Some(error) = &fleet.action_error {
        scroll = scroll.child(merchant_ui::modal_error("agency-invites-error", error, t));
    }
    if !fleet.online() {
        scroll = scroll.child(keyed_info_note(
            "agency-invites-offline",
            "Sin conexión en vivo con el Fleet Node. La lista mostrada es la última conocida; crear o revocar requiere conexión.",
            t,
        ));
    }
    if fleet.action_pending == Some(fleet_node::ActionKind::InviteCreate) {
        scroll = scroll.child(keyed_info_note(
            "agency-invite-busy",
            "Creando invitación en el Fleet Node…",
            t,
        ));
    }
    scroll = scroll.child(merchant_ui::info_note(
        "Cada invitación vence a los 10 minutos y solo puede canjearla un courier autenticado en la app Lumon móvil mediante QR o código. El código se muestra una sola vez y vive solo en memoria.",
        t,
    ));

    if let Some(created) = fleet.created_invite.as_ref() {
        scroll = scroll.child(node_created_invite_card(created, fleet, t));
    }

    scroll = scroll.child(
        row()
            .key("agency-invites-summary")
            .w_full()
            .flex_wrap()
            .gap(8.0)
            .child(count_chip(
                "agency-invite-chip-pending".to_string(),
                plural(pending, "pendiente", "pendientes"),
                t,
            ))
            .child(count_chip(
                "agency-invite-chip-consumed".to_string(),
                plural(consumed, "consumida", "consumidas"),
                t,
            ))
            .child(count_chip(
                "agency-invite-chip-expired".to_string(),
                plural(expired, "vencida", "vencidas"),
                t,
            ))
            .child(count_chip(
                "agency-invite-chip-revoked".to_string(),
                plural(revoked, "revocada", "revocadas"),
                t,
            )),
    );

    if !fleet.rest_loaded {
        scroll = scroll.child(node_invites_empty_or_loading(s, t));
        return panel_shell("panel-left", t).child(scroll);
    }
    if fleet.invites.is_empty() {
        scroll = scroll.child(merchant_ui::empty_state(
            "agency-invites-empty",
            &MAIL_ICON,
            "Sin invitaciones en el Fleet Node",
            "Crea una invitación de un solo uso para vincular a un courier al nodo.",
            Some(merchant_ui::button(
                "agency-invites-new",
                "Nueva invitación",
                Some(&MAIL_ICON),
                true,
                t,
                |state| open_invite(state),
            )),
            t,
        ));
        return panel_shell("panel-left", t).child(scroll);
    }

    let mut list = col().key("agency-invites-list").w_full().gap(10.0);
    for (idx, invite) in fleet.invites.iter().enumerate() {
        let status = fleet_node::node_invite_status(invite, now);
        let tone = match status {
            "active" => Tone::Warning,
            "consumed" => Tone::Success,
            "revoked" => Tone::Danger,
            _ => Tone::Neutral,
        };
        let schedule = match status {
            "active" => {
                let left = invite.expires_at.saturating_sub(now);
                format!(
                    "Creada {} · vence en {} min",
                    fleet_node::format_node_timestamp(invite.created_at),
                    (left / 60_000).max(1)
                )
            }
            "consumed" => format!(
                "Creada {} · consumida {}",
                fleet_node::format_node_timestamp(invite.created_at),
                invite
                    .consumed_at
                    .map(fleet_node::format_node_timestamp)
                    .unwrap_or_else(|| "recientemente".to_string())
            ),
            "revoked" => format!(
                "Creada {} · revocada {}",
                fleet_node::format_node_timestamp(invite.created_at),
                invite
                    .revoked_at
                    .map(fleet_node::format_node_timestamp)
                    .unwrap_or_else(|| "recientemente".to_string())
            ),
            _ => format!(
                "Creada {} · vencida {}",
                fleet_node::format_node_timestamp(invite.created_at),
                fleet_node::format_node_timestamp(invite.expires_at)
            ),
        };
        let note = invite
            .note
            .clone()
            .filter(|note| !note.trim().is_empty())
            .unwrap_or_else(|| "Sin referencia".to_string());
        let mut card = tonal_card(format!("agency-invite-{idx}"), t).child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(note)
                                .font(theme::CARD_TITLE)
                                .color(t.text)
                                .truncate(),
                        )
                        .child(
                            text(format!("#{}", fleet_node::short_id(&invite.id)))
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary),
                        ),
                )
                .child(keyed_badge(
                    format!("agency-invite-status-{idx}"),
                    fleet_node::node_invite_status_label(status),
                    tone,
                    t,
                )),
        );
        card = card.child(hint(schedule, t));
        if let Some(member) = &invite.consumed_by_member_id {
            card = card.child(hint(
                format!("Vinculada a Courier {}", fleet_node::short_id(member)),
                t,
            ));
        }
        if can_manage {
            let detail_id = invite.id.clone();
            let mut actions = row()
                .w_full()
                .justify_end()
                .flex_wrap()
                .gap(8.0)
                .child(merchant_ui::button(
                    format!("agency-invite-details-{idx}"),
                    "Ver detalles",
                    None,
                    false,
                    t,
                    move |state| open_node_invite_detail(state, &detail_id),
                ));
            if status == "active" {
                let revoke_id = invite.id.clone();
                actions = actions.child(merchant_ui::button(
                    format!("agency-invite-revoke-{idx}"),
                    "Revocar",
                    None,
                    false,
                    t,
                    move |state| open_confirm_revoke_node_invite(state, &revoke_id),
                ));
            }
            card = card.child(actions);
        }
        list = list.child(card);
    }
    scroll = scroll.child(list);
    panel_shell("panel-left", t).child(scroll)
}

fn node_invites_empty_or_loading(s: &State, t: &Tokens) -> El {
    let failed = matches!(s.fleet.status, FleetStatus::Error(_)) || s.fleet.rest_error.is_some();
    let key = if failed {
        "agency-node-invites-error"
    } else {
        "agency-node-invites-loading"
    };
    if failed {
        merchant_ui::empty_state(
            key,
            &MAIL_ICON,
            "Sin conexión con el Fleet Node",
            "No se pudieron cargar las invitaciones del nodo. Comprueba la conexión en Administración.",
            None,
            t,
        )
    } else {
        merchant_ui::empty_state(
            key,
            &MAIL_ICON,
            "Cargando invitaciones del Fleet Node",
            "Esperando la respuesta del nodo.",
            None,
            t,
        )
    }
}

/// Read-only detail modal for one Fleet Node invitation. It never shows or
/// claims to recover the one-time token/QR: the node only stores its hash.
pub fn invite_detail_modal(s: &State, t: &Tokens) -> El {
    let Some(id) = s.agency.invite_detail.as_deref() else {
        return col();
    };
    let now = s.fleet.node_now_ms();
    let Some(invite) = s.fleet.invites.iter().find(|invite| invite.id == id) else {
        return col();
    };
    let status = fleet_node::node_invite_status(invite, now);
    let status_label = fleet_node::node_invite_status_label(status);
    let tone = match status {
        "active" => Tone::Warning,
        "consumed" => Tone::Success,
        "revoked" => Tone::Danger,
        _ => Tone::Neutral,
    };
    let note = invite
        .note
        .clone()
        .filter(|note| !note.trim().is_empty())
        .unwrap_or_else(|| "Sin referencia".to_string());
    let expiry = if status == "active" {
        let left = invite.expires_at.saturating_sub(now);
        format!(
            "{} · vence en {} min",
            fleet_node::format_node_timestamp(invite.expires_at),
            (left / 60_000).max(1)
        )
    } else {
        fleet_node::format_node_timestamp(invite.expires_at)
    };
    let info_row = |key: &'static str, label: &str, value: String| {
        row()
            .key(key)
            .w_full()
            .justify_between()
            .gap(12.0)
            .child(
                text(label.to_string())
                    .font(theme::CHIP_SUB)
                    .color(t.text_secondary),
            )
            .child(
                text(value)
                    .font(theme::CHIP_SUB)
                    .color(t.text)
                    .wrap(),
            )
    };

    let mut body = merchant_ui::modal_shell(
        "agency-invite-detail",
        "INVITACIONES",
        "Detalle de la invitación",
        &MAIL_ICON,
        540.0,
        "agency-invite-detail-close",
        close_node_invite_detail,
        t,
    );
    body = body
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(
                    text(note.clone())
                        .font(theme::CARD_TITLE)
                        .color(t.text)
                        .wrap(),
                )
                .child(keyed_badge(
                    "agency-invite-detail-status".to_string(),
                    status_label,
                    tone,
                    t,
                )),
        )
        .child(info_row(
            "agency-invite-detail-id",
            "ID completo",
            invite.id.clone(),
        ))
        .child(info_row(
            "agency-invite-detail-created",
            "Creada",
            fleet_node::format_node_timestamp(invite.created_at),
        ))
        .child(info_row("agency-invite-detail-expires", "Vence", expiry))
        .child(info_row(
            "agency-invite-detail-consumed",
            "Consumida",
            invite
                .consumed_at
                .map(fleet_node::format_node_timestamp)
                .unwrap_or_else(|| "—".to_string()),
        ))
        .child(info_row(
            "agency-invite-detail-member",
            "Courier vinculado",
            invite
                .consumed_by_member_id
                .clone()
                .unwrap_or_else(|| "—".to_string()),
        ))
        .child(info_row(
            "agency-invite-detail-revoked",
            "Revocada",
            invite
                .revoked_at
                .map(fleet_node::format_node_timestamp)
                .unwrap_or_else(|| "—".to_string()),
        ))
        .child(info_row(
            "agency-invite-detail-creator",
            "Emitida por",
            invite.created_by.clone(),
        ))
        .child(merchant_ui::info_note(
            "El token y el QR no se pueden volver a mostrar: el Fleet Node solo guarda su hash. Si ya descartaste el código, crea una invitación nueva.",
            t,
        ));

    let mut footer = row().w_full().justify_end().flex_wrap().gap(8.0);
    footer = footer.child(merchant_ui::button(
        "agency-invite-detail-delete",
        "Eliminar",
        None,
        false,
        t,
        |state| {
            if let Some(id) = state.agency.invite_detail.take() {
                open_confirm_delete_node_invite(state, &id);
            }
        },
    ));
    if status == "active" {
        footer = footer.child(merchant_ui::button(
            "agency-invite-detail-revoke",
            "Revocar invitación",
            None,
            false,
            t,
            |state| {
                if let Some(id) = state.agency.invite_detail.take() {
                    open_confirm_revoke_node_invite(state, &id);
                }
            },
        ));
    }
    footer = footer.child(merchant_ui::button(
        "agency-invite-detail-done",
        "Cerrar",
        None,
        true,
        t,
        close_node_invite_detail,
    ));
    body = body.child(footer);
    modal_scrim("agency-invite-detail-scrim", t, body)
}

fn node_invite_modal(s: &State, t: &Tokens) -> El {
    let Some(draft) = s.agency.invite_modal.as_ref() else {
        return col();
    };
    let busy = s.fleet.action_pending == Some(fleet_node::ActionKind::InviteCreate);
    let mut body = merchant_ui::modal_shell(
        "agency-invite-form",
        "INVITACIONES",
        "Nueva invitación en el Fleet Node",
        &MAIL_ICON,
        440.0,
        "agency-invite-close",
        close_invite,
        t,
    );
    if let Some(error) = &draft.error {
        body = body.child(merchant_ui::modal_error("agency-invite-error", error, t));
    }
    if busy {
        body = body.child(keyed_info_note(
            "agency-invite-pending",
            "Creando invitación en el Fleet Node…",
            t,
        ));
    }
    body = body
        .child(merchant_ui::field(
            "agency-invite-name",
            "Referencia",
            "Ej. Turno tarde · Andrea",
            &draft.label,
            |state| {
                state
                    .agency
                    .invite_modal
                    .as_mut()
                    .map(|draft| &mut draft.label)
            },
            false,
            t,
        ))
        .child(hint(
            "Usa un alias interno; no escribas correo ni teléfono.",
            t,
        ))
        .child(merchant_ui::info_note(
            "El Fleet Node emitirá un código de un solo uso válido 10 minutos. El courier debe canjearlo con su sesión autenticada en la app Lumon móvil escaneando el QR o ingresando el código. El código y el QR se muestran una sola vez, solo en memoria.",
            t,
        ))
        .child(merchant_ui::modal_actions(
            "agency-invite-cancel",
            "Cancelar",
            close_invite,
            "agency-invite-save",
            if busy { "Creando…" } else { "Crear invitación" },
            |state| {
                let _ = save_invite(state);
            },
            t,
        ));
    modal_scrim("agency-invite-scrim", t, body)
}

// ---------------------------------------------------------------------------
// Incidentes panel + modals
// ---------------------------------------------------------------------------

fn severity_tone(severity: IncidentSeverity) -> Tone {
    match severity {
        IncidentSeverity::Low => Tone::Neutral,
        IncidentSeverity::Medium => Tone::Warning,
        IncidentSeverity::High | IncidentSeverity::Critical => Tone::Danger,
    }
}

fn incident_status_tone(status: IncidentStatus) -> Tone {
    match status {
        IncidentStatus::Open => Tone::Warning,
        IncidentStatus::Review => Tone::Accent,
        IncidentStatus::Resolved => Tone::Success,
    }
}

pub fn incidents_panel(s: &State, t: &Tokens) -> El {
    if s.fleet.configured() {
        return node_incidents_panel(s, t);
    }
    let can_view = can(s.agency.role_view, FleetAction::ViewIncidents);
    let can_manage = can(s.agency.role_view, FleetAction::ManageIncidents);
    let filter = s.agency.incident_filter;
    let (open, review, resolved) = incident_status_counts(s);

    let mut scroll = merchant_ui::page_scroll("agency-incidents-scroll");
    let header_action = if can_manage && !s.agency.couriers.is_empty() && !s.agency.incidents.is_empty()
    {
        Some(merchant_ui::button(
            "agency-incidents-new",
            "Nuevo incidente",
            Some(&SHIELD_ICON),
            true,
            t,
            |state| open_new_incident(state),
        ))
    } else {
        None
    };
    scroll = scroll.child(merchant_ui::page_header(
        "agency-incidents-head",
        "INCIDENTES",
        "Incidentes",
        "Triage local de incidentes de tu agencia.",
        header_action,
        t,
    ));

    if !can_view {
        scroll = scroll.child(merchant_ui::empty_state(
            "agency-incidents-denied",
            &LOCK_ICON,
            "Sin permiso para incidentes",
            "Tu rol local no puede ver ni gestionar incidentes. Vuelve a la vista de propietario en Administración para acceder.",
            None,
            t,
        ));
        return panel_shell("panel-left", t).child(scroll);
    }

    scroll = scroll.child(merchant_ui::info_note(
        "Datos locales. No se adjunta ubicación, GPS ni archivos. No incluyas documentos ni datos sensibles.",
        t,
    ));

    let filters = [
        (IncidentFilter::All, IncidentFilter::All.label(), open + review + resolved),
        (IncidentFilter::Open, IncidentFilter::Open.label(), open),
        (IncidentFilter::Review, IncidentFilter::Review.label(), review),
        (IncidentFilter::Resolved, IncidentFilter::Resolved.label(), resolved),
    ];
    let mut filter_row = row().w_full().flex_wrap().gap(8.0);
    for (idx, (value, label, count)) in filters.into_iter().enumerate() {
        filter_row = filter_row.child(radio_pill(
            format!("agency-incident-filter-{idx}"),
            format!("{label} ({count})"),
            filter == value,
            t,
            move |state| set_incident_filter(state, value),
        ));
    }
    scroll = scroll.child(filter_row);

    if s.agency.incidents.is_empty() {
        let action = if s.agency.couriers.is_empty() {
            Some(merchant_ui::button(
                "agency-incidents-add-courier",
                "Ir a Couriers",
                Some(&crate::icons::CUSTOMERS_ICON),
                false,
                t,
                |state| state.selected = 1,
            ))
        } else if can_manage {
            Some(merchant_ui::button(
                "agency-incidents-new",
                "Nuevo incidente",
                Some(&SHIELD_ICON),
                true,
                t,
                |state| open_new_incident(state),
            ))
        } else {
            None
        };
        scroll = scroll.child(merchant_ui::empty_state(
            "agency-incidents-empty",
            &SHIELD_ICON,
            "Sin incidentes registrados",
            "Registra un incidente de forma local para darle seguimiento. No se adjuntan ubicación, GPS ni archivos.",
            action,
            t,
        ));
        return panel_shell("panel-left", t).child(scroll);
    }

    let visible: Vec<&Incident> = s
        .agency
        .incidents
        .iter()
        .filter(|incident| filter.matches(incident.status))
        .collect();
    if visible.is_empty() {
        scroll = scroll.child(merchant_ui::empty_state(
            "agency-incidents-filter-empty",
            &SHIELD_ICON,
            "Sin incidentes en este filtro",
            "Prueba con otro estado o vuelve a ver todos los incidentes locales.",
            Some(merchant_ui::button(
                "agency-incidents-filter-all",
                "Ver todos",
                None,
                false,
                t,
                |state| set_incident_filter(state, IncidentFilter::All),
            )),
            t,
        ));
        return panel_shell("panel-left", t).child(scroll);
    }

    let now = s.agency.now_epoch;
    let mut list = col().key("agency-incidents-list").w_full().gap(10.0);
    for incident in visible.into_iter().rev() {
        let mut card = tonal_card(format!("agency-incident-{}", incident.id), t)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .gap(8.0)
                    .child(
                        text(format!("#{}", incident.id))
                            .font(theme::CARD_TITLE)
                            .color(t.text),
                    )
                    .child(
                        row()
                            .center_y()
                            .gap(6.0)
                            .child(keyed_badge(
                                format!("agency-incident-row-severity-{}", incident.id),
                                incident.severity.label(),
                                severity_tone(incident.severity),
                                t,
                            ))
                            .child(keyed_badge(
                                format!("agency-incident-row-status-{}", incident.id),
                                incident.status.label(),
                                incident_status_tone(incident.status),
                                t,
                            )),
                    ),
            )
            .child(hint(
                format!(
                    "{} · {} · {}",
                    courier_name(s, incident.courier_id),
                    incident.category.label(),
                    age_label(now, incident.created_at)
                ),
                t,
            ))
            .child(
                text(incident.description.clone())
                    .font(theme::BODY)
                    .color(t.text)
                    .wrap(),
            );

        match incident.status {
            IncidentStatus::Open => {
                if can_manage {
                    let id = incident.id;
                    card = card.child(
                        row().w_full().justify_end().child(merchant_ui::button(
                            format!("agency-incident-start-{id}"),
                            "Iniciar revisión",
                            None,
                            false,
                            t,
                            move |state| {
                                let _ = start_incident_review(state, id);
                            },
                        )),
                    );
                }
            }
            IncidentStatus::Review => {
                if can_manage {
                    let id = incident.id;
                    card = card.child(
                        row().w_full().justify_end().child(merchant_ui::button(
                            format!("agency-incident-resolve-{id}"),
                            "Resolver",
                            None,
                            false,
                            t,
                            move |state| open_resolve_incident(state, id),
                        )),
                    );
                }
            }
            IncidentStatus::Resolved => {
                let resolved_age = incident
                    .resolved_at
                    .map(|ts| age_label(now, ts))
                    .unwrap_or_else(|| "recientemente".to_string());
                card = card.child(
                    col()
                        .w_full()
                        .padding(10.0)
                        .gap(2.0)
                        .radius(12.0)
                        .fill(t.panel)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .child(
                            text(format!("Resolución · {resolved_age}"))
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary),
                        )
                        .child(
                            text(incident.resolution.clone())
                                .font(theme::CHIP_TITLE)
                                .color(t.text)
                                .wrap(),
                        ),
                );
            }
        }
        list = list.child(card);
    }
    scroll = scroll.child(list);
    panel_shell("panel-left", t).child(scroll)
}

fn node_incident_status_tone(status: &str) -> Tone {
    match status {
        "open" => Tone::Warning,
        "acknowledged" | "in_progress" => Tone::Accent,
        "resolved" => Tone::Success,
        "dismissed" => Tone::Neutral,
        _ => Tone::Neutral,
    }
}

fn node_incidents_panel(s: &State, t: &Tokens) -> El {
    let can_view = can(s.agency.role_view, FleetAction::ViewIncidents);
    let can_manage = can(s.agency.role_view, FleetAction::ManageIncidents);
    let filter = s.agency.incident_filter;
    let fleet = &s.fleet;
    let now = fleet.node_now_ms();
    let mut open = 0usize;
    let mut review = 0usize;
    let mut resolved = 0usize;
    for incident in &fleet.incidents {
        match incident.status.as_str() {
            "open" => open += 1,
            "acknowledged" | "in_progress" => review += 1,
            "resolved" | "dismissed" => resolved += 1,
            _ => {}
        }
    }
    let mut scroll = merchant_ui::page_scroll("agency-incidents-scroll");
    let header_action = if can_view && can_manage {
        Some(merchant_ui::button(
            "agency-incidents-new",
            "Nuevo incidente",
            Some(&SHIELD_ICON),
            true,
            t,
            |state| open_new_incident(state),
        ))
    } else {
        None
    };
    scroll = scroll.child(merchant_ui::page_header(
        "agency-incidents-head",
        "INCIDENTES",
        "Incidentes del Fleet Node",
        "Triage de incidentes del nodo; las descripciones no se copian a la auditoría.",
        header_action,
        t,
    ));
    if !can_view {
        scroll = scroll.child(merchant_ui::empty_state(
            "agency-incidents-denied",
            &LOCK_ICON,
            "Sin permiso para incidentes",
            "Tu rol local no puede ver ni gestionar incidentes. Vuelve a la vista de propietario en Administración para acceder.",
            None,
            t,
        ));
        return panel_shell("panel-left", t).child(scroll);
    }
    if let Some(error) = &fleet.action_error {
        scroll = scroll.child(merchant_ui::modal_error("agency-incidents-error", error, t));
    }
    if !fleet.online() {
        scroll = scroll.child(keyed_info_note(
            "agency-incidents-offline",
            "Sin conexión en vivo con el Fleet Node. La lista mostrada es la última conocida; crear o hacer triage requiere conexión.",
            t,
        ));
    }
    scroll = scroll.child(merchant_ui::info_note(
        "Datos del Fleet Node. No se adjunta ubicación, GPS ni archivos desde el escritorio. No incluyas documentos ni datos sensibles.",
        t,
    ));

    let filters = [
        (IncidentFilter::All, IncidentFilter::All.label(), open + review + resolved),
        (IncidentFilter::Open, IncidentFilter::Open.label(), open),
        (IncidentFilter::Review, IncidentFilter::Review.label(), review),
        (IncidentFilter::Resolved, IncidentFilter::Resolved.label(), resolved),
    ];
    let mut filter_row = row().w_full().flex_wrap().gap(8.0);
    for (idx, (value, label, count)) in filters.into_iter().enumerate() {
        filter_row = filter_row.child(radio_pill(
            format!("agency-incident-filter-{idx}"),
            format!("{label} ({count})"),
            filter == value,
            t,
            move |state| set_incident_filter(state, value),
        ));
    }
    scroll = scroll.child(filter_row);

    if !fleet.has_data() {
        scroll = scroll.child(merchant_ui::empty_state(
            if matches!(fleet.status, FleetStatus::Error(_)) {
                "agency-node-incidents-error"
            } else {
                "agency-node-incidents-loading"
            },
            &SHIELD_ICON,
            if matches!(fleet.status, FleetStatus::Error(_)) {
                "Sin conexión con el Fleet Node"
            } else {
                "Cargando incidentes del Fleet Node"
            },
            "Comprueba la conexión del nodo en Administración.",
            None,
            t,
        ));
        return panel_shell("panel-left", t).child(scroll);
    }
    if fleet.incidents.is_empty() {
        let action = if can_manage {
            Some(merchant_ui::button(
                "agency-incidents-new",
                "Nuevo incidente",
                Some(&SHIELD_ICON),
                true,
                t,
                |state| open_new_incident(state),
            ))
        } else {
            None
        };
        scroll = scroll.child(merchant_ui::empty_state(
            "agency-incidents-empty",
            &SHIELD_ICON,
            "Sin incidentes en el Fleet Node",
            "Crea un incidente para registrarlo y darle seguimiento en el nodo.",
            action,
            t,
        ));
        return panel_shell("panel-left", t).child(scroll);
    }
    let visible: Vec<&fleet_protocol::types::Incident> = sorted_node_incidents(&fleet.incidents)
        .into_iter()
        .filter(|incident| fleet_node::node_incident_filter_matches(filter, &incident.status))
        .collect();
    if visible.is_empty() {
        scroll = scroll.child(merchant_ui::empty_state(
            "agency-incidents-filter-empty",
            &SHIELD_ICON,
            "Sin incidentes en este filtro",
            "Prueba con otro estado o vuelve a ver todos los incidentes del nodo.",
            Some(merchant_ui::button(
                "agency-incidents-filter-all",
                "Ver todos",
                None,
                false,
                t,
                |state| set_incident_filter(state, IncidentFilter::All),
            )),
            t,
        ));
        return panel_shell("panel-left", t).child(scroll);
    }
    let mut list = col().key("agency-incidents-list").w_full().gap(10.0);
    for (idx, incident) in visible.into_iter().enumerate() {
        let status_label = fleet_node::node_incident_status_label(&incident.status);
        let severity = fleet_node::node_severity(&incident.severity);
        let courier = incident
            .member_id
            .as_deref()
            .map(|member_id| {
                fleet
                    .couriers
                    .iter()
                    .find(|courier| courier.member.id == member_id)
                    .map(fleet_node::courier_label)
                    .unwrap_or_else(|| format!("Courier {}", fleet_node::short_id(member_id)))
            })
            .unwrap_or_else(|| "Sin courier".to_string());
        let mut card = tonal_card(format!("agency-incident-{idx}"), t)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .gap(8.0)
                    .child(
                        text(format!("#{}", fleet_node::short_id(&incident.id)))
                            .font(theme::CARD_TITLE)
                            .color(t.text),
                    )
                    .child(
                        row()
                            .center_y()
                            .gap(6.0)
                            .child(keyed_badge(
                                format!("agency-incident-row-severity-{idx}"),
                                severity.label(),
                                severity_tone(severity),
                                t,
                            ))
                            .child(keyed_badge(
                                format!("agency-incident-row-status-{idx}"),
                                status_label,
                                node_incident_status_tone(&incident.status),
                                t,
                            )),
                    ),
            )
            .child(hint(
                format!(
                    "{courier} · {} · {}",
                    fleet_node::node_category_label(&incident.category),
                    age_label(
                        fleet_node::node_time_secs(now),
                        fleet_node::node_time_secs(incident.created_at)
                    )
                ),
                t,
            ))
            .child(
                text(incident.description.clone())
                    .font(theme::BODY)
                    .color(t.text)
                    .wrap(),
            );
        if let Some(resolved_at) = incident.resolved_at {
            card = card.child(hint(
                format!(
                    "{status_label} · {}",
                    fleet_node::format_node_timestamp(resolved_at)
                ),
                t,
            ));
        }
        let view_id = incident.id.clone();
        let mut actions = row()
            .w_full()
            .flex_wrap()
            .justify_end()
            .gap(6.0)
            .child(merchant_ui::button(
                format!("agency-incident-view-{idx}"),
                "Consultar",
                Some(&LIST_ICON),
                false,
                t,
                move |state| open_incident_detail(state, &view_id),
            ));
        if can_manage {
            let id = incident.id.clone();
            match incident.status.as_str() {
                "open" => {
                    let ack_id = id.clone();
                    let start_id = id.clone();
                    let resolve_id = id.clone();
                    let dismiss_id = id.clone();
                    actions = actions
                        .child(merchant_ui::button(
                            format!("agency-incident-ack-{idx}"),
                            "Reconocer",
                            None,
                            false,
                            t,
                            move |state| {
                                let _ = acknowledge_node_incident(state, &ack_id);
                            },
                        ))
                        .child(merchant_ui::button(
                            format!("agency-incident-start-{idx}"),
                            "Iniciar revisión",
                            None,
                            false,
                            t,
                            move |state| {
                                let _ = start_node_incident_review(state, &start_id);
                            },
                        ))
                        .child(merchant_ui::button(
                            format!("agency-incident-resolve-{idx}"),
                            "Resolver",
                            None,
                            false,
                            t,
                            move |state| open_resolve_node_incident(state, &resolve_id),
                        ))
                        .child(merchant_ui::button(
                            format!("agency-incident-dismiss-{idx}"),
                            "Descartar",
                            None,
                            false,
                            t,
                            move |state| {
                                let _ = dismiss_node_incident(state, &dismiss_id);
                            },
                        ));
                }
                "acknowledged" | "in_progress" => {
                    let resolve_id = id.clone();
                    let dismiss_id = id.clone();
                    if incident.status == "acknowledged" {
                        let start_id = id.clone();
                        actions = actions.child(merchant_ui::button(
                            format!("agency-incident-start-{idx}"),
                            "Iniciar revisión",
                            None,
                            false,
                            t,
                            move |state| {
                                let _ = start_node_incident_review(state, &start_id);
                            },
                        ));
                    }
                    actions = actions
                        .child(merchant_ui::button(
                            format!("agency-incident-resolve-{idx}"),
                            "Resolver",
                            None,
                            false,
                            t,
                            move |state| open_resolve_node_incident(state, &resolve_id),
                        ))
                        .child(merchant_ui::button(
                            format!("agency-incident-dismiss-{idx}"),
                            "Descartar",
                            None,
                            false,
                            t,
                            move |state| {
                                let _ = dismiss_node_incident(state, &dismiss_id);
                            },
                        ));
                }
                _ => {
                    let reopen_id = id.clone();
                    actions = actions.child(merchant_ui::button(
                        format!("agency-incident-reopen-{idx}"),
                        "Reabrir",
                        None,
                        false,
                        t,
                        move |state| {
                            let _ = reopen_node_incident(state, &reopen_id);
                        },
                    ));
                }
            }
        }
        card = card.child(actions);
        list = list.child(card);
    }
    scroll = scroll.child(list);
    panel_shell("panel-left", t).child(scroll)
}

fn node_new_incident_form(draft: &IncidentDraft, s: &State, t: &Tokens) -> El {
    let busy = s.fleet.action_pending == Some(fleet_node::ActionKind::IncidentCreate);
    let mut body = merchant_ui::modal_shell(
        "agency-incident-form",
        "INCIDENTES",
        "Nuevo incidente en el Fleet Node",
        &SHIELD_ICON,
        540.0,
        "agency-incident-close",
        close_incident,
        t,
    );
    if let Some(error) = &draft.error {
        body = body.child(merchant_ui::modal_error("agency-incident-error", error, t));
    }
    if busy {
        body = body.child(keyed_info_note(
            "agency-incident-pending",
            "Enviando incidente al Fleet Node…",
            t,
        ));
    }
    let mut courier_pills = row().w_full().flex_wrap().gap(8.0);
    courier_pills = courier_pills.child(radio_pill(
        "agency-incident-courier-none".to_string(),
        "Sin courier".to_string(),
        draft.courier_member.is_none(),
        t,
        |state| {
            if let Some(IncidentModal::New(draft)) = state.agency.incident_modal.as_mut() {
                draft.courier_member = None;
            }
        },
    ));
    for (idx, courier) in s.fleet.couriers.iter().enumerate() {
        let selected = draft.courier_member.as_deref() == Some(courier.member.id.as_str());
        let id = courier.member.id.clone();
        courier_pills = courier_pills.child(radio_pill(
            format!("agency-incident-courier-{idx}"),
            fleet_node::courier_label(courier),
            selected,
            t,
            move |state| {
                if let Some(IncidentModal::New(draft)) = state.agency.incident_modal.as_mut() {
                    draft.courier_member = Some(id.clone());
                }
            },
        ));
    }
    let mut severity_pills = row().w_full().flex_wrap().gap(8.0);
    for (idx, severity) in IncidentSeverity::all().into_iter().enumerate() {
        severity_pills = severity_pills.child(radio_pill(
            format!("agency-incident-severity-{idx}"),
            severity.label().to_string(),
            draft.severity == severity,
            t,
            move |state| {
                if let Some(IncidentModal::New(draft)) = state.agency.incident_modal.as_mut() {
                    draft.severity = severity;
                }
            },
        ));
    }
    let mut category_pills = row().w_full().flex_wrap().gap(8.0);
    for (idx, category) in IncidentCategory::all().into_iter().enumerate() {
        category_pills = category_pills.child(radio_pill(
            format!("agency-incident-category-{idx}"),
            category.label().to_string(),
            draft.category == category,
            t,
            move |state| {
                if let Some(IncidentModal::New(draft)) = state.agency.incident_modal.as_mut() {
                    draft.category = category;
                }
            },
        ));
    }
    body = body
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(field_label("Courier (opcional)", t))
                .child(courier_pills),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(field_label("Severidad", t))
                .child(severity_pills),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(field_label("Categoría", t))
                .child(category_pills),
        )
        .child(merchant_ui::field(
            "agency-incident-description",
            "Descripción",
            "Describe lo ocurrido sin datos sensibles",
            &draft.description,
            |state| match state.agency.incident_modal.as_mut() {
                Some(IncidentModal::New(draft)) => Some(&mut draft.description),
                _ => None,
            },
            true,
            t,
        ))
        .child(hint(
            "Máximo 280 caracteres. Se envía al Fleet Node sin ubicación, documentos ni archivos.",
            t,
        ))
        .child(merchant_ui::modal_actions(
            "agency-incident-cancel",
            "Cancelar",
            close_incident,
            "agency-incident-save",
            if busy { "Enviando…" } else { "Guardar incidente" },
            |state| {
                let _ = save_incident(state);
            },
            t,
        ));
    modal_scrim("agency-incident-scrim", t, body)
}

fn new_incident_form(draft: &IncidentDraft, s: &State, t: &Tokens) -> El {
    let mut body = merchant_ui::modal_shell(
        "agency-incident-form",
        "INCIDENTES",
        "Nuevo incidente",
        &SHIELD_ICON,
        540.0,
        "agency-incident-close",
        close_incident,
        t,
    );
    if let Some(error) = &draft.error {
        body = body.child(merchant_ui::modal_error(
            "agency-incident-error",
            error,
            t,
        ));
    }

    let mut courier_pills = row().w_full().flex_wrap().gap(8.0);
    for courier in &s.agency.couriers {
        let selected = draft.courier_id == Some(courier.id);
        let id = courier.id;
        let zone = format!("{:.4},{:.4}", courier.lat, courier.lng);
        courier_pills = courier_pills.child(radio_pill(
            format!("agency-incident-courier-{id}"),
            format!("{} · {zone}", courier.name),
            selected,
            t,
            move |state| {
                if let Some(IncidentModal::New(draft)) = state.agency.incident_modal.as_mut() {
                    draft.courier_id = Some(id);
                }
            },
        ));
    }

    let mut severity_pills = row().w_full().flex_wrap().gap(8.0);
    for (idx, severity) in IncidentSeverity::all().into_iter().enumerate() {
        severity_pills = severity_pills.child(radio_pill(
            format!("agency-incident-severity-{idx}"),
            severity.label().to_string(),
            draft.severity == severity,
            t,
            move |state| {
                if let Some(IncidentModal::New(draft)) = state.agency.incident_modal.as_mut() {
                    draft.severity = severity;
                }
            },
        ));
    }

    let mut category_pills = row().w_full().flex_wrap().gap(8.0);
    for (idx, category) in IncidentCategory::all().into_iter().enumerate() {
        category_pills = category_pills.child(radio_pill(
            format!("agency-incident-category-{idx}"),
            category.label().to_string(),
            draft.category == category,
            t,
            move |state| {
                if let Some(IncidentModal::New(draft)) = state.agency.incident_modal.as_mut() {
                    draft.category = category;
                }
            },
        ));
    }

    body = body
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(field_label("Courier", t))
                .child(courier_pills),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(field_label("Severidad", t))
                .child(severity_pills),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(field_label("Categoría", t))
                .child(category_pills),
        )
        .child(merchant_ui::field(
            "agency-incident-description",
            "Descripción",
            "Describe lo ocurrido sin datos sensibles",
            &draft.description,
            |state| match state.agency.incident_modal.as_mut() {
                Some(IncidentModal::New(draft)) => Some(&mut draft.description),
                _ => None,
            },
            true,
            t,
        ))
        .child(hint(
            "Máximo 280 caracteres. Sin ubicación, GPS, documentos ni archivos.",
            t,
        ))
        .child(merchant_ui::modal_actions(
            "agency-incident-cancel",
            "Cancelar",
            close_incident,
            "agency-incident-save",
            "Guardar incidente",
            |state| {
                let _ = save_incident(state);
            },
            t,
        ));
    modal_scrim("agency-incident-scrim", t, body)
}

fn resolve_incident_form(draft: &IncidentResolveDraft, node: bool, t: &Tokens) -> El {
    let mut body = merchant_ui::modal_shell(
        "agency-incident-resolve-form",
        "INCIDENTES",
        if node {
            "Resolver incidente en el Fleet Node"
        } else {
            "Resolver incidente"
        },
        &SHIELD_ICON,
        480.0,
        "agency-incident-resolve-close",
        close_incident,
        t,
    );
    if let Some(error) = &draft.error {
        body = body.child(merchant_ui::modal_error(
            "agency-incident-resolve-error",
            error,
            t,
        ));
    }
    body = body
        .child(merchant_ui::field(
            "agency-incident-resolve-note",
            "Resolución",
            "Explica cómo se cerró el incidente",
            &draft.note,
            |state| match state.agency.incident_modal.as_mut() {
                Some(IncidentModal::Resolve(draft)) => Some(&mut draft.note),
                _ => None,
            },
            true,
            t,
        ))
        .child(hint(
            "Máximo 240 caracteres. No incluyas datos sensibles.",
            t,
        ));
    if node {
        body = body.child(merchant_ui::info_note(
            "La nota se envía al Fleet Node como motivo del cierre y queda en su auditoría; no se guarda como descripción nueva.",
            t,
        ));
    }
    body = body.child(merchant_ui::modal_actions(
        "agency-incident-resolve-cancel",
        "Cancelar",
        close_incident,
        "agency-incident-resolve-save",
        "Resolver",
        |state| {
            let _ = save_incident_resolve(state);
        },
        t,
    ));
    modal_scrim("agency-incident-scrim", t, body)
}

fn incident_fact(
    key: String,
    label: &'static str,
    value: String,
    t: &Tokens,
) -> El {
    col()
        .key(key)
        .grow(1.0)
        .min_w(168.0)
        .padding(12.0)
        .gap(3.0)
        .radius(12.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(text(label).font(theme::EYEBROW).color(t.text_secondary))
        .child(text(value).font(theme::CARD_TITLE).color(t.text).wrap())
}

fn incident_timeline_step(
    key: &'static str,
    title: &'static str,
    time: String,
    detail: String,
    tone: Tone,
    t: &Tokens,
) -> El {
    let dot = match tone {
        Tone::Success => t.success,
        Tone::Warning => t.warning,
        Tone::Danger => t.danger,
        Tone::Accent => t.accent,
        Tone::Neutral => t.text_secondary,
    };
    row()
        .key(key)
        .w_full()
        .gap(10.0)
        .padding(12.0)
        .child(
            el()
                .size(10.0, 10.0)
                .radius(5.0)
                .fill(dot)
                .border(2.0, t.panel),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .gap(8.0)
                        .child(
                            text(title)
                                .font(theme::CARD_TITLE)
                                .color(t.text),
                        )
                        .child(
                            text(time)
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary),
                        ),
                )
                .child(
                    text(detail)
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary)
                        .wrap(),
                ),
        )
}

/// Premium read-only consult sheet for a Fleet Node incident. Management
/// actions stay available without leaving the detail view.
pub fn incident_detail_modal(s: &State, t: &Tokens) -> El {
    let Some(id) = s.agency.incident_detail.as_deref() else {
        return col();
    };
    let Some(incident) = s
        .fleet
        .incidents
        .iter()
        .find(|incident| incident.id == id)
        .cloned()
    else {
        return col();
    };
    let can_manage = can(s.agency.role_view, FleetAction::ManageIncidents);
    let now = s.fleet.node_now_ms();
    let status_label = fleet_node::node_incident_status_label(&incident.status);
    let severity = fleet_node::node_severity(&incident.severity);
    let courier = incident
        .member_id
        .as_deref()
        .map(|member_id| {
            s.fleet
                .couriers
                .iter()
                .find(|courier| courier.member.id == member_id)
                .map(fleet_node::courier_label)
                .unwrap_or_else(|| format!("Courier {}", fleet_node::short_id(member_id)))
        })
        .unwrap_or_else(|| "Sin courier".to_string());
    let category = fleet_node::node_category_label(&incident.category);
    let created = fleet_node::format_node_timestamp(incident.created_at);
    let updated = fleet_node::format_node_timestamp(incident.updated_at);
    let resolved = incident
        .resolved_at
        .map(fleet_node::format_node_timestamp)
        .unwrap_or_else(|| "Pendiente".to_string());
    let short = fleet_node::short_id(&incident.id);
    let age = age_label(
        fleet_node::node_time_secs(now),
        fleet_node::node_time_secs(incident.created_at),
    );

    let mut body = merchant_ui::modal_shell(
        "agency-incident-detail",
        "CONSULTAR INCIDENTE",
        format!("#{short} · {category}"),
        &SHIELD_ICON,
        600.0,
        "agency-incident-detail-x",
        close_incident_detail,
        t,
    );
    body = body.child(
        row()
            .key("agency-incident-detail-summary")
            .w_full()
            .flex_wrap()
            .center_y()
            .gap(6.0)
            .child(keyed_badge(
                "agency-incident-detail-severity".to_string(),
                severity.label(),
                severity_tone(severity),
                t,
            ))
            .child(keyed_badge(
                "agency-incident-detail-status".to_string(),
                status_label,
                node_incident_status_tone(&incident.status),
                t,
            ))
            .child(merchant_ui::meta_chip(
                &LIST_ICON,
                courier.clone(),
                t,
            ))
            .child(merchant_ui::meta_chip(&CLOCK_ICON, age, t)),
    );
    body = body.child(
        col()
            .key("agency-incident-detail-description")
            .w_full()
            .padding(14.0)
            .gap(6.0)
            .radius(14.0)
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .child(
                text(incident.description.clone())
                    .font(theme::BODY)
                    .color(t.text)
                    .wrap(),
            ),
    );

    if let (Some(lat), Some(lng)) = (incident.lat, incident.lng) {
        let accuracy = incident
            .accuracy_meters
            .map(|meters| format!(" (±{meters:.0} m)"))
            .unwrap_or_default();
        body = body.child(incident_fact(
            "agency-incident-detail-fact-location".to_string(),
            "UBICACIÓN ADJUNTA",
            format!("{lat:.5}, {lng:.5}{accuracy}"),
            t,
        ));
    }

    let resolution_tone = match incident.status.as_str() {
        "resolved" => Tone::Success,
        "dismissed" => Tone::Neutral,
        "acknowledged" | "in_progress" => Tone::Accent,
        _ => Tone::Warning,
    };
    body = body.child(
        col()
            .key("agency-incident-detail-timeline")
            .w_full()
            .gap(0.0)
            .radius(14.0)
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .child(incident_timeline_step(
                "agency-incident-detail-step-created",
                "Reportado",
                created,
                format!("Creado por {}", incident.created_by),
                Tone::Accent,
                t,
            ))
            .child(el().w_full().h(1.0).fill(t.panel_border))
            .child(incident_timeline_step(
                "agency-incident-detail-step-updated",
                "Última actualización",
                updated,
                format!("Estado actual: {status_label}"),
                resolution_tone,
                t,
            ))
            .child(el().w_full().h(1.0).fill(t.panel_border))
            .child(incident_timeline_step(
                "agency-incident-detail-step-resolved",
                "Resolución",
                resolved,
                if incident.resolved_at.is_some() {
                    "Incidente cerrado en el Fleet Node.".to_string()
                } else {
                    "Aún sin resolución registrada.".to_string()
                },
                if incident.resolved_at.is_some() {
                    Tone::Success
                } else {
                    Tone::Neutral
                },
                t,
            )),
    );

    if let Some(error) = &s.fleet.action_error {
        body = body.child(merchant_ui::modal_error(
            "agency-incident-detail-error",
            error,
            t,
        ));
    }
    if matches!(
        s.fleet.action_pending,
        Some(
            fleet_node::ActionKind::IncidentCreate
                | fleet_node::ActionKind::IncidentResolve
                | fleet_node::ActionKind::IncidentTriage
        )
    ) {
        body = body.child(keyed_info_note(
            "agency-incident-detail-pending",
            "Actualizando el incidente en el Fleet Node…",
            t,
        ));
    }

    let busy = matches!(
        s.fleet.action_pending,
        Some(
            fleet_node::ActionKind::IncidentCreate
                | fleet_node::ActionKind::IncidentResolve
                | fleet_node::ActionKind::IncidentTriage
        )
    );
    let busy_reason = busy.then_some("Actualizando en el Fleet Node…");
    if can_manage {
        let id = incident.id.clone();
        let mut actions = row().w_full().flex_wrap().justify_end().gap(8.0);
        match incident.status.as_str() {
            "open" => {
                let start_id = id.clone();
                let ack_id = id.clone();
                let resolve_id = id.clone();
                let dismiss_id = id.clone();
                actions = actions
                    .child(ui::button(
                        "agency-incident-detail-start",
                        "Iniciar revisión",
                        None,
                        ButtonTone::Primary,
                        ButtonSize::Regular,
                        busy_reason,
                        t,
                        move |state| {
                            let _ = start_node_incident_review(state, &start_id);
                        },
                    ))
                    .child(ui::button(
                        "agency-incident-detail-ack",
                        "Reconocer",
                        None,
                        ButtonTone::Secondary,
                        ButtonSize::Regular,
                        busy_reason,
                        t,
                        move |state| {
                            let _ = acknowledge_node_incident(state, &ack_id);
                        },
                    ))
                    .child(ui::button(
                        "agency-incident-detail-resolve",
                        "Resolver",
                        None,
                        ButtonTone::Secondary,
                        ButtonSize::Regular,
                        busy_reason,
                        t,
                        move |state| open_resolve_node_incident(state, &resolve_id),
                    ))
                    .child(ui::button(
                        "agency-incident-detail-dismiss",
                        "Descartar",
                        None,
                        ButtonTone::Danger,
                        ButtonSize::Regular,
                        busy_reason,
                        t,
                        move |state| {
                            let _ = dismiss_node_incident(state, &dismiss_id);
                        },
                    ));
            }
            "acknowledged" | "in_progress" => {
                let resolve_id = id.clone();
                let dismiss_id = id.clone();
                if incident.status == "acknowledged" {
                    let start_id = id.clone();
                    actions = actions.child(ui::button(
                        "agency-incident-detail-start",
                        "Iniciar revisión",
                        None,
                        ButtonTone::Primary,
                        ButtonSize::Regular,
                        busy_reason,
                        t,
                        move |state| {
                            let _ = start_node_incident_review(state, &start_id);
                        },
                    ));
                }
                actions = actions
                    .child(ui::button(
                        "agency-incident-detail-resolve",
                        "Resolver",
                        None,
                        if incident.status == "in_progress" {
                            ButtonTone::Primary
                        } else {
                            ButtonTone::Secondary
                        },
                        ButtonSize::Regular,
                        busy_reason,
                        t,
                        move |state| open_resolve_node_incident(state, &resolve_id),
                    ))
                    .child(ui::button(
                        "agency-incident-detail-dismiss",
                        "Descartar",
                        None,
                        ButtonTone::Danger,
                        ButtonSize::Regular,
                        busy_reason,
                        t,
                        move |state| {
                            let _ = dismiss_node_incident(state, &dismiss_id);
                        },
                    ));
            }
            _ => {
                let reopen_id = id.clone();
                actions = actions.child(ui::button(
                    "agency-incident-detail-reopen",
                    "Reabrir",
                    None,
                    ButtonTone::Secondary,
                    ButtonSize::Regular,
                    busy_reason,
                    t,
                    move |state| {
                        let _ = reopen_node_incident(state, &reopen_id);
                    },
                ));
            }
        }
        body = body.child(actions);
    }
    body = body.child(
        row()
            .w_full()
            .justify_end()
            .child(ui::button(
                "agency-incident-detail-close",
                "Cerrar",
                None,
                ButtonTone::Quiet,
                ButtonSize::Compact,
                None,
                t,
                |state| close_incident_detail(state),
            )),
    );

    modal_scrim("agency-incident-detail-scrim", t, body)
}

pub fn incident_modal(s: &State, t: &Tokens) -> El {
    let node = s.fleet.configured();
    match s.agency.incident_modal.as_ref() {
        Some(IncidentModal::New(draft)) => {
            if node {
                node_new_incident_form(draft, s, t)
            } else {
                new_incident_form(draft, s, t)
            }
        }
        Some(IncidentModal::Resolve(draft)) => resolve_incident_form(draft, node, t),
        None => col(),
    }
}

// ---------------------------------------------------------------------------
// Reportes panel
// ---------------------------------------------------------------------------

fn keyed_info_note(key: &'static str, copy: impl Into<String>, t: &Tokens) -> El {
    col()
        .key(key)
        .w_full()
        .child(merchant_ui::info_note(copy, t))
}

fn format_metric_duration(value: Option<f64>) -> String {
    let Some(ms) = value.filter(|value| value.is_finite() && *value >= 0.0) else {
        return "—".to_string();
    };
    let total_secs = (ms / 1000.0).round() as u64;
    if total_secs >= 3600 {
        format!("{} h {} min", total_secs / 3600, (total_secs % 3600) / 60)
    } else if total_secs >= 60 {
        format!("{} min {} s", total_secs / 60, total_secs % 60)
    } else {
        format!("{total_secs} s")
    }
}

fn format_metric_rate(value: Option<f64>) -> String {
    value
        .filter(|rate| rate.is_finite())
        .map(|rate| format!("{:.0}%", rate * 100.0))
        .unwrap_or_else(|| "—".to_string())
}

pub fn reports_panel(s: &State, t: &Tokens) -> El {
    let node = s.fleet.configured();
    let mut scroll = merchant_ui::page_scroll("agency-reports-scroll").child(
        merchant_ui::page_header(
            "agency-reports-head",
            "REPORTES",
            "Reportes",
            if node {
                "CSV desde datos del Fleet Node; se copia al portapapeles. El nodo sincroniza reportes y métricas con LUMON."
            } else {
                "CSV desde datos locales; se copia al portapapeles y no se envía a ningún servidor."
            },
            None,
            t,
        ),
    );
    scroll = scroll.child(keyed_info_note(
        "agency-report-info",
        "El CSV no incluye el recorrido GPS ni se escribe en disco. El Fleet Node replica reportes (con la ubicación precisa de cada incidente) y métricas a LUMON. Las celdas peligrosas se neutralizan.",
        t,
    ));

    let mut orders_card = tonal_card("agency-report-orders", t).child(card_header_row(
        &ACTIVITY_ICON,
        "Pedidos y entregas LUMON",
        s.fleet.order_metrics_retention_days
            .map(|days| merchant_ui::badge(format!("Retención {days} días"), Tone::Neutral, t)),
        t,
    ));
    if !node {
        orders_card = orders_card.child(hint(
            "Disponible cuando el Fleet Node está conectado y LUMON tiene la sesión iniciada.",
            t,
        ));
    } else if let Some(totals) = &s.fleet.order_metrics {
        let metric_row = |label: &str, value: String| {
            row()
                .w_full()
                .justify_between()
                .gap(8.0)
                .child(hint(label.to_string(), t))
                .child(text(value).font(theme::CHIP_SUB).color(t.text))
        };
        let rating = match (totals.rating_average, totals.rating_count) {
            (Some(avg), count) if count > 0 => format!("{avg:.2} ({count})"),
            _ => "—".to_string(),
        };
        orders_card = orders_card
            .child(hint(
                "Entregas y ofertas de LUMON atribuidas a turnos Fleet activos de esta agencia. Últimos 30 días.",
                t,
            ))
            .child(metric_row(
                "Entregas completadas",
                totals.completed_deliveries.to_string(),
            ))
            .child(metric_row(
                "Pedidos activos",
                totals.active_deliveries.to_string(),
            ))
            .child(metric_row(
                "Cancelados",
                totals.cancelled_deliveries.to_string(),
            ))
            .child(metric_row(
                "Ofertas recibidas · aceptadas",
                format!("{} · {}", totals.offers_received, totals.offers_accepted),
            ))
            .child(metric_row(
                "Tasa de aceptación",
                format_metric_rate(totals.acceptance_rate),
            ))
            .child(metric_row(
                "Aceptación → recogida",
                format_metric_duration(totals.avg_accept_to_pickup_ms),
            ))
            .child(metric_row(
                "Recogida → entrega",
                format_metric_duration(totals.avg_pickup_to_delivery_ms),
            ))
            .child(metric_row(
                "Tiempo total promedio",
                format_metric_duration(totals.avg_total_ms),
            ))
            .child(metric_row("Calificación de clientes", rating));
    } else if let Some(error) = &s.fleet.order_metrics_error {
        orders_card = orders_card.child(hint(error.clone(), t));
    } else {
        orders_card = orders_card.child(hint("Cargando métricas de pedidos desde LUMON…", t));
    }
    scroll = scroll.child(orders_card);

    let specs = [
        (
            "agency-report-fleet",
            ReportKind::Fleet,
            "Rendimiento de couriers",
            "Sin ubicación ni coordenadas.",
        ),
        (
            "agency-report-incidents",
            ReportKind::Incidents,
            "Incidentes",
            "Incluye descripción y resolución; el reporte a LUMON adjunta la ubicación precisa del incidente.",
        ),
        (
            "agency-report-audit",
            ReportKind::Audit,
            "Auditoría",
            "Actor, acción, objetivo y motivo; sin datos de ubicación.",
        ),
    ];

    for (card_key, kind, title, note) in specs {
        let rows = report_row_count(s, kind);
        let rows_label = match rows {
            1 => "1 fila".to_string(),
            n => format!("{n} filas"),
        };
        let mut card = tonal_card(card_key, t)
            .child(card_header_row(
                &DOWNLOAD_ICON,
                title,
                Some(merchant_ui::badge(
                    rows_label,
                    Tone::Neutral,
                    t,
                )),
                t,
            ))
            .child(hint(format!("Columnas: {}", report_columns_for(s, kind)), t))
            .child(hint(note, t));
        if can(s.agency.role_view, kind.action()) {
            card = card.child(
                row().w_full().justify_end().child(tx_button(
                    format!("{card_key}-copy"),
                    "Copiar CSV",
                    Some(&COPY_ICON),
                    false,
                    t,
                    move |state, tx| {
                        if let Some(csv) = export_report(state, kind) {
                            tx.copy(csv);
                            toasts::push(
                                state,
                                tx,
                                "CSV copiado al portapapeles",
                                ToastKind::Success,
                            );
                        }
                    },
                )),
            );
        } else {
            card = card.child(denied_row(
                match kind {
                    ReportKind::Fleet => "agency-report-fleet-denied",
                    ReportKind::Incidents => "agency-report-incidents-denied",
                    ReportKind::Audit => "agency-report-audit-denied",
                },
                "Sin permiso para tu rol local.",
                t,
            ));
        }
        scroll = scroll.child(card);
    }
    panel_shell("panel-left", t).child(scroll)
}

// ---------------------------------------------------------------------------
// Administración panel
// ---------------------------------------------------------------------------

fn role_pill_row(s: &State, t: &Tokens) -> El {
    let mut pills = row().w_full().flex_wrap().gap(8.0);
    for role in FleetRole::all() {
        let selected = s.agency.role_view == role;
        pills = pills.child(radio_pill(
            format!("agency-role-{}", role.code()),
            role.label().to_string(),
            selected,
            t,
            move |state| {
                let _ = set_role_view(state, role);
            },
        ));
    }
    pills
}

fn retention_preset_row(
    s: &State,
    t: &Tokens,
    audit: bool,
    enabled: bool,
) -> El {
    let presets: &[u32] = if audit {
        &AUDIT_DAY_PRESETS
    } else {
        &INCIDENT_DAY_PRESETS
    };
    let current = if audit {
        s.agency.retention.audit_days
    } else {
        s.agency.retention.incident_days
    };
    let mut pills = row().w_full().flex_wrap().gap(8.0);
    for &days in presets {
        let key = format!(
            "agency-retention-{}-{days}",
            if audit { "audit" } else { "incident" }
        );
        if enabled {
            pills = pills.child(radio_pill(
                key,
                format!("{days} días"),
                current == days,
                t,
                move |state| {
                    if audit {
                        set_retention_days(state, Some(days), None);
                    } else {
                        set_retention_days(state, None, Some(days));
                    }
                },
            ));
        } else {
            pills = pills.child(count_chip(
                key,
                format!("{days} días"),
                t,
            ));
        }
    }
    pills
}

fn retention_scope_toggles(s: &State, t: &Tokens, node: bool, enabled: bool) -> El {
    let mut list = col()
        .key("agency-retention-scopes")
        .w_full()
        .gap(8.0);
    for target in RetentionTarget::all() {
        if !node && !target.local_only() {
            continue;
        }
        let checked = target.enabled(s.agency.retention_scope);
        list = list.child(merchant_ui::toggle_row(
            target.toggle_key(),
            target.label(),
            target.detail(),
            checked,
            !enabled,
            t,
            move |state| set_retention_scope_target(state, target),
        ));
    }
    list
}

// ---------------------------------------------------------------------------
// Audit log (virtualized)
// ---------------------------------------------------------------------------

const AUDIT_ROW_H: f32 = 78.0;
const AUDIT_ROW_GAP: f32 = 8.0;
const AUDIT_ROW_STRIDE: f32 = AUDIT_ROW_H + AUDIT_ROW_GAP;
const AUDIT_VIEWPORT_H: f32 = 360.0;

fn node_audit_row(
    event: &fleet_protocol::types::AuditEvent,
    now: u64,
    t: &Tokens,
) -> El {
    let target = event
        .target_id
        .as_deref()
        .map(fleet_node::short_id)
        .filter(|target| !target.is_empty())
        .unwrap_or_else(|| "—".to_string());
    let mut entry = col()
        .key(format!("agency-audit-entry-{}", event.id))
        .w_full()
        .h(AUDIT_ROW_H)
        .padding(10.0)
        .gap(2.0)
        .radius(12.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            row()
                .w_full()
                .flex_wrap()
                .center_y()
                .gap(6.0)
                .child(
                    text(audit_action_copy(&event.action))
                        .font(theme::CARD_TITLE)
                        .color(t.text)
                        .truncate()
                        .help(event.action.clone()),
                )
                .child(
                    text(target)
                        .font(theme::CHIP_TITLE)
                        .color(t.text_secondary)
                        .truncate(),
                ),
        )
        .child(
            text(format!(
                "{} · {}",
                event.actor_id,
                age_label(now, fleet_node::node_time_secs(event.created_at))
            ))
            .font(theme::CHIP_SUB)
            .color(t.text_secondary)
            .truncate(),
        );
    if let Some(reason) = event.reason.as_deref().filter(|reason| !reason.is_empty()) {
        entry = entry.child(
            text(reason.to_string())
                .font(theme::CHIP_SUB)
                .color(t.text_secondary)
                .truncate()
                .help(reason),
        );
    }
    entry
}

fn local_audit_row(event: &AuditEvent, now: u64, t: &Tokens) -> El {
    let target = if event.target.is_empty() {
        "—".to_string()
    } else {
        event.target.clone()
    };
    let mut entry = col()
        .key(format!("agency-audit-entry-{}", event.id))
        .w_full()
        .h(AUDIT_ROW_H)
        .padding(10.0)
        .gap(2.0)
        .radius(12.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            row()
                .w_full()
                .flex_wrap()
                .center_y()
                .gap(6.0)
                .child(
                    text(event.action.label())
                        .font(theme::CARD_TITLE)
                        .color(t.text)
                        .truncate(),
                )
                .child(
                    text(target)
                        .font(theme::CHIP_TITLE)
                        .color(t.text_secondary)
                        .truncate(),
                ),
        )
        .child(
            text(format!(
                "{} · {} · {}",
                event.actor,
                event.role.label(),
                age_label(now, event.at)
            ))
            .font(theme::CHIP_SUB)
            .color(t.text_secondary)
            .truncate(),
        );
    if !event.reason.is_empty() {
        entry = entry.child(
            text(event.reason.clone())
                .font(theme::CHIP_SUB)
                .color(t.text_secondary)
                .truncate()
                .help(event.reason.clone()),
        );
    }
    entry
}

fn audit_row_slot(entry: El) -> El {
    col()
        .w_full()
        .h(AUDIT_ROW_STRIDE)
        .pb(AUDIT_ROW_GAP)
        .child(entry)
}

fn audit_viewport(list: El, t: &Tokens) -> El {
    col()
        .key("agency-audit-viewport")
        .w_full()
        .h(AUDIT_VIEWPORT_H)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(list)
}

fn admin_disclosure(
    key: &'static str,
    label: impl Into<String>,
    open: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let label = label.into();
    interactive(
        row()
            .key(key)
            .role("button")
            .label(label.clone())
            .expanded(open)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(32.0)
            .px(8.0)
            .gap(6.0)
            .radius(10.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(t.control_strong)
            .on_press(move |state: &mut State| on_press(state))
            .child(
                icon(
                    if open {
                        &crate::icons::CHEVRON_DOWN_ICON
                    } else {
                        &crate::icons::CHEVRON_RIGHT_ICON
                    },
                    13.0,
                )
                .color(t.text_secondary),
            )
            .child(text(label).font(theme::TAB_LABEL).color(t.text)),
    )
}

fn friendly_admin_status(s: &State) -> (Tone, &'static str, &'static str) {
    match s.fleet.status {
        FleetStatus::Disabled => (
            Tone::Neutral,
            "Servicio desactivado",
            "Los couriers y las invitaciones no están disponibles hasta activarlo.",
        ),
        FleetStatus::Connecting => (
            Tone::Warning,
            "Iniciando el servicio",
            "Puede tardar unos segundos.",
        ),
        FleetStatus::Online => (
            Tone::Success,
            "Servicio activo",
            "Todo listo para trabajar con tus couriers.",
        ),
        FleetStatus::Reconnecting => (
            Tone::Warning,
            "Recuperando la conexión",
            "Los datos pueden estar desactualizados.",
        ),
        FleetStatus::Error(_) => (
            Tone::Danger,
            "No se pudo conectar",
            "Revisa tu conexión e inténtalo de nuevo.",
        ),
    }
}

fn audit_action_copy(code: &str) -> String {
    match code {
        "incident.updated" => "Incidente actualizado".to_string(),
        "incident.created" => "Incidente creado".to_string(),
        "invite.created" => "Invitación creada".to_string(),
        "invite.revoked" => "Invitación revocada".to_string(),
        "invite.deleted" => "Invitación eliminada".to_string(),
        "courier.revoked" | "member.revoked" => "Acceso del courier revocado".to_string(),
        "member.deleted" => "Courier eliminado del Fleet Node".to_string(),
        "shift.started" => "Turno iniciado".to_string(),
        "shift.ended" => "Turno finalizado".to_string(),
        "retention.applied" => "Limpieza aplicada".to_string(),
        other => AuditAction::from_code(other)
            .map(|action| action.label().to_string())
            .unwrap_or_else(|| "Actividad del servicio".to_string()),
    }
}

fn admin_selected_scopes(s: &State, node: bool) -> usize {
    RetentionTarget::all()
        .into_iter()
        .filter(|target| node || target.local_only())
        .filter(|target| target.enabled(s.agency.retention_scope))
        .count()
}

pub(crate) fn security_card(s: &State, t: &Tokens) -> Option<El> {
    let view = fleet_node::protection_view(s);
    if matches!(view, fleet_node::ProtectionView::Hidden) {
        return None;
    }
    let can_manage = can(s.agency.role_view, FleetAction::ManageAgency);
    let mut card = tonal_card("agency-security-card", t)
        .child(card_header_row(&SHIELD_ICON, "Protección de datos", None, t));
    match view {
        fleet_node::ProtectionView::Hidden => return None,
        fleet_node::ProtectionView::Pending => {
            card = card.child(keyed_info_note(
                "agency-security-pending",
                "Protegiendo tus datos…",
                t,
            ));
        }
        fleet_node::ProtectionView::Checking => {
            card = card.child(hint("Comprobando el estado de la protección…", t));
        }
        fleet_node::ProtectionView::Plaintext => {
            card = card.child(hint(
                "Cifra los datos de tu flota en este equipo. Solo tu cuenta de Windows podrá abrirlos. No tienes que recordar ninguna contraseña.",
                t,
            ));
            if can_manage {
                card = card.child(
                    row().w_full().justify_end().child(tx_button(
                        "agency-security-enable".to_string(),
                        "Proteger mis datos",
                        Some(&SHIELD_ICON),
                        true,
                        t,
                        |state, tx| match fleet_node::enable_protection(state) {
                            Ok(()) => {
                                toasts::push(state, tx, "Protegiendo tus datos…", ToastKind::Info)
                            }
                            Err(message) => {
                                toasts::push(state, tx, message, ToastKind::Error)
                            }
                        },
                    )),
                );
            } else {
                card = card.child(denied_row(
                    "agency-security-denied",
                    "Sin permiso para cambiar la protección en tu vista actual.",
                    t,
                ));
            }
        }
        fleet_node::ProtectionView::Active => {
            card = card
                .child(
                    row()
                        .key("agency-security-status")
                        .w_full()
                        .flex_wrap()
                        .center_y()
                        .gap(8.0)
                        .child(keyed_badge(
                            "agency-security-badge".to_string(),
                            "Activada",
                            Tone::Success,
                            t,
                        ))
                        .child(
                            text("Tus datos están protegidos en este equipo.")
                                .font(theme::CHIP_TITLE)
                                .color(t.text)
                                .wrap()
                                .grow(1.0),
                        ),
                )
                .child(hint("Solo tu cuenta de Windows puede abrir estos datos.", t));
            if can_manage {
                card = card.child(row().w_full().justify_end().child(ui::button(
                    "agency-security-disable",
                    "Desactivar protección",
                    None,
                    ButtonTone::Secondary,
                    ButtonSize::Regular,
                    None,
                    t,
                    |state| {
                        if can(state.agency.role_view, FleetAction::ManageAgency) {
                            state.agency.confirm_modal =
                                Some(ConfirmDraft::new(ConfirmKind::DisableProtection));
                        }
                    },
                )));
            }
        }
        fleet_node::ProtectionView::KeyMissing => {
            card = card
                .child(merchant_ui::modal_error(
                    "agency-security-key-missing",
                    "Windows ya no tiene la llave de estos datos, así que no se pueden abrir.",
                    t,
                ))
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .flex_wrap()
                        .gap(8.0)
                        .child(tx_button(
                            "agency-security-retry".to_string(),
                            "Reintentar",
                            None,
                            false,
                            t,
                            |state, tx| match fleet_node::retry_key_missing(state) {
                                Ok(()) => {
                                    toasts::push(state, tx, "Abriendo tus datos…", ToastKind::Info)
                                }
                                Err(message) => {
                                    toasts::push(state, tx, message, ToastKind::Error)
                                }
                            },
                        ))
                        .child(ui::button(
                            "agency-security-fresh",
                            "Empezar de nuevo",
                            None,
                            ButtonTone::Danger,
                            ButtonSize::Regular,
                            (!can_manage)
                                .then_some("Sin permiso para cambiar la protección."),
                            t,
                            |state| {
                                if can(state.agency.role_view, FleetAction::ManageAgency) {
                                    state.agency.confirm_modal = Some(ConfirmDraft::new(
                                        ConfirmKind::StartFreshAfterKeyLoss,
                                    ));
                                }
                            },
                        )),
                );
            if !can_manage {
                card = card.child(denied_row(
                    "agency-security-denied",
                    "Sin permiso para cambiar la protección en tu vista actual.",
                    t,
                ));
            }
        }
        fleet_node::ProtectionView::Error(message) => {
            card = card
                .child(merchant_ui::modal_error(
                    "agency-security-error",
                    &message,
                    t,
                ))
                .child(
                    row().w_full().justify_end().child(tx_button(
                        "agency-security-retry".to_string(),
                        "Reintentar",
                        None,
                        false,
                        t,
                        |state, tx| match fleet_node::retry_security_action(state) {
                            Ok(()) => toasts::push(state, tx, "Comprobando…", ToastKind::Info),
                            Err(message) => toasts::push(state, tx, message, ToastKind::Error),
                        },
                    )),
                );
        }
    }
    Some(card)
}

pub fn administration_panel(s: &State, t: &Tokens) -> El {
    let node = s.fleet.configured();
    let (status_tone, status_title, status_detail) = friendly_admin_status(s);
    let header_actions = row().center_y().child(keyed_badge(
        "agency-node-badge".to_string(),
        status_title,
        status_tone,
        t,
    ));
    let mut scroll = merchant_ui::page_scroll("agency-admin-scroll").child(
        merchant_ui::page_header(
            "agency-admin-head",
            "CONTROL DE AGENCIA",
            "Administración",
            "Servicio, datos y actividad de tu agencia.",
            Some(header_actions),
            t,
        ),
    );

    if s.agency.role_view != FleetRole::Owner {
        scroll = scroll.child(
            tonal_card("agency-role-preview-banner", t)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .gap(10.0)
                        .child(
                            text(format!(
                                "Estás viendo la app como {}. Es una vista previa; tus permisos reales no cambiaron.",
                                s.agency.role_view.label()
                            ))
                            .font(theme::CHIP_TITLE)
                            .color(t.text)
                            .wrap()
                            .grow(1.0),
                        )
                        .child(merchant_ui::button(
                            "agency-role-exit",
                            "Volver a mi vista",
                            Some(&LOCK_ICON),
                            false,
                            t,
                            |state| { exit_role_preview(state); },
                        )),
                ),
        );
    }

    // 1. Servicio de tu agencia
    let env_configured = matches!(crate::fleet_node::FleetConfig::from_env(), Ok(Some(_)));
    let can_activate = !env_configured && (!node || s.fleet.config_error.is_some());
    let can_manage_agency = can(s.agency.role_view, FleetAction::ManageAgency);
    let can_diag = can(s.agency.role_view, FleetAction::RunDiagnostics);
    let error_detail = s.fleet.action_error.clone().or_else(|| {
        if node {
            s.fleet
                .config_error
                .clone()
                .or_else(|| s.fleet.rest_error.clone())
                .or_else(|| s.fleet.last_error.clone())
        } else {
            None
        }
    });
    let mut service_card = tonal_card("agency-node-card", t)
        .child(card_header_row(
            &ACTIVITY_ICON,
            "Servicio de tu agencia",
            None,
            t,
        ))
        .child(
            text(status_detail)
                .key("agency-node-status")
                .font(theme::CARD_TITLE)
                .color(t.text)
                .wrap(),
        );
    if s.agency.admin_check_pending {
        service_card = service_card.child(keyed_info_note(
            "agency-node-check-pending",
            "Comprobando la conexión…",
            t,
        ));
    } else if let Some(ok) = s.agency.admin_check_ok {
        let (tone, glyph, label) = if ok {
            (Tone::Success, &CHECK_ICON, "Conexión verificada")
        } else {
            (Tone::Danger, &X_ICON, "No se pudo comprobar la conexión")
        };
        let when = s
            .agency
            .admin_check_at
            .map(fleet_node::format_node_timestamp)
            .unwrap_or_default();
        service_card = service_card.child(
            row()
                .key("agency-node-check-result")
                .w_full()
                .center_y()
                .flex_wrap()
                .gap(8.0)
                .child(icon(glyph, 15.0).color(if ok { t.success } else { t.danger }))
                .child(
                    text(label)
                        .font(theme::CHIP_TITLE)
                        .color(if ok { t.success } else { t.danger }),
                )
                .child(
                    text(if when.is_empty() {
                        String::new()
                    } else {
                        format!("· {when}")
                    })
                    .font(theme::CHIP_SUB)
                    .color(t.text_secondary),
                ),
        );
    }
    if error_detail.is_some() {
        service_card = service_card.child(merchant_ui::modal_error(
            "agency-node-error-detail",
            "No se pudo conectar. Revisa tu conexión e inténtalo de nuevo.",
            t,
        ));
    }
    if can_activate && can_manage_agency {
        service_card = service_card.child(
            row().w_full().justify_end().child(tx_button(
                "agency-node-enable".to_string(),
                if node {
                    "Reintentar conexión"
                } else {
                    "Activar servicio"
                },
                Some(&ACTIVITY_ICON),
                true,
                t,
                |state, tx| match crate::fleet_node::activate_local(state) {
                    Ok(()) => toasts::push(
                        state,
                        tx,
                        "Activando el servicio…",
                        ToastKind::Info,
                    ),
                    Err(message) => toasts::push(state, tx, message, ToastKind::Error),
                },
            )),
        );
    } else if can_diag {
        let checking = s.agency.admin_check_pending;
        service_card = service_card.child(
            row().w_full().justify_end().child(ui::button(
                "agency-node-check",
                if checking {
                    "Comprobando…"
                } else {
                    "Comprobar conexión"
                },
                Some(&ACTIVITY_ICON),
                ButtonTone::Secondary,
                ButtonSize::Regular,
                checking.then_some("Comprobando la conexión…"),
                t,
                |state| {
                    let node = state.fleet.configured();
                    if run_diagnostics(state) {
                        state.agency.admin_check_pending = node;
                        state.agency.admin_check_ok = if node { None } else { Some(true) };
                        state.agency.admin_check_at = Some(fleet_node::unix_ms());
                    }
                },
            )),
        );
    } else {
        service_card = service_card.child(denied_row(
            "agency-node-denied",
            "Sin permiso para comprobar el servicio en tu vista actual.",
            t,
        ));
    }
    service_card = service_card.child(admin_disclosure(
        "admin-tech-open",
        if s.agency.admin_tech_open {
            "Ocultar detalles técnicos"
        } else {
            "Ver detalles técnicos"
        },
        s.agency.admin_tech_open,
        t,
        |state| state.agency.admin_tech_open = !state.agency.admin_tech_open,
    ));
    if s.agency.admin_tech_open {
        let snap = node_snapshot(s);
        let mut tech = col().key("agency-admin-tech").w_full().gap(8.0);
        if let Some(error) = &error_detail {
            tech = tech.child(merchant_ui::modal_error(
                "agency-admin-tech-error",
                error,
                t,
            ));
        }
        tech = tech
            .child(node_row(
                "agency-node-row-service",
                format!("Servicio: {}", snap.service),
                t,
            ))
            .child(node_row(
                "agency-node-row-backend",
                format!("Conexión: {}", snap.backend),
                t,
            ))
            .child(node_row(
                "agency-node-row-storage",
                format!("Almacén: {}", snap.storage),
                t,
            ))
            .child(node_row(
                "agency-node-row-counts",
                format!(
                    "{} · {} · {}",
                    plural(snap.couriers, "courier", "couriers"),
                    plural(
                        snap.pending_invites,
                        "invitación pendiente",
                        "invitaciones pendientes"
                    ),
                    plural(
                        snap.open_incidents,
                        "incidente abierto",
                        "incidentes abiertos"
                    )
                ),
                t,
            ))
            .child(node_row(
                "agency-node-row-last",
                last_check_label(s),
                t,
            ));
        let rows = diagnostics_rows(s);
        let mut diag_card = tonal_card("agency-diagnostics-card", t)
            .child(card_header_row(
                &ACTIVITY_ICON,
                "Información técnica",
                None,
                t,
            ))
            .child(
                row()
                    .key("agency-diagnostics-last")
                    .w_full()
                    .child(
                        text(last_check_label(s))
                            .font(theme::CARD_TITLE)
                            .color(t.text)
                            .wrap(),
                    ),
            );
        let diag_keys = [
            "agency-diag-owner",
            "agency-diag-couriers",
            "agency-diag-invites",
            "agency-diag-incidents",
            "agency-diag-audit",
            "agency-diag-retention",
            "agency-diag-network",
            "agency-diag-gps",
            "agency-diag-storage",
        ];
        let mut diag_list = col().key("agency-diagnostics-list").w_full().gap(6.0);
        for (idx, key) in diag_keys.iter().enumerate() {
            if let Some((label, value)) = rows.get(idx) {
                diag_list = diag_list.child(
                    row()
                        .key(*key)
                        .w_full()
                        .flex_wrap()
                        .gap(6.0)
                        .child(
                            text(format!("{label}:"))
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary),
                        )
                        .child(
                            text(value.clone())
                                .font(theme::CHIP_TITLE)
                                .color(t.text)
                                .wrap(),
                        ),
                );
            }
        }
        diag_card = diag_card.child(diag_list);
        service_card = service_card.child(tech).child(diag_card);
    }
    scroll = scroll.child(service_card);
    if let Some(card) = security_card(s, t) {
        scroll = scroll.child(card);
    }

    // 2. Privacidad y datos
    let can_retention = can(s.agency.role_view, FleetAction::ApplyRetention);
    let selected_scopes = admin_selected_scopes(s, node);
    let mut data_card = tonal_card("agency-retention-card", t)
        .child(card_header_row(
            &CLOCK_ICON,
            "Privacidad y datos",
            None,
            t,
        ))
        .child(hint(
            if node {
                "Solo se borra lo que el servicio ya considera vencido. La limpieza queda registrada."
            } else {
                "Estos datos están solo en este equipo. No se borran solos."
            },
            t,
        ));
    let last = if node {
        match s.fleet.retention_last_ms {
            Some(ms) => format!(
                "Última limpieza: {} · {} registros eliminados",
                fleet_node::format_node_timestamp(ms),
                s.fleet.retention_deleted
            ),
            None => "Sin limpiezas manuales todavía".to_string(),
        }
    } else {
        match s.agency.retention.last_applied_at {
            Some(ts) => format!(
                "Última limpieza: {} · {} registros eliminados",
                format_timestamp(ts),
                s.agency.retention.last_removed
            ),
            None => "Sin limpiezas manuales todavía".to_string(),
        }
    };
    data_card = data_card.child(
        row().key("agency-retention-last").w_full().child(
            text(last)
                .font(theme::CHIP_SUB)
                .color(t.text_secondary)
                .wrap(),
        ),
    );
    if can_retention {
        let disabled_reason = (selected_scopes == 0)
            .then_some("Selecciona al menos un tipo de dato para limpiar.");
        data_card = data_card
            .child(
                text(if selected_scopes == 0 {
                    "No hay datos seleccionados.".to_string()
                } else {
                    format!("Se incluyen {selected_scopes} tipos de datos.")
                })
                .font(theme::CHIP_SUB)
                .color(t.text_secondary),
            )
            .child(
                row().w_full().justify_end().child(ui::button(
                    "agency-retention-apply",
                    "Limpiar datos vencidos…",
                    Some(&TRASH_ICON),
                    ButtonTone::Danger,
                    ButtonSize::Regular,
                    disabled_reason,
                    t,
                    |state| open_confirm_retention(state),
                )),
            )
            .child(admin_disclosure(
                "admin-cleanup-open",
                if s.agency.admin_cleanup_open {
                    "Ocultar opciones de limpieza"
                } else if node {
                    "Elegir qué se limpia"
                } else {
                    "Cambiar tiempos y qué se limpia"
                },
                s.agency.admin_cleanup_open,
                t,
                |state| state.agency.admin_cleanup_open = !state.agency.admin_cleanup_open,
            ));
        if s.agency.admin_cleanup_open {
            let mut cleanup = col().key("agency-admin-cleanup").w_full().gap(8.0);
            if !node {
                cleanup = cleanup
                    .child(
                        col()
                            .w_full()
                            .gap(6.0)
                            .child(field_label("Historial de cambios", t))
                            .child(retention_preset_row(s, t, true, true)),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(6.0)
                            .child(field_label("Incidentes resueltos", t))
                            .child(retention_preset_row(s, t, false, true)),
                    );
            }
            cleanup = cleanup
                .child(retention_scope_toggles(s, t, node, true))
                .child(hint(
                    "Estos cambios se aplican a la próxima limpieza.",
                    t,
                ));
            data_card = data_card.child(cleanup);
        }
    } else {
        data_card = data_card.child(denied_row(
            "agency-retention-denied",
            "Sin permiso para limpiar datos en tu vista actual.",
            t,
        ));
    }
    scroll = scroll.child(data_card);

    // 3. Actividad reciente
    let can_audit = can(s.agency.role_view, FleetAction::ReadAudit);
    let audit_count = if node {
        s.fleet.audit.len()
    } else {
        s.agency.audit.len()
    };
    let mut audit_card = tonal_card("agency-audit-card", t)
        .child(card_header_row(
            &LIST_ICON,
            "Actividad reciente",
            Some(count_chip(
                "agency-audit-count".to_string(),
                format!(
                    "{} {}",
                    audit_count,
                    if audit_count == 1 { "evento" } else { "eventos" }
                ),
                t,
            )),
            t,
        ))
        .child(hint(
            "Sin ubicaciones, tokens, credenciales ni documentos.",
            t,
        ));
    if !can_audit {
        audit_card = audit_card.child(denied_row(
            "agency-audit-denied",
            "Sin permiso para ver la actividad en tu vista actual.",
            t,
        ));
    } else if audit_count == 0 {
        audit_card = audit_card.child(merchant_ui::empty_state(
            "agency-audit-empty",
            &LIST_ICON,
            "Sin actividad todavía",
            "Las acciones de tu agencia aparecerán aquí.",
            None,
            t,
        ));
    } else {
        if !s.agency.admin_audit_open {
            let now = if node {
                fleet_node::node_time_secs(s.fleet.node_now_ms())
            } else {
                s.agency.now_epoch
            };
            let row_tokens = *t;
            let mut recent = col().key("agency-audit-recent").w_full().gap(8.0);
            if node {
                for event in s.fleet.audit.iter().rev().take(3) {
                    recent = recent.child(node_audit_row(event, now, &row_tokens));
                }
            } else {
                for event in s.agency.audit.iter().rev().take(3) {
                    recent = recent.child(local_audit_row(event, now, &row_tokens));
                }
            }
            audit_card = audit_card.child(recent);
        }
        audit_card = audit_card.child(merchant_ui::button(
            "admin-audit-open",
            if s.agency.admin_audit_open {
                "Ocultar actividad".to_string()
            } else {
                format!("Ver toda la actividad ({audit_count})")
            },
            None,
            false,
            t,
            |state| state.agency.admin_audit_open = !state.agency.admin_audit_open,
        ));
        if s.agency.admin_audit_open {
            if node {
                let now = fleet_node::node_time_secs(s.fleet.node_now_ms());
                let row_tokens = *t;
                let count = s.fleet.audit.len();
                let list = col()
                    .key("agency-audit-list")
                    .w_full()
                    .growth(GrowthSpec::default())
                    .virtual_rows(
                        count,
                        AUDIT_ROW_STRIDE,
                        |state: &State, i| {
                            let idx = state
                                .fleet
                                .audit
                                .len()
                                .saturating_sub(1)
                                .saturating_sub(i);
                            format!(
                                "agency-audit-{}",
                                state
                                    .fleet
                                    .audit
                                    .get(idx)
                                    .map(|event| event.id)
                                    .unwrap_or(-1)
                            )
                            .into()
                        },
                        move |state: &State, i| {
                            let idx = state
                                .fleet
                                .audit
                                .len()
                                .saturating_sub(1)
                                .saturating_sub(i);
                            state
                                .fleet
                                .audit
                                .get(idx)
                                .map(|event| {
                                    audit_row_slot(node_audit_row(event, now, &row_tokens))
                                })
                                .unwrap_or_else(|| el().w_full().h(AUDIT_ROW_STRIDE))
                        },
                    );
                audit_card = audit_card.child(audit_viewport(list, t));
            } else {
                let now = s.agency.now_epoch;
                let row_tokens = *t;
                let count = s.agency.audit.len();
                let list = col()
                    .key("agency-audit-list")
                    .w_full()
                    .growth(GrowthSpec::default())
                    .virtual_rows(
                        count,
                        AUDIT_ROW_STRIDE,
                        |state: &State, i| {
                            let idx = state
                                .agency
                                .audit
                                .len()
                                .saturating_sub(1)
                                .saturating_sub(i);
                            format!(
                                "agency-audit-{}",
                                state
                                    .agency
                                    .audit
                                    .get(idx)
                                    .map(|event| event.id)
                                    .unwrap_or(0)
                            )
                            .into()
                        },
                        move |state: &State, i| {
                            let idx = state
                                .agency
                                .audit
                                .len()
                                .saturating_sub(1)
                                .saturating_sub(i);
                            state
                                .agency
                                .audit
                                .get(idx)
                                .map(|event| {
                                    audit_row_slot(local_audit_row(event, now, &row_tokens))
                                })
                                .unwrap_or_else(|| el().w_full().h(AUDIT_ROW_STRIDE))
                        },
                    );
                audit_card = audit_card.child(audit_viewport(list, t));
            }
        }
    }
    scroll = scroll.child(audit_card);

    // 4. Más opciones (role preview)
    let mut advanced = tonal_card("agency-advanced-card", t)
        .child(card_header_row(
            &LOCK_ICON,
            "Más opciones",
            None,
            t,
        ))
        .child(admin_disclosure(
            "admin-advanced-open",
            if s.agency.admin_advanced_open {
                "Ocultar opciones"
            } else {
                "Mostrar opciones"
            },
            s.agency.admin_advanced_open,
            t,
            |state| state.agency.admin_advanced_open = !state.agency.admin_advanced_open,
        ));
    if s.agency.admin_advanced_open {
        let mut role_card = tonal_card("agency-role-card", t)
            .child(card_header_row(
                &LOCK_ICON,
                "Probar cómo lo ven otros roles",
                Some(keyed_badge(
                    "agency-role-current".to_string(),
                    s.agency.role_view.label(),
                    Tone::Accent,
                    t,
                )),
                t,
            ))
            .child(
                row()
                    .key("agency-role-note")
                    .w_full()
                    .child(
                        text("Solo cambia lo que ves en esta sesión. No crea usuarios ni cambia permisos reales.")
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary)
                            .wrap(),
                    ),
            )
            .child(role_pill_row(s, t));
        let mut matrix = row()
            .key("agency-role-matrix")
            .w_full()
            .flex_wrap()
            .gap(8.0);
        for role in FleetRole::all() {
            let allowed: Vec<&'static str> = FleetAction::all()
                .into_iter()
                .filter(|action| can(role, *action))
                .map(|action| action.label())
                .collect();
            let actions_copy = if allowed.is_empty() {
                "Sin acciones".to_string()
            } else {
                allowed.join(", ")
            };
            matrix = matrix.child(
                col()
                    .key(format!("agency-role-row-{}", role.code()))
                    .min_w(260.0)
                    .grow(1.0)
                    .padding(10.0)
                    .gap(2.0)
                    .radius(12.0)
                    .fill(t.panel)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .child(
                        text(role.label())
                            .font(theme::CARD_TITLE)
                            .color(t.text),
                    )
                    .child(
                        text(actions_copy)
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary)
                            .wrap(),
                    ),
            );
        }
        role_card = role_card.child(matrix);
        advanced = advanced.child(role_card);
    }
    scroll = scroll.child(advanced);

    panel_shell("panel-left", t).child(scroll)
}
fn node_row(key: &'static str, copy: String, t: &Tokens) -> El {
    let mut row = row()
        .key(key)
        .w_full()
        .py(7.0)
        .gap(12.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.divider);
    if let Some((label, value)) = copy.split_once(": ") {
        row = row
            .child(
                text(label.to_string())
                    .font(theme::CAPTION)
                    .color(t.text_secondary)
                    .w(150.0)
                    .shrink(),
            )
            .child(
                text(value.to_string())
                    .font(theme::CARD_TITLE)
                    .color(t.text)
                    .grow(1.0)
                    .min_w(0.0)
                    .wrap(),
            );
    } else {
        row = row.child(
            text(copy)
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
        );
    }
    row
}

// ---------------------------------------------------------------------------
// Generic confirmation modal
// ---------------------------------------------------------------------------

pub fn confirm_modal(s: &State, t: &Tokens) -> El {
    let Some(draft) = s.agency.confirm_modal.as_ref() else {
        return col();
    };
    let (title, save_label, description) = match draft.kind.clone() {
        ConfirmKind::RevokeInvite(id) => {
            let label = s
                .agency
                .invites
                .iter()
                .find(|invite| invite.id == id)
                .map(|invite| invite.label.clone())
                .unwrap_or_else(|| "Invitación local".to_string());
            (
                "Revocar invitación",
                "Revocar",
                format!("Invitación #{id} · {label}. Dejará de contar como pendiente."),
            )
        }
        ConfirmKind::RevokeNodeInvite(id) => {
            let note = s
                .fleet
                .invites
                .iter()
                .find(|invite| invite.id == id)
                .and_then(|invite| invite.note.clone())
                .filter(|note| !note.trim().is_empty())
                .unwrap_or_else(|| "Invitación del Fleet Node".to_string());
            (
                "Revocar invitación del Fleet Node",
                "Revocar",
                format!(
                    "Invitación #{} · {note}. El nodo la marcará como revocada y dejará de ser canjeable.",
                    fleet_node::short_id(&id)
                ),
            )
        }
        ConfirmKind::DeleteNodeInvite(id) => {
            let note = s
                .fleet
                .invites
                .iter()
                .find(|invite| invite.id == id)
                .and_then(|invite| invite.note.clone())
                .filter(|note| !note.trim().is_empty())
                .unwrap_or_else(|| "Invitación del Fleet Node".to_string());
            (
                "Eliminar invitación del Fleet Node",
                "Eliminar",
                format!(
                    "Invitación #{} · {note}. Se borrará el registro del nodo; si sigue pendiente dejará de ser canjeable de inmediato. El courier ya vinculado y la auditoría no se borran.",
                    fleet_node::short_id(&id)
                ),
            )
        }
        ConfirmKind::RemoveCourier(id) => {
            let name = s
                .agency
                .couriers
                .iter()
                .find(|courier| courier.id == id)
                .map(|courier| courier.name.clone())
                .unwrap_or_else(|| format!("Courier #{id}"));
            (
                "Quitar courier",
                "Quitar",
                format!(
                    "Courier: {name} (#{id}). Sus incidentes locales se conservan asociados a su id."
                ),
            )
        }
        ConfirmKind::RemoveNodeCourier(id) => {
            let name = s
                .fleet
                .couriers
                .iter()
                .find(|courier| courier.member.id == id)
                .map(fleet_node::courier_label)
                .unwrap_or_else(|| format!("Courier {}", fleet_node::short_id(&id)));
            (
                "Revocar acceso del courier",
                "Revocar",
                format!(
                    "Courier: {name}. Se revoca su acceso, se cierran sus dispositivos y sesiones y se termina su turno activo. El Fleet Node conserva el registro de auditoría; después podrás eliminar definitivamente su registro."
                ),
            )
        }
        ConfirmKind::DeleteNodeCourier(id) => {
            let name = s
                .fleet
                .couriers
                .iter()
                .find(|courier| courier.member.id == id)
                .map(fleet_node::courier_label)
                .unwrap_or_else(|| format!("Courier {}", fleet_node::short_id(&id)));
            (
                "Eliminar courier del Fleet Node",
                "Eliminar",
                format!(
                    "Courier: {name}. Se borrará definitivamente su registro del Fleet Node junto con dispositivos, sesiones, turnos, perfil compartido y recorrido. Los incidentes y la auditoría se conservan; podrá volver a vincularse con una invitación nueva."
                ),
            )
        }
        ConfirmKind::ApplyRetention => {
            let node = s.fleet.configured();
            let selected: Vec<&'static str> = RetentionTarget::all()
                .into_iter()
                .filter(|target| node || target.local_only())
                .filter(|target| target.enabled(s.agency.retention_scope))
                .map(RetentionTarget::label)
                .collect();
            let selected_copy = if selected.is_empty() {
                "ningún conjunto seleccionado".to_string()
            } else {
                selected.join(", ")
            };
            if node {
                (
                    "Eliminar datos retenidos en el Fleet Node",
                    "Eliminar",
                    format!(
                        "Borrado manual en el Fleet Node: {selected_copy}. Solo se eliminan filas vencidas según la configuración del servidor."
                    ),
                )
            } else {
                let now = s.agency.now_epoch;
                let audit_days = s
                    .agency
                    .retention
                    .audit_days
                    .clamp(RETENTION_MIN_DAYS, RETENTION_MAX_DAYS) as u64;
                let incident_days = s
                    .agency
                    .retention
                    .incident_days
                    .clamp(RETENTION_MIN_DAYS, RETENTION_MAX_DAYS) as u64;
                let audit_cutoff = format_timestamp(
                    now.saturating_sub(audit_days.saturating_mul(86_400)),
                );
                let incident_cutoff = format_timestamp(
                    now.saturating_sub(incident_days.saturating_mul(86_400)),
                );
                (
                    "Eliminar datos retenidos",
                    "Eliminar",
                    format!(
                        "Borrado manual local: {selected_copy}. Auditoría anterior a {audit_cutoff} e incidentes resueltos anteriores a {incident_cutoff}; las invitaciones vencidas o revocadas antiguas también pueden eliminarse. Abiertos, en revisión y pendientes se conservan."
                    ),
                )
            }
        }
        ConfirmKind::DisableProtection => (
            "Desactivar protección",
            "Desactivar",
            "Los datos de tu flota quedarán sin cifrar en este equipo. Cualquiera con acceso a tu cuenta de Windows podrá abrirlos. Puedes volver a activarla cuando quieras.".to_string(),
        ),
        ConfirmKind::StartFreshAfterKeyLoss => (
            "Empezar de nuevo",
            "Empezar de nuevo",
            "Los datos actuales están protegidos y Windows ya no tiene su llave, así que no se pueden abrir. Se guardarán aparte en este equipo sin borrarlos y empezarás con datos nuevos. Esta acción no se puede deshacer desde la app.".to_string(),
        ),
    };
    let modal_icon = match draft.kind {
        ConfirmKind::DisableProtection | ConfirmKind::StartFreshAfterKeyLoss => &SHIELD_ICON,
        _ => &TRASH_ICON,
    };

    let mut body = merchant_ui::modal_shell(
        "agency-confirm-form",
        "CONFIRMACIÓN",
        title,
        modal_icon,
        460.0,
        "agency-confirm-close",
        close_confirm,
        t,
    );
    if let Some(error) = &draft.error {
        body = body.child(merchant_ui::modal_error(
            "agency-confirm-error",
            error,
            t,
        ));
    }
    let pending = match &draft.kind {
        ConfirmKind::RevokeNodeInvite(_) => {
            s.fleet.action_pending == Some(fleet_node::ActionKind::InviteRevoke)
        }
        ConfirmKind::DeleteNodeInvite(_) => {
            s.fleet.action_pending == Some(fleet_node::ActionKind::InviteDelete)
        }
        ConfirmKind::RemoveNodeCourier(_) => {
            s.fleet.action_pending == Some(fleet_node::ActionKind::CourierRevoke)
        }
        ConfirmKind::DeleteNodeCourier(_) => {
            s.fleet.action_pending == Some(fleet_node::ActionKind::CourierDelete)
        }
        ConfirmKind::ApplyRetention => {
            s.fleet.configured()
                && s.fleet.action_pending == Some(fleet_node::ActionKind::Retention)
        }
        _ => false,
    };
    if pending {
        body = body.child(keyed_info_note(
            "agency-confirm-pending",
            "Procesando en el Fleet Node…",
            t,
        ));
    }
    body = body
        .child(text(description.clone()).font(theme::BODY).color(t.text).wrap());
    let node_retention =
        matches!(&draft.kind, ConfirmKind::ApplyRetention) && s.fleet.configured();
    let protection_confirm = matches!(
        &draft.kind,
        ConfirmKind::DisableProtection | ConfirmKind::StartFreshAfterKeyLoss
    );
    if node_retention {
        body = body.child(hint(
            "El Fleet Node aplica su propia configuración de retención y registra el evento en su auditoría. No se requiere un motivo local.",
            t,
        ));
    } else if protection_confirm {
        body = body.child(hint(
            if matches!(&draft.kind, ConfirmKind::DisableProtection) {
                "Para volver a activarla solo tendrás que pulsar un botón."
            } else {
                "Si necesitas esos datos, restaura una copia de seguridad cuando tengas la llave."
            },
            t,
        ));
    } else {
        body = body
            .child(merchant_ui::field(
                "agency-confirm-reason",
                "Motivo (obligatorio)",
                "Explica por qué…",
                &draft.reason,
                |state| {
                    state
                        .agency
                        .confirm_modal
                        .as_mut()
                        .map(|draft| &mut draft.reason)
                },
                false,
                t,
            ))
            .child(hint(
                if s.fleet.configured() {
                    "Máximo 180 caracteres. El motivo se envía con la acción al Fleet Node y no se guarda en preferencias."
                } else {
                    "Máximo 180 caracteres. El motivo queda en la auditoría local."
                },
                t,
            ));
    }
    let pending_reason = pending.then_some("Procesando en el Fleet Node…");
    body = body
        .child(merchant_ui::divider(t))
        .child(
            row()
                .w_full()
                .center_y()
                .justify_end()
                .flex_wrap()
                .gap(8.0)
                .child(ui::button(
                    "agency-confirm-cancel",
                    "Cancelar",
                    None,
                    ButtonTone::Secondary,
                    ButtonSize::Regular,
                    pending_reason,
                    t,
                    close_confirm,
                ))
                .child(ui::button(
                    "agency-confirm-save",
                    save_label,
                    None,
                    ButtonTone::Danger,
                    ButtonSize::Regular,
                    pending_reason,
                    t,
                    |state| {
                        let _ = save_confirm(state);
                    },
                )),
        );
    modal_scrim("agency-confirm-scrim", t, body)
}

// ---------------------------------------------------------------------------
// Pure logic tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Role;
    use crate::agency::{self, Courier, Presence};

    fn courier_state() -> State {
        State {
            role: Role::CourierAdmin,
            ..State::default()
        }
    }

    fn courier(id: u32, name: &str) -> Courier {
        Courier {
            id,
            name: name.to_string(),
            presence: Presence::Available,
            lat: 0.0,
            lng: 0.0,
            last_fix: None,
            offers_accepted: 0,
            offers_denied: 0,
            offers_pending: 0,
            deliveries_completed: 0,
        }
    }

    #[test]
    fn node_incidents_sort_by_status_severity_and_recency() {
        let incident = |id: &str, status: &str, severity: &str, created_at: i64| {
            fleet_protocol::types::Incident {
                id: id.into(),
                member_id: None,
                shift_id: None,
                severity: severity.into(),
                category: "road_safety".into(),
                description: String::new(),
                status: status.into(),
                created_at,
                updated_at: created_at,
                resolved_at: None,
                lat: None,
                lng: None,
                accuracy_meters: None,
                created_by: "admin".into(),
            }
        };
        let incidents = vec![
            incident("resolved-critical", "resolved", "critical", 100),
            incident("review-high", "in_progress", "high", 300),
            incident("open-low", "open", "low", 200),
            incident("open-critical-old", "open", "critical", 100),
            incident("open-critical-new", "open", "critical", 400),
            incident("open-medium", "open", "medium", 500),
        ];
        let ordered: Vec<&str> = sorted_node_incidents(&incidents)
            .into_iter()
            .map(|incident| incident.id.as_str())
            .collect();
        assert_eq!(
            ordered,
            vec![
                "open-critical-new",
                "open-critical-old",
                "open-medium",
                "open-low",
                "review-high",
                "resolved-critical",
            ]
        );
    }

    #[test]
    fn rbac_matrix_matches_policy() {
        use FleetAction::*;
        let matrix: [(FleetRole, [bool; 13]); 5] = [
            (
                FleetRole::Owner,
                [true; 13],
            ),
            (
                FleetRole::Dispatcher,
                [
                    true, true, true, false, false, false, false, false, false, false, false,
                    false, false,
                ],
            ),
            (
                FleetRole::Safety,
                [
                    false, true, false, false, false, true, true, false, false, false, false,
                    true, false,
                ],
            ),
            (
                FleetRole::Analyst,
                [
                    false, false, false, false, false, false, false, false, false, false, true,
                    false, false,
                ],
            ),
            (
                FleetRole::Auditor,
                [
                    false, false, false, false, false, false, false, true, true, false, false,
                    false, true,
                ],
            ),
        ];
        let actions = FleetAction::all();
        for (role, expected) in matrix {
            for (idx, action) in actions.into_iter().enumerate() {
                assert_eq!(
                    can(role, action),
                    expected[idx],
                    "{:?} / {:?}",
                    role,
                    action
                );
            }
        }
        // Default-deny spot checks.
        assert!(!can(FleetRole::Analyst, ManageCouriers));
        assert!(!can(FleetRole::Safety, ViewFleetMap));
        assert!(!can(FleetRole::Dispatcher, ReadAudit));
        assert!(!can(FleetRole::Auditor, ManageInvites));
    }

    #[test]
    fn invite_ttl_status_and_enum_codes_round_trip() {
        let invite = Invite {
            id: 7,
            label: "Turno tarde".to_string(),
            created_at: 1_000,
            expires_at: 1_000 + INVITE_TTL_SECS,
            revoked_at: None,
        };
        assert_eq!(invite_status(&invite, 1_599), InviteStatus::Pending);
        assert_eq!(invite_status(&invite, 1_600), InviteStatus::Expired);
        assert_eq!(invite_status(&invite, 2_000), InviteStatus::Expired);

        let revoked = Invite {
            revoked_at: Some(1_500),
            ..invite.clone()
        };
        assert_eq!(invite_status(&revoked, 1_400), InviteStatus::Revoked);
        assert_eq!(invite_status(&revoked, 2_000), InviteStatus::Revoked);

        for role in FleetRole::all() {
            assert_eq!(FleetRole::from_code(role.code()), Some(role));
            assert!(!role.label().is_empty());
        }
        for severity in IncidentSeverity::all() {
            assert_eq!(IncidentSeverity::from_code(severity.code()), Some(severity));
        }
        for category in IncidentCategory::all() {
            assert_eq!(
                IncidentCategory::from_code(category.code()),
                Some(category)
            );
        }
        for status in [
            IncidentStatus::Open,
            IncidentStatus::Review,
            IncidentStatus::Resolved,
        ] {
            assert_eq!(IncidentStatus::from_code(status.code()), Some(status));
        }
        for action in [
            AuditAction::InviteCreate,
            AuditAction::InviteRevoke,
            AuditAction::IncidentCreate,
            AuditAction::IncidentReview,
            AuditAction::IncidentResolve,
            AuditAction::ReportExport,
            AuditAction::RetentionPolicy,
            AuditAction::RetentionApply,
            AuditAction::DiagnosticsRun,
            AuditAction::RoleView,
            AuditAction::CourierAdd,
            AuditAction::CourierRemove,
            AuditAction::AgencyRename,
            AuditAction::SampleLoad,
        ] {
            assert_eq!(AuditAction::from_code(action.code()), Some(action));
            assert!(!action.label().is_empty());
        }
        assert_eq!(FleetRole::from_code("root"), None);
        assert_eq!(IncidentSeverity::from_code("warp"), None);
    }

    #[test]
    fn node_courier_delete_confirmation_only_opens_for_revoked_managers() {
        let now = 1_700_000_000_000;
        let mut s = courier_state();
        s.fleet.couriers.push(fleet_protocol::types::CourierSummary {
            member: fleet_protocol::types::MemberSummary {
                id: "member-delete".into(),
                pairwise_sub: "pairwise-delete".into(),
                status: "revoked".into(),
                verification_epoch: 1,
                joined_at: now,
                revoked_at: Some(now + 1),
                profile: None,
            },
            devices: Vec::new(),
            active_shift: None,
            latest_location: None,
            active_session_count: 0,
        });
        // Analyst cannot manage couriers.
        s.agency.role_view = FleetRole::Analyst;
        open_confirm_delete_node_courier(&mut s, "member-delete");
        assert!(s.agency.confirm_modal.is_none());
        // Owner can open the confirmation for a revoked record only.
        s.agency.role_view = FleetRole::Owner;
        open_confirm_delete_node_courier(&mut s, "missing");
        assert!(s.agency.confirm_modal.is_none());
        s.fleet.couriers[0].member.status = "active".into();
        open_confirm_delete_node_courier(&mut s, "member-delete");
        assert!(s.agency.confirm_modal.is_none());
        s.fleet.couriers[0].member.status = "revoked".into();
        open_confirm_delete_node_courier(&mut s, "member-delete");
        assert!(matches!(
            s.agency.confirm_modal.as_ref().map(|draft| &draft.kind),
            Some(ConfirmKind::DeleteNodeCourier(id)) if id == "member-delete"
        ));
    }

    #[test]
    fn node_invite_detail_opens_for_managers_and_respects_rbac() {
        let mut s = courier_state();
        let now = fleet_node::unix_ms();
        s.fleet.invites.push(fleet_protocol::types::InviteSummary {
            id: "inv-detail-1".into(),
            status: "active".into(),
            created_at: now,
            expires_at: now + 600_000,
            consumed_at: None,
            consumed_by_member_id: None,
            revoked_at: None,
            created_by: "admin".into(),
            note: Some("Turno tarde · Andrea".into()),
        });

        // Only existing invitations open, and managers can close them again.
        open_node_invite_detail(&mut s, "missing");
        assert!(s.agency.invite_detail.is_none());
        open_node_invite_detail(&mut s, "inv-detail-1");
        assert_eq!(s.agency.invite_detail.as_deref(), Some("inv-detail-1"));
        close_node_invite_detail(&mut s);
        assert!(s.agency.invite_detail.is_none());

        // Analyst cannot manage invitations, so the detail sheet stays closed.
        s.agency.role_view = FleetRole::Analyst;
        open_node_invite_detail(&mut s, "inv-detail-1");
        assert!(s.agency.invite_detail.is_none());

        // Revoking from the detail sheet hands off to the confirmation modal.
        s.agency.role_view = FleetRole::Owner;
        open_node_invite_detail(&mut s, "inv-detail-1");
        if let Some(id) = s.agency.invite_detail.take() {
            open_confirm_revoke_node_invite(&mut s, &id);
        }
        assert!(matches!(
            s.agency.confirm_modal.as_ref().map(|draft| &draft.kind),
            Some(ConfirmKind::RevokeNodeInvite(id)) if id == "inv-detail-1"
        ));
    }

    #[test]
    fn delete_node_invite_opens_confirmation_only_with_permission() {
        let mut s = courier_state();
        let now = fleet_node::unix_ms();
        s.fleet.invites.push(fleet_protocol::types::InviteSummary {
            id: "inv-delete-1".into(),
            status: "expired".into(),
            created_at: now - 700_000,
            expires_at: now - 100_000,
            consumed_at: None,
            consumed_by_member_id: None,
            revoked_at: None,
            created_by: "admin".into(),
            note: Some("Vencida".into()),
        });
        s.agency.role_view = FleetRole::Analyst;
        open_confirm_delete_node_invite(&mut s, "inv-delete-1");
        assert!(s.agency.confirm_modal.is_none());

        s.agency.role_view = FleetRole::Owner;
        open_confirm_delete_node_invite(&mut s, "inv-delete-1");
        assert!(matches!(
            s.agency.confirm_modal.as_ref().map(|draft| &draft.kind),
            Some(ConfirmKind::DeleteNodeInvite(id)) if id == "inv-delete-1"
        ));
    }

    #[test]
    fn incident_transitions_and_bounds_are_validated() {
        let mut s = courier_state();
        agency::load_sample(&mut s);
        let before = s.agency.incidents.len();
        assert_eq!(before, 0);

        open_new_incident(&mut s);
        assert!(matches!(s.agency.incident_modal, Some(IncidentModal::New(_))));

        // Empty description is rejected.
        assert!(!save_incident(&mut s));
        assert!(matches!(
            s.agency.incident_modal,
            Some(IncidentModal::New(IncidentDraft { error: Some(_), .. }))
        ));
        // 281 characters is rejected.
        if let Some(IncidentModal::New(draft)) = s.agency.incident_modal.as_mut() {
            draft.description.replace_text(&"x".repeat(281));
        }
        assert!(!save_incident(&mut s));

        let exact = "y".repeat(280);
        if let Some(IncidentModal::New(draft)) = s.agency.incident_modal.as_mut() {
            draft.description.replace_text(&exact);
            draft.category = IncidentCategory::Access;
        }
        assert!(save_incident(&mut s));
        assert_eq!(s.agency.incidents.len(), 1);
        let id = s.agency.incidents[0].id;
        assert_eq!(s.agency.incidents[0].status, IncidentStatus::Open);

        // Cannot resolve an open incident directly.
        open_resolve_incident(&mut s, id);
        assert!(s.agency.incident_modal.is_none());
        assert!(!save_incident_resolve(&mut s));
        // Resolve draft on an open incident fails when manually present.
        s.agency.incident_modal = Some(IncidentModal::Resolve(IncidentResolveDraft {
            incident_id: id,
            node_incident_id: None,
            note: TextEdit::new("No aplica".to_string()),
            error: None,
        }));
        assert!(!save_incident_resolve(&mut s));
        s.agency.incident_modal = None;

        assert!(start_incident_review(&mut s, id));
        assert_eq!(s.agency.incidents[0].status, IncidentStatus::Review);
        assert!(!start_incident_review(&mut s, id), "second review is a no-op");

        open_resolve_incident(&mut s, id);
        if let Some(IncidentModal::Resolve(draft)) = s.agency.incident_modal.as_mut() {
            draft.note.replace_text(&"n".repeat(241));
        }
        assert!(!save_incident_resolve(&mut s));
        if let Some(IncidentModal::Resolve(draft)) = s.agency.incident_modal.as_mut() {
            draft.note.replace_text("Se confirmó con el cliente.");
        }
        assert!(save_incident_resolve(&mut s));
        assert_eq!(s.agency.incidents[0].status, IncidentStatus::Resolved);
        assert!(s.agency.incidents[0].resolved_at.is_some());
        assert_eq!(s.agency.incidents[0].resolution, "Se confirmó con el cliente.");

        // Resolved cannot be reviewed or resolved again.
        assert!(!start_incident_review(&mut s, id));
        assert!(!save_incident_resolve(&mut s));
        assert_eq!(s.agency.incidents[0].status, IncidentStatus::Resolved);

        // Audit for create carries the category label only, never the description.
        let create = s
            .agency
            .audit
            .iter()
            .find(|event| event.action == AuditAction::IncidentCreate)
            .expect("incident audit");
        assert_eq!(create.reason, "Acceso");
        assert!(!create.reason.contains("yyyy"));
    }

    #[test]
    fn csv_escapes_quotes_and_neutralizes_formula_injection() {
        let mut s = courier_state();
        s.agency.couriers = vec![
            courier(1, "=SUM(A1:A2)"),
            courier(2, "+Pedro"),
            courier(3, "-Luis"),
            courier(4, "@Marta"),
            courier(5, "\tTabbed"),
            courier(6, "  =Espacios"),
            courier(7, "Say \"hola\""),
        ];
        let csv = report_csv(&s, ReportKind::Fleet);
        let mut lines = csv.lines();
        let header = lines.next().expect("header");
        assert_eq!(
            header,
            "\"courier_id\",\"name\",\"zone\",\"presence\",\"offers_accepted\",\"offers_denied\",\"offers_pending\",\"deliveries_completed\",\"acceptance_rate\""
        );
        assert!(!header.contains("lat"));
        assert!(!header.contains("lng"));
        assert!(!csv.contains("lat\""));
        assert!(csv.contains("\"'=SUM(A1:A2)\""));
        assert!(csv.contains("\"'+Pedro\""));
        assert!(csv.contains("\"'-Luis\""));
        assert!(csv.contains("\"'@Marta\""));
        assert!(csv.contains("\"'\tTabbed\""));
        assert!(csv.contains("\"'  =Espacios\""));
        assert!(csv.contains("\"Say \"\"hola\"\"\""));
        assert_eq!(csv.lines().count(), 8);

        // Header-only reports when there are no records.
        let empty = courier_state();
        assert_eq!(
            report_csv(&empty, ReportKind::Incidents).lines().count(),
            1
        );
        assert_eq!(report_csv(&empty, ReportKind::Audit).lines().count(), 1);
        assert_eq!(report_row_count(&empty, ReportKind::Fleet), 0);
    }

    #[test]
    fn csv_neutralizes_unicode_whitespace_and_report_columns_match() {
        assert!(dangerous_cell("\u{00a0}=1"));
        assert!(dangerous_cell("\u{2003}+1"));
        assert!(dangerous_cell("\u{3000}-1"));
        assert!(dangerous_cell("\u{202f}@x"));
        assert!(dangerous_cell("\u{200b}=1"));
        assert!(dangerous_cell("\u{feff}+1"));
        assert!(!dangerous_cell("Normal"));

        let s = courier_state();
        for kind in [ReportKind::Fleet, ReportKind::Incidents, ReportKind::Audit] {
            let csv = report_csv(&s, kind);
            let header = csv.lines().next().expect("header");
            let headers: Vec<&str> = header
                .split(',')
                .map(|cell| cell.trim_matches('"'))
                .collect();
            let summary: Vec<&str> = report_columns(kind)
                .split(',')
                .map(str::trim)
                .collect();
            assert_eq!(headers, summary, "columns summary must match CSV");
        }
    }

    #[test]
    fn invite_reference_rejects_email_and_phone() {
        let mut s = courier_state();
        s.fleet.config_error = Some("test".to_string());
        open_invite(&mut s);
        if let Some(draft) = s.agency.invite_modal.as_mut() {
            draft.label.replace_text("ana@lumon.cr");
        }
        assert!(!save_invite(&mut s));
        if let Some(draft) = s.agency.invite_modal.as_mut() {
            draft.label.replace_text("+506 8888 8888");
        }
        assert!(!save_invite(&mut s));
        if let Some(draft) = s.agency.invite_modal.as_mut() {
            draft.label.replace_text("Turno mañana");
        }
        assert!(!save_invite(&mut s));
        assert!(
            s.agency
                .invite_modal
                .as_ref()
                .and_then(|draft| draft.error.as_deref())
                .is_some_and(|error| error.contains("Fleet Node") || error.contains("Sin conexión")),
            "valid label reaches the Fleet Node requirement",
        );
    }

    #[test]
    fn invites_are_unavailable_without_fleet_node() {
        let mut s = courier_state();
        open_invite(&mut s);
        assert!(s.agency.invite_modal.is_none(), "no local pre-invite modal");
        assert!(!save_invite(&mut s));
        assert!(s.agency.invites.is_empty());
    }

    #[test]
    fn retention_removes_old_records_and_keeps_active_ones() {
        let mut s = courier_state();
        let now = unix_now();
        let old = now.saturating_sub(200 * 86_400);
        let recent = now.saturating_sub(60);
        s.agency.retention.audit_days = 30;
        s.agency.retention.incident_days = 30;
        s.agency.audit = vec![
            AuditEvent {
                id: 1,
                at: old,
                actor: "ana@lumon.cr".to_string(),
                role: FleetRole::Owner,
                action: AuditAction::InviteCreate,
                target: "Invitación #1".to_string(),
                reason: "viejo".to_string(),
            },
            AuditEvent {
                id: 2,
                at: recent,
                actor: "ana@lumon.cr".to_string(),
                role: FleetRole::Owner,
                action: AuditAction::InviteCreate,
                target: "Invitación #2".to_string(),
                reason: "reciente".to_string(),
            },
        ];
        s.agency.incidents = vec![
            Incident {
                id: 1,
                courier_id: 1,
                severity: IncidentSeverity::Low,
                category: IncidentCategory::Other,
                description: "Resuelto viejo".to_string(),
                status: IncidentStatus::Resolved,
                created_at: old,
                resolved_at: Some(old),
                resolution: "cerrado".to_string(),
            },
            Incident {
                id: 2,
                courier_id: 1,
                severity: IncidentSeverity::Low,
                category: IncidentCategory::Other,
                description: "Resuelto reciente".to_string(),
                status: IncidentStatus::Resolved,
                created_at: recent,
                resolved_at: Some(recent),
                resolution: "cerrado".to_string(),
            },
            Incident {
                id: 3,
                courier_id: 1,
                severity: IncidentSeverity::Low,
                category: IncidentCategory::Other,
                description: "Abierto viejo".to_string(),
                status: IncidentStatus::Open,
                created_at: old,
                resolved_at: None,
                resolution: String::new(),
            },
            Incident {
                id: 4,
                courier_id: 1,
                severity: IncidentSeverity::Low,
                category: IncidentCategory::Other,
                description: "En revisión viejo".to_string(),
                status: IncidentStatus::Review,
                created_at: old,
                resolved_at: None,
                resolution: String::new(),
            },
        ];
        s.agency.invites = vec![
            Invite {
                id: 1,
                label: "Vencida vieja".to_string(),
                created_at: old,
                expires_at: old + 600,
                revoked_at: None,
            },
            Invite {
                id: 2,
                label: "Revocada vieja".to_string(),
                created_at: old,
                expires_at: old + 600,
                revoked_at: Some(old + 100),
            },
            Invite {
                id: 3,
                label: "Pendiente vieja".to_string(),
                created_at: old,
                expires_at: now + 600,
                revoked_at: None,
            },
            Invite {
                id: 4,
                label: "Vencida reciente".to_string(),
                created_at: recent,
                expires_at: now.saturating_sub(10),
                revoked_at: None,
            },
        ];
        s.agency.next_invite_id = 5;
        s.agency.next_incident_id = 5;
        s.agency.next_audit_id = 3;

        assert!(apply_retention(&mut s, "Limpieza trimestral"));
        assert_eq!(s.agency.audit.len(), 2, "recent + apply event");
        assert!(s.agency.audit.iter().all(|event| event.id != 1));
        assert!(s.agency.audit.iter().any(|event| event.id == 2));
        assert!(s
            .agency
            .audit
            .iter()
            .any(|event| event.action == AuditAction::RetentionApply));

        let incident_ids: Vec<u32> = s.agency.incidents.iter().map(|i| i.id).collect();
        assert_eq!(incident_ids, vec![2, 3, 4]);

        let invite_ids: Vec<u32> = s.agency.invites.iter().map(|i| i.id).collect();
        assert_eq!(invite_ids, vec![3, 4]);

        assert_eq!(s.agency.retention.last_applied_at, Some(s.agency.now_epoch));
        assert_eq!(s.agency.retention.last_removed, 4);
        // Reason is required and bounded.
        assert!(!apply_retention(&mut s, "   "));
        assert!(!apply_retention(&mut s, &"r".repeat(181)));
    }

    #[test]
    fn node_snapshot_reports_honest_local_status() {
        let mut s = courier_state();
        agency::load_sample(&mut s);
        seed_scene_data(&mut s);
        let snap = node_snapshot(&s);
        assert_eq!(snap.service, "No instalado");
        assert_eq!(snap.backend, "No configurado");
        assert_eq!(snap.storage, "Archivo local de preferencias");
        assert_eq!(snap.network, "Sin llamadas de red Fleet");
        assert_eq!(snap.gps_history, "Sin historial GPS");
        assert_eq!(snap.couriers, 4);
        assert_eq!(snap.pending_invites, 0, "no local invites without Fleet Node");
        assert_eq!(snap.expired_invites, 0);
        assert_eq!(snap.revoked_invites, 0);
        assert_eq!(snap.open_incidents, 1);
        assert_eq!(snap.review_incidents, 1);
        assert_eq!(snap.resolved_incidents, 1);
        assert_eq!(snap.audit_events, s.agency.audit.len());
        assert!(snap.last_check.is_some());
        assert!(!snap.owner_bound, "no account bound in the headless scene");
    }

    #[test]
    fn role_preview_is_owner_gated_and_exit_returns_owner() {
        let mut s = courier_state();
        assert_eq!(s.agency.role_view, FleetRole::Owner);
        assert!(set_role_view(&mut s, FleetRole::Analyst));
        assert_eq!(s.agency.role_view, FleetRole::Analyst);
        assert!(!set_role_view(&mut s, FleetRole::Safety), "no cross-switch");
        assert_eq!(s.agency.role_view, FleetRole::Analyst);
        assert!(exit_role_preview(&mut s));
        assert_eq!(s.agency.role_view, FleetRole::Owner);
        assert!(!exit_role_preview(&mut s));
        let views = s
            .agency
            .audit
            .iter()
            .filter(|event| event.action == AuditAction::RoleView)
            .count();
        assert_eq!(views, 2);
    }

    #[test]
    fn selected_pill_uses_design_tokens() {
        for style in crate::theme::ThemeStyle::ALL {
            for dark in [true, false] {
                let t = crate::theme::tokens(dark, style);
                let (fill, fg, border) = radio_pill_colors(true, &t);
                assert_eq!(fill, t.accent_soft);
                assert_eq!(fg, t.accent_text);
                assert_eq!(border, t.accent_border, "selected pill uses the accent hairline");
                let (fill, fg, border) = radio_pill_colors(false, &t);
                assert_eq!(fill, t.control);
                assert_eq!(fg, t.text);
                assert_eq!(border, t.control_border);
            }
        }
    }

    #[test]
    fn invite_reference_length_is_bounded_to_40_and_rejects_contacts() {
        let mut s = courier_state();
        s.fleet.config_error = Some("test".to_string());
        let now = unix_now();
        s.agency.invites.push(Invite {
            id: 1,
            label: "existing".to_string(),
            created_at: now,
            expires_at: now + INVITE_TTL_SECS,
            revoked_at: None,
        });
        for (label, ok) in [
            ("x".repeat(40), false),
            ("x".repeat(41), false),
            ("ana@lumon.cr".to_string(), false),
            ("+506 8888 8888".to_string(), false),
            ("Turno mañana".to_string(), false),
        ] {
            open_invite(&mut s);
            if let Some(draft) = s.agency.invite_modal.as_mut() {
                draft.label.replace_text(&label);
            }
            // Invalid labels are rejected by validation; valid labels still
            // require a configured Fleet Node.
            assert_eq!(save_invite(&mut s), ok, "label len {}", label.chars().count());
        }
        assert_eq!(s.agency.invites.len(), 1, "nothing local was appended");
    }

    #[test]
    fn reason_limit_matches_audit_truncation() {
        let mut s = courier_state();
        agency::load_sample(&mut s);
        // record_audit never exceeds MAX_REASON_CHARS.
        record_audit(&mut s, AuditAction::DiagnosticsRun, "Nodo", "r".repeat(400));
        let last = s.agency.audit.last().expect("audit");
        assert_eq!(last.reason.chars().count(), MAX_REASON_CHARS);

        let now = unix_now();
        s.agency.invites = vec![
            Invite {
                id: 1,
                label: "Turno 1".to_string(),
                created_at: now,
                expires_at: now + INVITE_TTL_SECS,
                revoked_at: None,
            },
            Invite {
                id: 2,
                label: "Turno 2".to_string(),
                created_at: now,
                expires_at: now + INVITE_TTL_SECS,
                revoked_at: None,
            },
        ];
        s.agency.next_invite_id = 3;
        assert!(!revoke_invite(&mut s, 1, &"r".repeat(MAX_REASON_CHARS + 1)));
        assert!(revoke_invite(&mut s, 1, &"r".repeat(MAX_REASON_CHARS)));
        let audit = s
            .agency
            .audit
            .iter()
            .rev()
            .find(|event| event.action == AuditAction::InviteRevoke)
            .expect("revoke audit");
        assert_eq!(audit.reason.chars().count(), MAX_REASON_CHARS);

        let audit_len = s.agency.audit.len();
        assert!(!revoke_invite(&mut s, 2, &"r".repeat(MAX_REASON_CHARS + 1)));
        assert_eq!(s.agency.audit.len(), audit_len, "rejected reason adds no audit");
    }

    #[test]
    fn agency_rename_is_guarded_by_can() {
        let mut owner = courier_state();
        agency::load_sample(&mut owner);
        agency::open_rename(&mut owner);
        assert!(owner.agency.rename_open);
        agency::close_rename(&mut owner);

        let mut dispatcher = courier_state();
        agency::load_sample(&mut dispatcher);
        assert!(set_role_view(&mut dispatcher, FleetRole::Dispatcher));
        agency::open_rename(&mut dispatcher);
        assert!(!dispatcher.agency.rename_open, "Dispatcher cannot rename agency");

        let mut safety = courier_state();
        agency::load_sample(&mut safety);
        assert!(set_role_view(&mut safety, FleetRole::Safety));
        agency::open_rename(&mut safety);
        assert!(!safety.agency.rename_open);
    }

    #[test]
    fn retention_scope_can_delete_selected_datasets_only() {
        let mut s = courier_state();
        let now = unix_now();
        let old = now.saturating_sub(200 * 86_400);
        s.agency.retention.audit_days = 30;
        s.agency.retention.incident_days = 30;
        s.agency.audit = vec![AuditEvent {
            id: 1,
            at: old,
            actor: "ana@lumon.cr".to_string(),
            role: FleetRole::Owner,
            action: AuditAction::InviteCreate,
            target: "Invitación #1".to_string(),
            reason: "viejo".to_string(),
        }];
        s.agency.incidents = vec![Incident {
            id: 1,
            courier_id: 1,
            severity: IncidentSeverity::Low,
            category: IncidentCategory::Other,
            description: "Resuelto viejo".to_string(),
            status: IncidentStatus::Resolved,
            created_at: old,
            resolved_at: Some(old),
            resolution: "cerrado".to_string(),
        }];
        s.agency.next_audit_id = 2;
        s.agency.next_incident_id = 2;
        s.agency.retention_scope = RetentionScope {
            locations: false,
            sessions: false,
            invites: false,
            events: false,
            audit: true,
            incidents: false,
        };
        assert!(apply_retention(&mut s, "Solo auditoría"));
        assert!(!s.agency.audit.iter().any(|event| event.id == 1));
        assert_eq!(s.agency.incidents.len(), 1, "incidents untouched");

        // Turning every toggle off blocks the purge.
        set_retention_scope_target(&mut s, RetentionTarget::Audit);
        assert!(!s.agency.retention_scope.any());
        assert!(!apply_retention(&mut s, "Nada"));
    }

    #[test]
    fn reports_match_columns_and_row_count_labels_in_node_mode() {
        let mut s = courier_state();
        let now = fleet_node::unix_ms();
        let config = fleet_node::FleetConfig::from_parts(
            Some("http://127.0.0.1:8788"),
            Some("admin-secret"),
        )
        .unwrap()
        .unwrap();
        s.fleet.set_config(config);
        s.fleet.status = FleetStatus::Online;
        s.fleet.live = true;
        s.fleet.rest_loaded = true;
        s.fleet.snapshot_loaded = true;
        s.fleet.couriers = vec![fleet_protocol::types::CourierSummary {
            member: fleet_protocol::types::MemberSummary {
                id: "member-12345678".into(),
                pairwise_sub: "pairwise".into(),
                status: "active".into(),
                verification_epoch: 1,
                joined_at: now - 1000,
                revoked_at: None,
                profile: None,
            },
            devices: Vec::new(),
            active_shift: Some(fleet_protocol::types::Shift {
                id: "shift-1".into(),
                member_id: "member-12345678".into(),
                device_id: "dev-1".into(),
                status: "active".into(),
                started_at: now - 1000,
                ended_at: None,
                last_heartbeat_at: None,
                last_accepted_seq: 1,
            }),
            latest_location: Some(fleet_protocol::types::LatestLocation {
                member_id: "member-12345678".into(),
                shift_id: "shift-1".into(),
                seq: 1,
                observed_at: now - 2000,
                received_at: now - 1000,
                lat: 9.9907,
                lng: -83.0359,
                accuracy_meters: 12.0,
            }),
            active_session_count: 1,
        }];
        s.fleet.incidents = vec![fleet_protocol::types::Incident {
            id: "inc-1".into(),
            member_id: Some("member-12345678".into()),
            shift_id: None,
            severity: "high".into(),
            category: "road_safety".into(),
            description: "=HYPERLINK(\"http://evil\")".into(),
            status: "open".into(),
            created_at: now,
            updated_at: now,
            resolved_at: None,
            lat: None,
            lng: None,
            accuracy_meters: None,
            created_by: "admin".into(),
        }];
        s.fleet.audit = vec![fleet_protocol::types::AuditEvent {
            id: 1,
            actor_id: "admin".into(),
            action: "incident.created".into(),
            target_id: Some("inc-1".into()),
            reason: Some("+1+1".into()),
            created_at: now,
        }];

        for kind in [ReportKind::Fleet, ReportKind::Incidents, ReportKind::Audit] {
            let csv = report_csv(&s, kind);
            let header = csv.lines().next().expect("header");
            let headers: Vec<&str> = header
                .split(',')
                .map(|cell| cell.trim_matches('"'))
                .collect();
            let summary: Vec<&str> = report_columns_for(&s, kind)
                .split(',')
                .map(str::trim)
                .collect();
            assert_eq!(headers, summary, "node report columns summary");
            assert!(!csv.contains("lat\""));
            assert!(!csv.contains("lng\""));
        }
        let incidents_csv = report_csv(&s, ReportKind::Incidents);
        assert!(incidents_csv.contains("\"'=HYPERLINK"));
        let audit_csv = report_csv(&s, ReportKind::Audit);
        assert!(audit_csv.contains("\"'+1+1\""));
        assert_eq!(report_row_count(&s, ReportKind::Fleet), 1);
        let _ = export_report(&mut s, ReportKind::Fleet);
        assert!(s
            .agency
            .audit
            .last()
            .is_some_and(|event| event.target.contains("1 fila")));
        s.fleet.incidents.push(fleet_protocol::types::Incident {
            id: "inc-2".into(),
            member_id: None,
            shift_id: None,
            severity: "low".into(),
            category: "other".into(),
            description: "Otro".into(),
            status: "resolved".into(),
            created_at: now + 1000,
            updated_at: now + 1000,
            resolved_at: Some(now + 1000),
            lat: None,
            lng: None,
            accuracy_meters: None,
            created_by: "admin".into(),
        });
        assert_eq!(report_row_count(&s, ReportKind::Incidents), 2);
        let _ = export_report(&mut s, ReportKind::Incidents);
        assert!(s
            .agency
            .audit
            .last()
            .is_some_and(|event| event.target.contains("2 filas")));
    }

    #[test]
    fn node_retention_does_not_require_a_local_reason() {
        let mut s = courier_state();
        let config = fleet_node::FleetConfig::from_parts(
            Some("http://127.0.0.1:8788"),
            Some("admin-secret"),
        )
        .unwrap()
        .unwrap();
        s.fleet.set_config(config);
        s.fleet.status = FleetStatus::Error("Sin conexión".to_string());
        s.agency.confirm_modal = Some(ConfirmDraft::new(ConfirmKind::ApplyRetention));
        assert!(!save_confirm(&mut s), "offline node refuses the action");
        let draft = s.agency.confirm_modal.as_ref().expect("confirm stays open");
        let error = draft.error.as_deref().unwrap_or("");
        assert!(
            error.contains("Sin conexión"),
            "error must report the offline node, not a missing reason: {error}"
        );
        assert!(s.agency.retention.is_default());
        assert!(s.agency.audit.is_empty(), "no local audit in node mode");
    }
}
