//! Courier agency operator console.
//!
//! The Courier admin monitors only real couriers from the Fleet Node. A
//! courier joins by redeeming a one-time QR/code invitation from an
//! authenticated session in the Lumon mobile app; shifts, positions and
//! metrics arrive through the Fleet Node over OpenTunnel. Without a node the
//! panel shows an honest "Sin servicio / Solo datos locales" state and never
//! invents couriers or metrics.

use std::time::Duration;

use rune::{Align, El, ScrollSpec, SurfaceFit, TextEdit, col, el, icon, row, text, text_input};

use crate::State;
use crate::agency_ops;
use crate::fleet_node::{self, CourierFix, FleetStatus};
use crate::icons::{
    ACTIVITY_ICON, BANKNOTE_ICON, CHECK_ICON, CUSTOMERS_ICON, LOCK_ICON, REPEAT_ICON,
    TRUCK_ICON, X_ICON,
};
use crate::location;
use crate::roles::{Kpi, empty_state, kpi_row, section_header};
use crate::theme::{self, Tokens};
use crate::view::{interactive, panel_shell};

/// The agency re-checks courier locations every five minutes.
pub const REFRESH_SECS: f64 = 300.0;
/// Invite expiry wake-ups stay bounded by the invite TTL ceiling.
const INVITE_WAKE_MAX_SECS: u64 = agency_ops::INVITE_TTL_SECS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Available,
    Busy,
    Offline,
}

impl Presence {
    pub fn label(self) -> &'static str {
        match self {
            Self::Available => "Disponible",
            Self::Busy => "Ocupado",
            Self::Offline => "Fuera de turno",
        }
    }

    fn short(self) -> &'static str {
        match self {
            Self::Available => "Disponible",
            Self::Busy => "Ocupado",
            Self::Offline => "Sin señal",
        }
    }

    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Busy => "busy",
            Self::Offline => "offline",
        }
    }

    pub(crate) fn from_code(code: &str) -> Option<Self> {
        match code {
            "available" => Some(Self::Available),
            "busy" => Some(Self::Busy),
            "offline" => Some(Self::Offline),
            _ => None,
        }
    }

    pub fn is_active(self) -> bool {
        !matches!(self, Self::Offline)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Courier {
    pub id: u32,
    pub name: String,
    pub presence: Presence,
    pub lat: f32,
    pub lng: f32,
    pub last_fix: Option<f64>,
    pub offers_accepted: u32,
    pub offers_denied: u32,
    pub offers_pending: u32,
    pub deliveries_completed: u32,
}

pub struct AgencyState {
    /// Signed-in Courier admin account that owns this agency (privacy scope).
    pub owner: Option<String>,
    pub name: String,
    pub couriers: Vec<Courier>,
    pub next_id: u32,
    pub selected: Option<u32>,
    pub next_refresh: Option<f64>,
    pub last_refresh: Option<f64>,
    pub refresh_now: bool,
    pub refresh_count: u32,
    /// True while the roster holds the explicit labelled sample fleet.
    pub sample: bool,
    pub rename_open: bool,
    pub rename_draft: TextEdit,
    pub rename_error: Option<String>,
    /// Local pre-invitation records (no secret, QR or redemption).
    pub invites: Vec<agency_ops::Invite>,
    pub invite_modal: Option<agency_ops::InviteDraft>,
    /// Fleet Node invite id whose read-only detail modal is open (session-only).
    pub invite_detail: Option<String>,
    pub next_invite_id: u32,
    pub incidents: Vec<agency_ops::Incident>,
    pub incident_modal: Option<agency_ops::IncidentModal>,
    pub incident_filter: agency_ops::IncidentFilter,
    pub next_incident_id: u32,
    pub audit: Vec<agency_ops::AuditEvent>,
    pub next_audit_id: u32,
    /// Session-only permission preview; never persisted.
    pub role_view: agency_ops::FleetRole,
    pub retention: agency_ops::RetentionPolicy,
    /// Admin-selected datasets for manual retention purge (persisted).
    pub retention_scope: agency_ops::RetentionScope,
    pub diagnostics_last: Option<u64>,
    pub confirm_modal: Option<agency_ops::ConfirmDraft>,
    /// Transient wall-clock seconds refreshed by `advance` and mutations.
    pub now_epoch: u64,
}

impl Default for AgencyState {
    fn default() -> Self {
        Self {
            owner: None,
            name: "Mi agencia".to_string(),
            couriers: Vec::new(),
            next_id: 1,
            selected: None,
            next_refresh: None,
            last_refresh: None,
            refresh_now: false,
            refresh_count: 0,
            sample: false,
            rename_open: false,
            rename_draft: TextEdit::default(),
            rename_error: None,
            invites: Vec::new(),
            invite_modal: None,
            invite_detail: None,
            next_invite_id: 1,
            incidents: Vec::new(),
            incident_modal: None,
            incident_filter: agency_ops::IncidentFilter::All,
            next_incident_id: 1,
            audit: Vec::new(),
            next_audit_id: 1,
            role_view: agency_ops::FleetRole::Owner,
            retention: agency_ops::RetentionPolicy::default(),
            retention_scope: agency_ops::RetentionScope::default(),
            diagnostics_last: None,
            confirm_modal: None,
            now_epoch: agency_ops::unix_now(),
        }
    }
}

/// Bind the agency to the signed-in Courier admin. If another account owned
/// the persisted agency, start a clean agency for this account so dashboard,
/// map and metrics are always scoped to its own agency.
pub fn bind_owner(state: &mut State, email: &str) {
    if state.agency.owner.as_deref() == Some(email) {
        return;
    }
    let previous_owner = state.agency.owner.is_some();
    let mut fresh = AgencyState::default();
    fresh.owner = Some(email.to_string());
    if !previous_owner && state.agency.owner.is_none() {
        // Loaded agency without an owner tag (legacy local file): keep its
        // roster but claim ownership for this account.
        fresh = AgencyState {
            owner: Some(email.to_string()),
            name: state.agency.name.clone(),
            couriers: state.agency.couriers.clone(),
            next_id: state.agency.next_id,
            selected: state.agency.selected,
            next_refresh: state.agency.next_refresh,
            last_refresh: state.agency.last_refresh,
            refresh_now: state.agency.refresh_now,
            refresh_count: state.agency.refresh_count,
            sample: state.agency.sample,
            rename_open: false,
            rename_draft: TextEdit::default(),
            rename_error: None,
            invites: state.agency.invites.clone(),
            invite_modal: None,
            invite_detail: None,
            next_invite_id: state.agency.next_invite_id,
            incidents: state.agency.incidents.clone(),
            incident_modal: None,
            incident_filter: agency_ops::IncidentFilter::All,
            next_incident_id: state.agency.next_incident_id,
            audit: state.agency.audit.clone(),
            next_audit_id: state.agency.next_audit_id,
            role_view: agency_ops::FleetRole::Owner,
            retention: state.agency.retention.clone(),
            retention_scope: state.agency.retention_scope,
            diagnostics_last: state.agency.diagnostics_last,
            confirm_modal: None,
            now_epoch: agency_ops::unix_now(),
        };
    }
    state.agency = fresh;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AgencyMetrics {
    pub total: usize,
    pub active: usize,
    pub busy: usize,
    pub accepted: u32,
    pub denied: u32,
    pub pending: u32,
    pub deliveries: u32,
}

impl AgencyMetrics {
    /// Acceptance rate over decided offers only; pending offers excluded.
    /// `None` when no offer has been accepted or denied yet.
    pub fn acceptance_rate(self) -> Option<f32> {
        let decided = self.accepted + self.denied;
        if decided == 0 {
            None
        } else {
            Some(self.accepted as f32 / decided as f32)
        }
    }
}

pub fn acceptance_rate(courier: &Courier) -> Option<f32> {
    let decided = courier.offers_accepted + courier.offers_denied;
    if decided == 0 {
        None
    } else {
        Some(courier.offers_accepted as f32 / decided as f32)
    }
}

pub fn metrics(s: &State) -> AgencyMetrics {
    let mut m = AgencyMetrics::default();
    for c in &s.agency.couriers {
        m.total += 1;
        if c.presence.is_active() {
            m.active += 1;
        }
        if c.presence == Presence::Busy {
            m.busy += 1;
        }
        m.accepted += c.offers_accepted;
        m.denied += c.offers_denied;
        m.pending += c.offers_pending;
        m.deliveries += c.deliveries_completed;
    }
    m
}

fn rate_label(rate: Option<f32>) -> String {
    match rate {
        Some(rate) => format!("{:.1}%", rate * 100.0).replace('.', ","),
        None => "Sin ofertas aún".to_string(),
    }
}

fn pct_label(rate: Option<f32>) -> String {
    match rate {
        Some(rate) => format!("{:.1}%", rate * 100.0).replace('.', ","),
        None => "—".to_string(),
    }
}

/// Test-fixture position around the bundled map center (never shown in
/// product builds).
fn patrol_position(id: u32, cycle: u32) -> (f32, f32) {
    let center = location::map_bounds_center();
    let angle = id as f32 * 1.7 + cycle as f32 * 0.9;
    let radius = 0.0009 + (id % 3) as f32 * 0.0005;
    let dlat = angle.sin() * radius;
    let dlng = angle.cos() * radius * 1.3;
    (center.0 + dlat, center.1 + dlng)
}

fn fix_label(clock: Option<f64>) -> String {
    match clock {
        Some(_) => "Última posición local registrada".to_string(),
        None => "Sin posición registrada".to_string(),
    }
}

fn manage_couriers(s: &State) -> bool {
    agency_ops::can(
        s.agency.role_view,
        agency_ops::FleetAction::ManageCouriers,
    )
}

pub fn set_presence(s: &mut State, id: u32, presence: Presence) {
    if !manage_couriers(s) {
        return;
    }
    if let Some(courier) = s.agency.couriers.iter_mut().find(|c| c.id == id) {
        courier.presence = presence;
    }
}

pub fn record_offer_accepted(s: &mut State, id: u32) {
    if !manage_couriers(s) {
        return;
    }
    if let Some(courier) = s.agency.couriers.iter_mut().find(|c| c.id == id) {
        courier.offers_accepted = courier.offers_accepted.saturating_add(1);
        courier.offers_pending = courier.offers_pending.saturating_sub(1);
    }
}

pub fn record_offer_denied(s: &mut State, id: u32) {
    if !manage_couriers(s) {
        return;
    }
    if let Some(courier) = s.agency.couriers.iter_mut().find(|c| c.id == id) {
        courier.offers_denied = courier.offers_denied.saturating_add(1);
        courier.offers_pending = courier.offers_pending.saturating_sub(1);
    }
}

pub fn record_delivery(s: &mut State, id: u32) {
    if !manage_couriers(s) {
        return;
    }
    if let Some(courier) = s.agency.couriers.iter_mut().find(|c| c.id == id) {
        courier.deliveries_completed = courier.deliveries_completed.saturating_add(1);
    }
}

pub fn open_rename(s: &mut State) {
    if !agency_ops::can(
        s.agency.role_view,
        agency_ops::FleetAction::ManageAgency,
    ) {
        return;
    }
    s.agency.rename_draft = TextEdit::new(s.agency.name.clone());
    s.agency.rename_error = None;
    s.agency.rename_open = true;
}

pub fn close_rename(s: &mut State) {
    s.agency.rename_open = false;
    s.agency.rename_error = None;
}

pub fn save_rename(s: &mut State) {
    if !agency_ops::can(
        s.agency.role_view,
        agency_ops::FleetAction::ManageAgency,
    ) {
        s.agency.rename_error =
            Some("Sin permiso para administrar la agencia.".to_string());
        return;
    }
    let name = s.agency.rename_draft.text.trim().to_string();
    if name.is_empty() {
        s.agency.rename_error = Some("Ingresa el nombre de tu agencia.".to_string());
        return;
    }
    if name.chars().count() > 80 {
        s.agency.rename_error = Some("El nombre admite hasta 80 caracteres.".to_string());
        return;
    }
    s.agency.name = name.clone();
    s.agency.rename_open = false;
    s.agency.rename_error = None;
    agency_ops::record_audit(
        s,
        agency_ops::AuditAction::AgencyRename,
        "Agencia",
        name,
    );
}

pub(crate) fn remove_courier_with_reason(s: &mut State, id: u32, reason: &str) -> bool {
    if !manage_couriers(s) {
        return false;
    }
    let Some(name) = s
        .agency
        .couriers
        .iter()
        .find(|c| c.id == id)
        .map(|c| c.name.clone())
    else {
        return false;
    };
    s.agency.couriers.retain(|c| c.id != id);
    if s.agency.selected == Some(id) {
        s.agency.selected = s.agency.couriers.first().map(|c| c.id);
    }
    if s.agency.couriers.is_empty() {
        s.agency.next_refresh = None;
        s.agency.last_refresh = None;
        s.agency.sample = false;
        s.agency.name = "Mi agencia".to_string();
    }
    agency_ops::record_audit(
        s,
        agency_ops::AuditAction::CourierRemove,
        format!("Courier #{id} · {name}"),
        reason,
    );
    true
}

#[allow(dead_code)]
pub fn remove_courier(s: &mut State, id: u32) {
    let _ = remove_courier_with_reason(s, id, "Quitar courier");
}

pub fn request_refresh(s: &mut State) {
    if !manage_couriers(s) {
        return;
    }
    s.agency.refresh_now = true;
}

/// Test-only fixture for legacy local operational tests. Product builds never
/// expose a sample fleet: real couriers come only from the Fleet Node.
#[cfg(test)]
pub fn load_sample(s: &mut State) {
    if !agency_ops::can(
        s.agency.role_view,
        agency_ops::FleetAction::ManageAgency,
    ) {
        return;
    }
    agency_ops::clear_operational_records(s);
    let ids = [1, 2, 3, 4];
    let names = ["Ana Rojas", "Luis Vargas", "Marta Solís", "Diego Mora"];
    let presences = [
        Presence::Available,
        Presence::Busy,
        Presence::Offline,
        Presence::Busy,
    ];
    let metrics = [
        (18u32, 2u32, 1u32, 15u32),
        (14, 4, 2, 11),
        (9, 3, 0, 7),
        (21, 1, 3, 18),
    ];
    s.agency.couriers.clear();
    s.agency.refresh_count = 0;
    s.agency.last_refresh = None;
    s.agency.next_refresh = None;
    for i in 0..4 {
        let id = ids[i];
        let (lat, lng) = patrol_position(id, 0);
        let (accepted, denied, pending, deliveries) = metrics[i];
        s.agency.couriers.push(Courier {
            id,
            name: names[i].to_string(),
            presence: presences[i],
            lat,
            lng,
            last_fix: None,
            offers_accepted: accepted,
            offers_denied: denied,
            offers_pending: pending,
            deliveries_completed: deliveries,
        });
    }
    s.agency.next_id = 5;
    s.agency.selected = Some(1);
    s.agency.sample = true;
    s.agency.name = "Agencia de ejemplo".to_string();
    s.agency.refresh_now = true;
    agency_ops::record_audit(
        s,
        agency_ops::AuditAction::SampleLoad,
        "Flota de ejemplo",
        "Carga local",
    );
}

/// Poll hook: refresh courier locations every five minutes (or on demand)
/// and arm the next wake-up. Returns `true` when state changed.
pub fn advance(s: &mut State, clock: f64, tx: &mut rune::Tx) -> bool {
    let old_now = s.agency.now_epoch;
    let now = agency_ops::unix_now();
    s.agency.now_epoch = now;
    let mut invite_expired = false;
    let mut next_expiry: Option<u64> = None;
    for invite in &s.agency.invites {
        if invite.revoked_at.is_some() {
            continue;
        }
        if invite.expires_at > old_now && invite.expires_at <= now {
            invite_expired = true;
        }
        if invite.expires_at > now {
            next_expiry = Some(match next_expiry {
                Some(current) => current.min(invite.expires_at),
                None => invite.expires_at,
            });
        }
    }
    if let Some(expires_at) = next_expiry {
        // Bounded wake-up: never sleep more than the invite TTL ceiling, and
        // wake exactly when the earliest pending invite expires so an idle
        // screen flips it from Pendiente to Vencida without user input.
        let wait = expires_at.saturating_sub(now).clamp(1, INVITE_WAKE_MAX_SECS);
        tx.wake_after(Duration::from_secs(wait));
    }
    if s.agency.couriers.is_empty() {
        if s.agency.next_refresh.is_some() || s.agency.last_refresh.is_some() {
            s.agency.next_refresh = None;
            s.agency.last_refresh = None;
            return true;
        }
        return invite_expired;
    }
    if s.agency.next_refresh.is_none() {
        if s.agency.last_refresh.is_none() {
            // Restored or freshly added roster: take its first verified fix
            // on the next poll, then run the 5-minute cycle.
            s.agency.refresh_now = true;
        } else {
            s.agency.next_refresh = Some(clock + REFRESH_SECS);
            tx.wake_after(Duration::from_secs_f64(REFRESH_SECS));
            return invite_expired;
        }
    }
    let due = s.agency.refresh_now
        || s
            .agency
            .next_refresh
            .is_some_and(|next| clock >= next - 1e-6);
    if !due {
        return invite_expired;
    }
    s.agency.refresh_now = false;
    s.agency.refresh_count = s.agency.refresh_count.wrapping_add(1).max(1);
    let cycle = s.agency.refresh_count;
    for courier in &mut s.agency.couriers {
        if courier.presence.is_active() {
            let (lat, lng) = patrol_position(courier.id, cycle);
            courier.lat = lat;
            courier.lng = lng;
            courier.last_fix = Some(clock);
        }
    }
    s.agency.last_refresh = Some(clock);
    s.agency.next_refresh = Some(clock + REFRESH_SECS);
    tx.wake_after(Duration::from_secs_f64(REFRESH_SECS));
    true
}

// ---------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------

fn presence_colors(presence: Presence, t: &Tokens) -> (rune::Color, rune::Color) {
    match presence {
        Presence::Available => (t.accent, t.on_accent),
        Presence::Busy => (t.warning, t.canvas),
        Presence::Offline => (t.control_strong, t.text_secondary),
    }
}

fn presence_pill(presence: Presence, t: &Tokens) -> El {
    let (fg, _) = presence_colors(presence, t);
    let soft = match presence {
        Presence::Available => t.success_soft,
        Presence::Busy => t.warning_soft,
        Presence::Offline => t.control_strong,
    };
    row()
        .key(format!("agency-presence-{}", presence.code()))
        .h(22.0)
        .px(8.0)
        .gap(5.0)
        .radius(11.0)
        .center_y()
        .fill(soft)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(el().size(6.0, 6.0).radius(3.0).fill(fg))
        .child(
            text(presence.short())
                .font(theme::CHIP_SUB)
                .color(if presence == Presence::Offline {
                    t.text_secondary
                } else {
                    t.text
                }),
        )
}

fn pill_button(
    key: String,
    label: &'static str,
    t: &Tokens,
    primary: bool,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let is_default = key == "agency-add-save" || key == "agency-rename-save";
    let mut button = interactive(
        row()
            .key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .h(34.0)
            .px(12.0)
            .gap(6.0)
            .radius(17.0)
            .center_y()
            .fill(if primary { t.accent } else { t.panel })
            .border(1.0, if primary { t.accent } else { t.panel_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if primary { t.accent_hover } else { t.control_strong })
            .press_fill(if primary { t.accent_press } else { t.control_strong })
            .on_press(move |state: &mut State| on_press(state))
            .child(
                text(label)
                    .font(theme::TAB_LABEL)
                    .color(if primary { t.on_accent } else { t.text }),
            ),
    );
    if is_default {
        button = button.default_button();
    }
    button
}

fn badge(label: String, t: &Tokens) -> El {
    row()
        .h(22.0)
        .px(9.0)
        .radius(11.0)
        .center_y()
        .fill(t.control_strong)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(text(label).font(theme::CHIP_SUB).color(t.text_secondary))
}

/// Courier admin dashboard: real Fleet Node metrics only.
pub fn dashboard_panel(s: &State, t: &Tokens) -> El {
    if s.fleet.configured() {
        return node_dashboard_panel(s, t);
    }
    service_unavailable_panel(
        s,
        t,
        "agency-scroll",
        "agency-empty",
        "Sin servicio",
        "Sin couriers vinculados",
        "Solo se muestran couriers reales vinculados con invitación QR o código. Activa Fleet Node para encender el servicio local.",
    )
}

/// Honest no-service shell used while the Fleet Node is not configured.
fn service_unavailable_panel(
    s: &State,
    t: &Tokens,
    scroll_key: &'static str,
    empty_key: &'static str,
    status: &'static str,
    title: &'static str,
    body: &'static str,
) -> El {
    let can_admin = agency_ops::can(
        s.agency.role_view,
        agency_ops::FleetAction::RunDiagnostics,
    );
    let can_manage_agency = agency_ops::can(
        s.agency.role_view,
        agency_ops::FleetAction::ManageAgency,
    );
    let mut actions = row().flex_wrap().gap(8.0);
    if can_manage_agency {
        actions = actions.child(pill_button(
            "agency-node-enable".to_string(),
            "Activar Fleet Node",
            t,
            true,
            |state| {
                let _ = crate::fleet_node::activate_local(state);
            },
        ));
    }
    if can_admin {
        actions = actions.child(pill_button(
            "agency-open-admin".to_string(),
            "Abrir Administración",
            t,
            false,
            |state| state.selected = 6,
        ));
    }
    let action = (can_manage_agency || can_admin).then_some(actions);
    let mut content = col()
        .key(scroll_key)
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(18.0)
        .child(
            row()
                .key("agency-head")
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(
                    col()
                        .gap(1.0)
                        .child(
                            text("AGENCIA")
                                .font(theme::EYEBROW)
                                .color(t.accent_text),
                        )
                        .child(
                            text(s.agency.name.clone())
                                .font(theme::SECTION_TITLE)
                                .color(t.text)
                                .truncate(),
                        ),
                )
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(badge("Solo datos locales".to_string(), t))
                        .child(badge(status.to_string(), t))
                        .child(if can_manage_agency {
                            pill_button(
                                "agency-rename-open".to_string(),
                                "Renombrar",
                                t,
                                false,
                                open_rename,
                            )
                        } else {
                            el().hidden(true)
                        }),
                ),
        )
        .child(empty_state(
            empty_key,
            &CUSTOMERS_ICON,
            title,
            body,
            action,
            t,
        ));
    if let Some(error) = &s.fleet.action_error {
        content = content.child(crate::merchant_ui::info_note(error.clone(), t));
    }
    panel_shell("panel-left", t).child(content)
}

/// Couriers roster for the Courier admin "Couriers" section.
pub fn couriers_panel(s: &State, t: &Tokens) -> El {
    if s.fleet.configured() {
        return node_couriers_panel(s, t);
    }
    service_unavailable_panel(
        s,
        t,
        "agency-roster-scroll",
        "agency-roster-empty",
        "Sin servicio",
        "Couriers solo por invitación real",
        "Un courier se agrega cuando canjea una invitación QR o código desde la app Lumon móvil. Sin alta manual ni datos de ejemplo.",
    )
}

// ---------------------------------------------------------------------------
// Fleet Node dashboard / roster (real node data, stale markers, no fake live)
// ---------------------------------------------------------------------------

pub(crate) fn node_status_colors(
    status: &FleetStatus,
    t: &Tokens,
) -> (rune::Color, rune::Color, rune::Color) {
    match status {
        FleetStatus::Disabled => (t.control_strong, t.text_secondary, t.text_secondary),
        FleetStatus::Connecting | FleetStatus::Reconnecting => {
            (t.warning_soft, t.warning, t.warning)
        }
        FleetStatus::Online => (t.success_soft, t.success, t.success),
        FleetStatus::Error(_) => (t.danger_soft, t.danger, t.danger),
    }
}

pub(crate) fn node_status_badge(key: String, fleet: &fleet_node::FleetState, t: &Tokens) -> El {
    let (fill, fg, dot) = node_status_colors(&fleet.status, t);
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
            text(fleet.status.badge_label().to_string())
                .font(theme::CHIP_SUB)
                .color(fg)
                .truncate(),
        )
}

fn node_fix_copy(
    courier: &fleet_protocol::types::CourierSummary,
    fix: CourierFix,
) -> (&'static str, String) {
    if courier.member.status != "active" {
        return (
            "Revocado",
            "Membresía revocada en el Fleet Node.".to_string(),
        );
    }
    match fix {
        CourierFix::Live { .. } => {
            let detail = courier
                .latest_location
                .as_ref()
                .map(|location| {
                    format!(
                        "En vivo · observado {} · recibido {} · precisión {:.0} m",
                        fleet_node::format_node_timestamp(location.observed_at),
                        fleet_node::format_node_timestamp(location.received_at),
                        location.accuracy_meters
                    )
                })
                .unwrap_or_else(|| "En vivo".to_string());
            ("En vivo", detail)
        }
        CourierFix::Stale { observed_at, .. } => {
            let prefix = if courier.active_shift.is_none() {
                "Fuera de turno"
            } else {
                "Sin señal"
            };
            (
                "Sin señal",
                format!(
                    "{prefix} · última señal {} (no se muestra como actual)",
                    fleet_node::format_node_timestamp(observed_at)
                ),
            )
        }
        CourierFix::None => {
            if courier.active_shift.is_some() {
                ("Sin ubicación", "En turno sin posición registrada.".to_string())
            } else {
                ("Fuera de turno", "Sin turno activo en el Fleet Node.".to_string())
            }
        }
    }
}

fn node_empty_or_loading(s: &State, t: &Tokens, key: &'static str) -> El {
    let can_check = agency_ops::can(
        s.agency.role_view,
        agency_ops::FleetAction::RunDiagnostics,
    );
    let action = if can_check {
        Some(pill_button(
            "agency-node-retry".to_string(),
            "Comprobar ahora",
            t,
            true,
            |state| {
                let _ = fleet_node::request_refresh(state);
            },
        ))
    } else {
        None
    };
    let (title, body) = if matches!(s.fleet.status, FleetStatus::Error(_)) {
        (
            "Sin conexión con el Fleet Node",
            "No hay datos del nodo todavía. Comprueba la URL y el token de administración y vuelve a intentar.",
        )
    } else {
        (
            "Conectando al Fleet Node",
            "Esperando datos del nodo.",
        )
    };
    empty_state(key, &ACTIVITY_ICON, title, body, action, t)
}

fn node_dashboard_panel(s: &State, t: &Tokens) -> El {
    let fleet = &s.fleet;
    let online = fleet.online();
    let now = fleet.node_now_ms();
    let total = fleet.couriers.len();
    let mut fresh = 0usize;
    let mut stale = 0usize;
    for courier in &fleet.couriers {
        match fleet_node::courier_fix(courier, now, online) {
            CourierFix::Live { .. } => fresh += 1,
            CourierFix::Stale { .. } => stale += 1,
            CourierFix::None => {}
        }
    }
    let can_view_map = agency_ops::can(
        s.agency.role_view,
        agency_ops::FleetAction::ViewFleetMap,
    );
    let can_view_roster = agency_ops::can(
        s.agency.role_view,
        agency_ops::FleetAction::ViewRoster,
    );
    let title = fleet
        .agency_id
        .clone()
        .unwrap_or_else(|| "Fleet Node".to_string());
    let can_manage_agency = agency_ops::can(
        s.agency.role_view,
        agency_ops::FleetAction::ManageAgency,
    );
    let mut head_actions = row()
        .center_y()
        .gap(8.0)
        .child(node_status_badge(
            "agency-node-head-badge".to_string(),
            fleet,
            t,
        ))
        .child(badge(
            if online {
                "Datos del nodo".to_string()
            } else {
                "Última señal".to_string()
            },
            t,
        ));
    if can_manage_agency {
        head_actions = head_actions.child(pill_button(
            "agency-rename-open".to_string(),
            "Renombrar",
            t,
            false,
            open_rename,
        ));
    }

    let mut content = col()
        .key("agency-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(18.0)
        .child(
            row()
                .key("agency-head")
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(
                    col()
                        .gap(1.0)
                        .child(
                            text("AGENCIA · FLEET NODE")
                                .font(theme::EYEBROW)
                                .color(t.accent_text),
                        )
                        .child(
                            text(title)
                                .font(theme::SECTION_TITLE)
                                .color(t.text)
                                .truncate(),
                        ),
                )
                .child(head_actions),
        );

    if !fleet.has_data() {
        let key = if matches!(fleet.status, FleetStatus::Error(_)) {
            "agency-node-error"
        } else {
            "agency-node-loading"
        };
        return panel_shell("panel-left", t).child(content.child(node_empty_or_loading(s, t, key)));
    }

    if !online {
        content = content.child(crate::merchant_ui::info_note(
            "Sin conexión en vivo: las posiciones se muestran como sin señal, nunca como actuales.",
            t,
        ));
    }

    if fleet.couriers.is_empty() {
        let can_invite = agency_ops::can(
            s.agency.role_view,
            agency_ops::FleetAction::ManageInvites,
        );
        let action = if can_invite {
            Some(pill_button(
                "agency-node-invite-first".to_string(),
                "Invitar courier",
                t,
                true,
                |state| agency_ops::open_invite(state),
            ))
        } else {
            None
        };
        content = content.child(empty_state(
            "agency-node-empty-couriers",
            &CUSTOMERS_ICON,
            "Sin couriers vinculados",
            "El panel solo muestra métricas de couriers reales. Genera una invitación QR o código y que el courier la canjee desde su sesión autenticada en la app Lumon móvil.",
            action,
            t,
        ));
        return panel_shell("panel-left", t).child(content);
    }

    content = content.child(crate::merchant_ui::info_note(
        "Métricas del Fleet Node para couriers vinculados a tu agencia.",
        t,
    ));

    let metrics = fleet.metrics.as_ref();
    let (couriers_value, couriers_delta) = metrics
        .map(|m| {
            (
                m.couriers_total.to_string(),
                format!("{} activos · {} revocados", m.couriers_active, m.couriers_revoked),
            )
        })
        .unwrap_or_else(|| ("—".to_string(), "Sin métricas del nodo".to_string()));
    let (shifts_value, shifts_delta) = metrics
        .map(|m| (m.active_shifts.to_string(), format!("{} finalizados", m.shifts_ended)))
        .unwrap_or_else(|| ("—".to_string(), "Sin métricas del nodo".to_string()));
    let (incidents_value, incidents_delta) = metrics
        .map(|m| {
            (
                m.incidents_open.to_string(),
                format!("{} en total", m.incidents_total),
            )
        })
        .unwrap_or_else(|| ("—".to_string(), "Sin métricas del nodo".to_string()));

    content = content.child(kpi_row(
        "agency-kpis",
        [
            Kpi {
                key: "agency-kpi-active",
                eyebrow: "COURIERS VINCULADOS",
                value: couriers_value,
                delta: couriers_delta,
                icon: &ACTIVITY_ICON,
            },
            Kpi {
                key: "agency-kpi-shifts",
                eyebrow: "EN TURNO",
                value: shifts_value,
                delta: shifts_delta,
                icon: &TRUCK_ICON,
            },
            Kpi {
                key: "agency-kpi-locations",
                eyebrow: "UBICACIONES VIGENTES",
                value: fresh.to_string(),
                delta: format!("{} sin señal · {} total", stale, total),
                icon: &CHECK_ICON,
            },
            Kpi {
                key: "agency-kpi-incidents",
                eyebrow: "INCIDENTES ABIERTOS",
                value: incidents_value,
                delta: incidents_delta,
                icon: &BANKNOTE_ICON,
            },
        ],
        t,
    ));

    if can_view_map {
        content = content.child(
            col()
                .key("agency-map-section")
                .w_full()
                .gap(8.0)
                .child(section_header(
                    "agency-map-header",
                    "MAPA EN VIVO",
                    "Couriers del Fleet Node",
                    format!("{} en vivo · {} sin señal", fresh, stale),
                    t,
                ))
                .child(node_fleet_map(s, t))
                .child(node_map_caption(s, t, fresh, stale)),
        );
    } else {
        content = content.child(
            col()
                .key("agency-map-denied")
                .w_full()
                .child(crate::merchant_ui::info_note(
                    "Tu rol local ve agregados sin ubicación.",
                    t,
                )),
        );
    }

    if can_view_roster {
        let selected = fleet
            .selected_courier()
            .or_else(|| fleet.couriers.first());
        if let Some(courier) = selected {
            let fix = fleet_node::courier_fix(courier, now, online);
            content = content.child(node_courier_detail(courier, fix, online, t));
        } else if fleet.has_data() {
            content = content.child(empty_state(
                "agency-node-no-couriers",
                &CUSTOMERS_ICON,
                "Sin couriers en el Fleet Node",
                "Los couriers aparecen aquí cuando se vinculan al nodo con una invitación de un solo uso.",
                None,
                t,
            ));
        }
    }

    panel_shell("panel-left", t).child(content)
}

fn node_fleet_map(s: &State, t: &Tokens) -> El {
    let mut map = el()
        .key("agency-map")
        .w_full()
        .aspect_ratio(768.0 / 310.0)
        .radius(16.0)
        .clip_rounded(16.0)
        .fill(t.control_strong);

    map = map.child(match s.photos.as_ref() {
        Some(photos) => el()
            .key("agency-map-img")
            .w_full()
            .h_full()
            .pixels_fit(photos.map().pixels(), SurfaceFit::Fill),
        None => el().key("agency-map-img").w_full().h_full(),
    });

    // Rolling ten-minute trace for the selected courier, drawn under the live
    // pins so the trail never obscures another courier's current position.
    if let Some(selected) = s.fleet.selected_member.as_deref()
        && let Some(samples) = s.fleet.trails.get(selected)
    {
        let cutoff = s.fleet.node_now_ms().saturating_sub(10 * 60 * 1000);
        let recent: Vec<_> = samples
            .iter()
            .filter(|sample| sample.observed_at >= cutoff)
            .collect();
        let skip = recent.len().saturating_sub(240);
        for (idx, sample) in recent.iter().enumerate().skip(skip) {
            let (x, y) = location::map_frac(sample.lat as f32, sample.lng as f32);
            let is_last = idx + 1 == recent.len();
            map = map.child(
                el().key(format!("agency-trail-dot-{idx}"))
                    .inert()
                    .absolute_frac(x, y)
                    .offset(if is_last { -4.0 } else { -3.0 }, if is_last { -4.0 } else { -3.0 })
                    .size(if is_last { 8.0 } else { 6.0 }, if is_last { 8.0 } else { 6.0 })
                    .radius(if is_last { 4.0 } else { 3.0 })
                    .fill(t.accent.alpha(if is_last { 0.95 } else { 0.42 }))
                    .border(1.0, t.panel),
            );
        }
    }

    let online = s.fleet.online();
    let now = s.fleet.node_now_ms();
    for (idx, courier) in s.fleet.couriers.iter().enumerate() {
        let CourierFix::Live { lat, lng } = fleet_node::courier_fix(courier, now, online) else {
            continue;
        };
        let (x, y) = location::map_frac(lat as f32, lng as f32);
        let selected = s
            .fleet
            .selected_member
            .as_deref()
            .is_some_and(|id| id == courier.member.id);
        let coord = format!("{lat:.4}, {lng:.4}");
        let label = format!(
            "{} · En vivo · {coord}",
            fleet_node::courier_label(courier)
        );
        let member_id = courier.member.id.clone();
        let pin = el()
            .key(format!("agency-node-pin-{idx}"))
            .role("button")
            .label(label.clone())
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .absolute_frac(x, y)
            .offset(-12.0, -12.0)
            .size(24.0, 24.0)
            .radius(12.0)
            .center()
            .fill(t.accent)
            .border(if selected { 2.5 } else { 1.5 }, if selected { t.text } else { t.panel })
            .child(text("C").font(theme::SMALL_BOLD).color(t.on_accent))
            .help(label)
            .on_press(move |state: &mut State| {
                state.fleet.selected_member = Some(member_id.clone());
            });
        map = map.child(interactive(pin));
    }

    if let Some(courier) = s.fleet.selected_courier()
        && let CourierFix::Live { lat, lng } = fleet_node::courier_fix(courier, now, online)
    {
        let (x, y) = location::map_frac(lat as f32, lng as f32);
        map = map.child(
            el().key("agency-node-pin-halo")
                .inert()
                .absolute_frac(x, y)
                .offset(-18.0, -18.0)
                .size(36.0, 36.0)
                .radius(18.0)
                .border(1.5, t.accent.alpha(0.75))
                .fill(t.accent.alpha(0.08)),
        );
    }

    let frame = el()
        .key("agency-map-border")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(16.0)
        .border(1.0, t.panel_border)
        .inert();
    map.child(frame)
}

fn node_map_caption(s: &State, t: &Tokens, fresh: usize, stale: usize) -> El {
    let fleet = &s.fleet;
    let last = fleet
        .last_sync_ms
        .map(fleet_node::format_node_timestamp)
        .unwrap_or_else(|| "sin sincronizar".to_string());
    let status_copy = if fleet.online() {
        format!("En vivo · sync {last}")
    } else {
        format!("Sin conexión · última sync {last}")
    };
    let mut legend = row()
        .key("agency-node-legend")
        .flex_wrap()
        .center_y()
        .gap(10.0)
        .child(
            row()
                .center_y()
                .gap(5.0)
                .child(el().size(8.0, 8.0).radius(4.0).fill(t.accent))
                .child(
                    text(format!("{fresh} en vivo"))
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary),
                ),
        )
        .child(
            row()
                .center_y()
                .gap(5.0)
                .child(el().size(8.0, 8.0).radius(4.0).fill(t.text_secondary))
                .child(
                    text(format!("{stale} sin señal"))
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary),
                ),
        );
    if !fleet.online() {
        legend = legend.child(
            text("Posiciones sin conexión no se muestran como actuales")
                .font(theme::CHIP_SUB)
                .color(t.text_secondary),
        );
    }
    col()
        .key("agency-map-caption")
        .w_full()
        .gap(6.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    text("© OpenStreetMap contributors")
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary),
                )
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text(status_copy)
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary),
                        )
                        .child(
                            interactive(
                                row()
                                    .key("agency-refresh")
                                    .role("button")
                                    .label("Actualizar datos del Fleet Node")
                                    .focusable(true)
                                    .press_on_return()
                                    .focus_ring(2.0, 2.0, t.accent)
                                    .h(28.0)
                                    .px(10.0)
                                    .gap(5.0)
                                    .radius(14.0)
                                    .center_y()
                                    .fill(t.panel)
                                    .border(1.0, t.panel_border)
                                    .border_layout()
                                    .hover(t.hover)
                                    .press(t.press)
                                    .on_press(|state: &mut State| {
                                        let _ = fleet_node::request_refresh(state);
                                    })
                                    .child(icon(&REPEAT_ICON, 12.0).color(t.text_secondary))
                                    .child(
                                        text("Actualizar")
                                            .font(theme::CHIP_SUB)
                                            .color(t.text),
                                    ),
                            ),
                        ),
                ),
        )
        .child(legend)
}

fn node_courier_detail(
    courier: &fleet_protocol::types::CourierSummary,
    fix: CourierFix,
    online: bool,
    t: &Tokens,
) -> El {
    let (fix_short, fix_detail) = node_fix_copy(courier, fix);
    let label = fleet_node::courier_label(courier);
    let status = if courier.member.status == "active" {
        "Activo"
    } else {
        "Revocado"
    };
    let zone = match fix {
        CourierFix::Live { lat, lng } | CourierFix::Stale { lat, lng, .. } => {
            format!("{lat:.4}, {lng:.4}")
        }
        CourierFix::None => "Sin ubicación".to_string(),
    };
    let shift = match &courier.active_shift {
        Some(shift) => format!(
            "Activo desde {}",
            fleet_node::format_node_timestamp(shift.started_at)
        ),
        None => "Sin turno".to_string(),
    };
    let mut stat_row = row().w_full().flex_wrap().gap(8.0);
    for (label, value, key) in [
        ("Estado miembro", status.to_string(), "member"),
        ("Ubicación", fix_short.to_string(), "fix"),
        ("Dispositivos", courier.devices.len().to_string(), "devices"),
        (
            "Sesiones activas",
            courier.active_session_count.max(0).to_string(),
            "sessions",
        ),
        ("Turno", shift, "shift"),
    ] {
        stat_row = stat_row.child(
            col()
                .key(format!("agency-node-stat-{key}"))
                .min_w(112.0)
                .grow(1.0)
                .px(12.0)
                .py(10.0)
                .gap(2.0)
                .radius(12.0)
                .fill(t.panel)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(
                    text(label)
                        .font(theme::EYEBROW)
                        .color(t.text_secondary)
                        .truncate(),
                )
                .child(
                    text(value)
                        .font(theme::PRICE_LG)
                        .color(t.text)
                        .truncate(),
                ),
        );
    }
    let mut detail = col()
        .key("agency-node-detail")
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    el().size(40.0, 40.0)
                        .radius(12.0)
                        .center()
                        .fill(t.accent_soft)
                        .child(icon(&CUSTOMERS_ICON, 18.0).color(t.accent_text)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(label)
                                .font(theme::CARD_TITLE)
                                .color(t.text)
                                .truncate(),
                        )
                        .child(
                            text(format!("{zone} · {fix_short}"))
                                .font(theme::CAPTION)
                                .color(t.text_secondary)
                                .truncate(),
                        ),
                )
                .child(badge(status.to_string(), t)),
        )
        .child(stat_row)
        .child(
            text(fix_detail)
                .font(theme::CHIP_SUB)
                .color(t.text_secondary)
                .wrap(),
        );
    if !online {
        detail = detail.child(
            text("Sin conexión en vivo: esta última señal no se muestra como ubicación actual.")
                .font(theme::CHIP_SUB)
                .color(t.text_secondary)
                .wrap(),
        );
    }
    col()
        .key("agency-node-detail-section")
        .w_full()
        .gap(8.0)
        .child(section_header(
            "agency-node-detail-header",
            "COURIER DEL NODO",
            "Datos del nodo",
            status.to_string(),
            t,
        ))
        .child(detail)
}

fn node_couriers_panel(s: &State, t: &Tokens) -> El {
    let can_view_roster = agency_ops::can(
        s.agency.role_view,
        agency_ops::FleetAction::ViewRoster,
    );
    let can_invite = agency_ops::can(
        s.agency.role_view,
        agency_ops::FleetAction::ManageInvites,
    );
    let total = s.fleet.couriers.len();
    let count = match total {
        1 => "1 courier".to_string(),
        n => format!("{n} couriers"),
    };
    let mut header_actions = row().center_y().gap(8.0).child(node_status_badge(
        "agency-node-roster-badge".to_string(),
        &s.fleet,
        t,
    ));
    if can_invite {
        header_actions = header_actions.child(pill_button(
            "agency-node-invite".to_string(),
            "Invitar courier",
            t,
            false,
            |state| agency_ops::open_invite(state),
        ));
    }
    if can_view_roster {
        header_actions = header_actions.child(pill_button(
            "agency-refresh-roster".to_string(),
            "Actualizar",
            t,
            false,
            |state| {
                let _ = fleet_node::request_refresh(state);
            },
        ));
    }

    let body = if !can_view_roster {
        empty_state(
            "agency-roster-denied",
            &LOCK_ICON,
            "Sin permiso para ver couriers",
            "Tu rol local ve agregados sin el detalle del equipo. Vuelve a la vista de propietario en Administración para ver la lista.",
            None,
            t,
        )
    } else if !s.fleet.has_data() {
        node_empty_or_loading(
            s,
            t,
            if matches!(s.fleet.status, FleetStatus::Error(_)) {
                "agency-node-roster-error"
            } else {
                "agency-node-roster-loading"
            },
        )
    } else if total == 0 {
        let action = if can_invite {
            Some(pill_button(
                "agency-node-roster-invite-empty".to_string(),
                "Nueva invitación",
                t,
                true,
                |state| agency_ops::open_invite(state),
            ))
        } else {
            None
        };
        empty_state(
            "agency-node-roster-empty",
            &CUSTOMERS_ICON,
            "Sin couriers en el Fleet Node",
            "Los couriers solo aparecen cuando inician sesión en la app Lumon móvil y canjean una invitación QR o código de un solo uso.",
            action,
            t,
        )
    } else {
        let online = s.fleet.online();
        let now = s.fleet.node_now_ms();
        let mut list = col().key("agency-node-roster-list").w_full().gap(10.0);
        for (idx, courier) in s.fleet.couriers.iter().enumerate() {
            let fix = fleet_node::courier_fix(courier, now, online);
            let (fix_short, fix_detail) = node_fix_copy(courier, fix);
            let label = fleet_node::courier_label(courier);
            let selected = s.fleet.selected_member.as_deref().is_some_and(|id| id == courier.member.id);
            let member_id = courier.member.id.clone();
            let shift = match &courier.active_shift {
                Some(shift) => format!(
                    "Turno activo desde {}",
                    fleet_node::format_node_timestamp(shift.started_at)
                ),
                None => "Sin turno activo".to_string(),
            };
            list = list.child(interactive(
                col()
                    .key(format!("agency-node-courier-{idx}"))
                    .role("button")
                    .label(format!("{label}, {fix_short}"))
                    .checked(selected)
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(2.0, 2.0, t.accent)
                    .w_full()
                    .padding(12.0)
                    .gap(6.0)
                    .radius(14.0)
                    .fill(if selected { t.accent_soft } else { t.control })
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .hover(t.hover)
                    .press(t.press)
                    .on_press(move |state: &mut State| {
                        state.fleet.selected_member = Some(member_id.clone());
                        state.selected = 0;
                    })
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(10.0)
                            .child(
                                el().size(38.0, 38.0)
                                    .radius(12.0)
                                    .center()
                                    .fill(t.panel)
                                    .border(1.0, t.panel_border)
                                    .border_layout()
                                    .child(icon(&CUSTOMERS_ICON, 17.0).color(t.accent_text)),
                            )
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(1.0)
                                    .child(
                                        text(label)
                                            .font(theme::CARD_TITLE)
                                            .color(t.text)
                                            .truncate(),
                                    )
                                    .child(
                                        text(format!(
                                            "{} · {} · {}",
                                            if courier.member.status == "active" {
                                                "Activo"
                                            } else {
                                                "Revocado"
                                            },
                                            courier.devices.len(),
                                            plural_text(courier.active_session_count.max(0) as usize, "sesión", "sesiones")
                                        ))
                                        .font(theme::CHIP_SUB)
                                        .color(t.text_secondary)
                                        .truncate(),
                                    ),
                            )
                            .child(badge(fix_short.to_string(), t)),
                    )
                    .child(
                        text(fix_detail)
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary)
                            .wrap(),
                    )
                    .child(
                        text(shift)
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary)
                            .wrap(),
                    ),
            ));
        }
        list
    };

    let mut content = col()
        .key("agency-roster-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(
                    col()
                        .gap(1.0)
                        .child(
                            text("FLEET NODE")
                                .font(theme::EYEBROW)
                                .color(t.accent_text),
                        )
                        .child(
                            text(
                                s.fleet
                                    .agency_id
                                    .clone()
                                    .unwrap_or_else(|| "Fleet Node".to_string()),
                            )
                            .font(theme::SECTION_TITLE)
                            .color(t.text)
                            .truncate(),
                        ),
                )
                .child(header_actions),
        )
        .child(section_header(
            "agency-roster-header",
            "EQUIPO",
            "Couriers del nodo",
            count,
            t,
        ));
    if can_view_roster && s.fleet.has_data() {
        content = content
            .child(crate::merchant_ui::info_note(
                "Couriers reales del Fleet Node. Cada uno se vincula con una invitación QR o código de un solo uso desde su sesión autenticada en la app Lumon móvil; no hay alta manual.",
                t,
            ))
            .child(body);
    } else {
        content = content.child(body);
    }
    panel_shell("panel-left", t).child(content)
}

fn plural_text(count: usize, singular: &str, plural: &str) -> String {
    if count == 1 {
        format!("{count} {singular}")
    } else {
        format!("{count} {plural}")
    }
}

/// Modal: rename the admin's own agency.
pub fn rename_modal(s: &State, t: &Tokens) -> El {
    if !s.agency.rename_open {
        return col();
    }
    let close = interactive(
        row()
            .key("agency-rename-close")
            .role("button")
            .label("Cerrar")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .size(30.0, 30.0)
            .radius(15.0)
            .center()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(close_rename)
            .child(icon(&X_ICON, 14.0).color(t.text_secondary)),
    );
    let name_input = text_input(&s.agency.rename_draft, theme::BODY)
        .key("agency-rename-input")
        .label("Nombre de la agencia")
        .placeholder("Ej. Agencia Limón", t.text_secondary)
        .color(t.text)
        .align_y(Align::Center)
        .grow(1.0)
        .shrink()
        .h(38.0)
        .single_line()
        .on_edit_opt(|state: &mut State| Some(&mut state.agency.rename_draft));

    let mut body = col()
        .key("agency-rename-form")
        .role("dialog")
        .label("Renombrar agencia")
        .w(420.0)
        .radius(22.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(22.0)
        .modal_tx(true, |state: &mut State, _tx| close_rename(state))
        .on_escape(|state: &mut State, _tx| close_rename(state))
        .padding(20.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(
                    row()
                        .center_y()
                        .gap(10.0)
                        .child(icon(&ACTIVITY_ICON, 18.0).color(t.accent_text))
                        .child(
                            text("Renombrar agencia")
                                .font(theme::SECTION_TITLE)
                                .color(t.text),
                        ),
                )
                .child(close),
        );
    if let Some(error) = &s.agency.rename_error {
        body = body.child(
            row()
                .key("agency-rename-error")
                .role("alert")
                .w_full()
                .px(12.0)
                .py(9.0)
                .radius(12.0)
                .fill(t.danger_soft)
                .border(1.0, t.danger)
                .border_layout()
                .child(text(error.clone()).font(theme::CHIP_TITLE).color(t.danger).wrap()),
        );
    }
    body = body
        .child(
            row()
                .w_full()
                .radius(14.0)
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .focus_within_ring(1.5, 0.0, t.accent)
                .px(13.0)
                .py(4.0)
                .child(name_input),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .justify_end()
                .gap(8.0)
                .child(pill_button(
                    "agency-rename-cancel".to_string(),
                    "Cancelar",
                    t,
                    false,
                    close_rename,
                ))
                .child(pill_button(
                    "agency-rename-save".to_string(),
                    "Guardar nombre",
                    t,
                    true,
                    save_rename,
                )),
        );

    row()
        .key("agency-rename-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(t.scrim)
        .child(body)
}
