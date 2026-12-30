//! Courier agency operator console.
//!
//! The Courier admin monitors only real couriers from the Fleet Node. A
//! courier joins by redeeming a one-time QR/code invitation from an
//! authenticated session in the Lumon mobile app; shifts, positions and
//! metrics arrive through the Fleet Node over OpenTunnel. Without a node the
//! panel shows an honest "Sin servicio / Solo datos locales" state and never
//! invents couriers or metrics.

use std::time::Duration;

use rune::{Align, El, GrowthSpec, LoopSpec, TextEdit, col, el, icon, row, text, text_input};

use crate::State;
use crate::agency_ops;
use crate::fleet_node::{self, CourierFix, FleetStatus};
use crate::icons::{
    ACTIVITY_ICON, CLOCK_ICON, CUSTOMERS_ICON, LOADER_ICON, LOCATE_ICON, LOCK_ICON,
    MAP_PIN_ICON, MINUS_ICON, PLUS_ICON, REPEAT_ICON, SHIELD_ICON, STAR_ICON, TRASH_ICON,
    TRUCK_ICON, X_ICON,
};
use crate::location;
use crate::merchant_ui;
use crate::roles::empty_state;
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
    /// Fleet Node incident id open in the read-only consult modal (session-only).
    pub incident_detail: Option<String>,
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
    /// Session-only Administración disclosures; never persisted.
    pub admin_tech_open: bool,
    pub admin_cleanup_open: bool,
    pub admin_audit_open: bool,
    pub admin_advanced_open: bool,
    /// Result of the most recent manual connection check (session-only).
    pub admin_check_pending: bool,
    pub admin_check_ok: Option<bool>,
    pub admin_check_at: Option<i64>,
    /// Session-only database protection action state.
    pub admin_security_pending: bool,
    pub admin_security_error: Option<String>,
    pub admin_security_key_missing: bool,
    /// Session-only manual map view. `None` follows the live auto-fit.
    pub map_center: Option<(f32, f32)>,
    pub map_zoom: Option<u8>,
    pub map_drag_start: Option<(f64, f64)>,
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
            incident_detail: None,
            incident_filter: agency_ops::IncidentFilter::All,
            next_incident_id: 1,
            audit: Vec::new(),
            next_audit_id: 1,
            role_view: agency_ops::FleetRole::Owner,
            retention: agency_ops::RetentionPolicy::default(),
            retention_scope: agency_ops::RetentionScope::default(),
            diagnostics_last: None,
            confirm_modal: None,
            admin_tech_open: false,
            admin_cleanup_open: false,
            admin_audit_open: false,
            admin_advanced_open: false,
            admin_check_pending: false,
            admin_check_ok: None,
            admin_check_at: None,
            admin_security_pending: false,
            admin_security_error: None,
            admin_security_key_missing: false,
            map_center: None,
            map_zoom: None,
            map_drag_start: None,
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
    state.roster_query = TextEdit::default();
    state.disclosure.roster_filter = RosterFilter::All;
    let mut fresh = AgencyState::default();
    fresh.owner = Some(email.to_string());
    // Local database protection state is machine-level, not account data.
    fresh.admin_security_pending = state.agency.admin_security_pending;
    fresh.admin_security_error = state.agency.admin_security_error.clone();
    fresh.admin_security_key_missing = state.agency.admin_security_key_missing;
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
            incident_detail: None,
            incident_filter: agency_ops::IncidentFilter::All,
            next_incident_id: state.agency.next_incident_id,
            audit: state.agency.audit.clone(),
            next_audit_id: state.agency.next_audit_id,
            role_view: agency_ops::FleetRole::Owner,
            retention: state.agency.retention.clone(),
            retention_scope: state.agency.retention_scope,
            diagnostics_last: state.agency.diagnostics_last,
            confirm_modal: None,
            admin_tech_open: false,
            admin_cleanup_open: false,
            admin_audit_open: false,
            admin_advanced_open: false,
            admin_check_pending: false,
            admin_check_ok: None,
            admin_check_at: None,
            admin_security_pending: state.agency.admin_security_pending,
            admin_security_error: state.agency.admin_security_error.clone(),
            admin_security_key_missing: state.agency.admin_security_key_missing,
            map_center: None,
            map_zoom: None,
            map_drag_start: None,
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
    crate::fleet_node::sync_fleet_identity(s);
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
    use crate::ui::{ButtonSize, ButtonTone, button};
    let tone = if primary {
        ButtonTone::Primary
    } else {
        ButtonTone::Secondary
    };
    let size = if primary {
        ButtonSize::Regular
    } else {
        ButtonSize::Compact
    };
    let mut button = button(key, label, None, tone, size, None, t, on_press);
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
        .child(text(label).font(theme::CHIP_SUB).color(t.text))
}

/// Courier admin dashboard: real Fleet Node metrics only.
pub fn dashboard_panel(s: &State, t: &Tokens) -> El {
    if s.fleet.configured() {
        return node_dashboard_panel(s, t);
    }
    service_unavailable_panel(s, t, "agency-scroll", "agency-empty")
}

/// A first visit explains the whole path before asking the owner to activate.
fn service_unavailable_panel(s: &State, t: &Tokens, scroll_key: &'static str, empty_key: &'static str) -> El {
    use agency_ops::{FleetAction, can};
    use merchant_ui::Tone;
    let role = s.agency.role_view;
    let manage = can(role, FleetAction::ManageAgency);
    let starting = s.fleet.activating();
    let mut actions = row().center_y().gap(8.0).child(node_status_badge(
        "agency-node-head-badge".into(), &s.fleet, t,
    ));
    if manage {
        actions = actions.child(pill_button(
            "agency-rename-open".into(), "Renombrar", t, false, open_rename,
        ));
    }
    let header = merchant_ui::page_header(
        "agency-head", "", agency_display_name(s), if starting { "" } else { "Solo datos locales" },
        Some(actions), t,
    );
    let mut card = merchant_ui::surface(empty_key, t)
        .padding(22.0)
        .gap(16.0)
        .child(text("Conecta a tu equipo").font(theme::SECTION_TITLE).color(t.text));
    for (n, (glyph, title, detail)) in [
        (&ACTIVITY_ICON, "Activa el servicio", "Mantén esta computadora encendida y conectada a internet."),
        (&crate::icons::MAIL_ICON, "Invita a cada courier", "Comparte un código de un solo uso para que se una desde la app Lumon."),
        (&MAP_PIN_ICON, "Sigue los turnos en el mapa", "Verás la ubicación cuando el courier inicie su turno y comparta su posición."),
    ].into_iter().enumerate() {
        card = card.child(
            row().w_full().center_y().gap(12.0)
                .child(merchant_ui::icon_tile(glyph, 38.0, t))
                .child(col().min_w(0.0).grow(1.0).gap(2.0)
                    .child(text(format!("{}. {title}", n + 1)).font(theme::CARD_TITLE).color(t.text))
                    .child(text(detail).font(theme::TAB_LABEL).color(t.text_secondary).wrap())),
        );
    }
    if let Some(error) = &s.fleet.action_error {
        card = card.child(merchant_ui::modal_error("agency-start-error", error, t));
    }
    let mut footer = row().w_full().center_y().flex_wrap().gap(10.0);
    if starting {
        footer = footer.child(merchant_ui::badge_keyed(
            "agency-service-starting", "Activando el servicio…", Tone::Warning, t,
        ).role("status"));
    } else if manage {
        footer = footer.child(merchant_ui::button(
            "agency-node-enable", "Activar servicio", Some(&ACTIVITY_ICON), true, t,
            fleet_node::activate_local,
        ));
    } else {
        footer = footer.child(text("Solo el propietario puede activar el servicio.")
            .font(theme::TAB_LABEL).color(t.text_secondary).wrap());
    }
    if can(role, FleetAction::RunDiagnostics) {
        footer = footer.child(merchant_ui::button(
            "agency-open-admin", "Abrir Administración", None, false, t, |state| state.go_to(6),
        ));
    }
    panel_shell("panel-left", t).child(
        merchant_ui::page_scroll(scroll_key)
            .child(header)
            .child(card.child(merchant_ui::divider(t)).child(footer)),
    )
}

pub fn couriers_panel(s: &State, t: &Tokens) -> El {
    if s.fleet.configured() {
        return node_couriers_panel(s, t);
    }
    service_unavailable_panel(s, t, "agency-roster-scroll", "agency-roster-empty")
}

// ---------------------------------------------------------------------------
// Fleet Node dashboard / roster (real node data, stale markers, no fake live)
// ---------------------------------------------------------------------------

pub(crate) fn node_status_colors(
    status: &FleetStatus,
    t: &Tokens,
) -> (rune::Color, rune::Color, rune::Color) {
    match status {
        FleetStatus::Disabled => (t.control_strong, t.text, t.text_secondary),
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
    now: i64,
) -> (&'static str, String) {
    if courier.member.status != "active" {
        return (
            "Revocado",
            "El acceso a la agencia fue revocado.".to_string(),
        );
    }
    match fix {
        CourierFix::Live { .. } => {
            let detail = courier
                .latest_location
                .as_ref()
                .map(|location| {
                    format!(
                        "En vivo · {} · ±{:.0} m",
                        fleet_node::relative_age_label(now, location.observed_at),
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
                "Última señal"
            };
            let age = fleet_node::relative_age_label(now, observed_at);
            let shown = fleet_node::courier_last_known(courier, now).is_some();
            let suffix = if shown {
                "se muestra atenuada, no como actual"
            } else {
                "ya no se muestra en el mapa"
            };
            (
                if courier.active_shift.is_none() {
                    "Fuera de turno"
                } else {
                    "Última señal"
                },
                format!("{prefix} · {age} ({suffix})"),
            )
        }
        CourierFix::None => {
            if courier.active_shift.is_some() {
                ("Sin ubicación", "En turno sin posición registrada.".to_string())
            } else {
                ("Fuera de turno", "Sin turno activo.".to_string())
            }
        }
    }
}

fn node_empty_or_loading(
    s: &State,
    t: &Tokens,
    key_override: Option<&'static str>,
) -> El {
    let can_check = agency_ops::can(
        s.agency.role_view,
        agency_ops::FleetAction::RunDiagnostics,
    );
    let (key, glyph, title, body, retry) = match s.fleet.status {
        FleetStatus::Error(_) => (
            "agency-node-error",
            &SHIELD_ICON,
            "No se pudo conectar con el servicio",
            "Revisa tu conexión e inténtalo de nuevo.",
            true,
        ),
        FleetStatus::Reconnecting => (
            "agency-node-loading",
            &LOADER_ICON,
            "Recuperando la conexión",
            "Los datos pueden estar desactualizados.",
            false,
        ),
        _ => (
            "agency-node-loading",
            &LOADER_ICON,
            "Iniciando el servicio",
            "Estamos cargando los datos de tu equipo.",
            false,
        ),
    };
    let action = if retry && can_check && s.fleet.config.is_none() {
        Some(merchant_ui::button(
            "agency-open-admin", "Abrir Administración", None, true, t, |state| state.go_to(6),
        ))
    } else if retry && can_check {
        Some(pill_button(
            "agency-node-retry".to_string(),
            "Reintentar",
            t,
            true,
            |state| {
                let _ = fleet_node::request_refresh(state);
            },
        ))
    } else {
        None
    };
    merchant_ui::empty_state(key_override.unwrap_or(key), glyph, title, body, action, t)
}

/// Human agency name for the node headers: the operator's own name first
/// (renames show immediately), then the name published by the node, and only
/// then the raw agency id.
fn agency_display_name(s: &State) -> String {
    let local = s.agency.name.trim();
    if !local.is_empty() {
        return local.to_string();
    }
    if let Some(name) = s
        .fleet
        .fleet_profile
        .as_ref()
        .and_then(|profile| profile.agency_name.as_deref())
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        return name.to_string();
    }
    s.fleet
        .agency_id
        .clone()
        .unwrap_or_else(|| "Fleet Node".to_string())
}

fn node_dashboard_panel(s: &State, t: &Tokens) -> El {
    let fleet = &s.fleet;
    let online = fleet.online();
    let now = fleet.node_now_ms();
    let mut on_shift = 0usize;
    let mut fresh = 0usize;
    let mut stale = 0usize;
    for courier in fleet.couriers.iter().filter(|c| c.member.status == "active") {
        on_shift += usize::from(courier.active_shift.is_some());
        match fleet_node::courier_fix(courier, now, online) {
            CourierFix::Live { .. } => fresh += 1,
            CourierFix::Stale { .. } if fleet_node::courier_last_known(courier, now).is_some() => stale += 1,
            _ => {}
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
    let can_manage_agency = agency_ops::can(
        s.agency.role_view,
        agency_ops::FleetAction::ManageAgency,
    );
    let title = agency_display_name(s);
    let mut head_actions = row().center_y().gap(8.0).child(node_status_badge(
        "agency-node-head-badge".to_string(),
        fleet,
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
    let mut content = merchant_ui::page_scroll("agency-scroll").gap(16.0).child(
        merchant_ui::page_header(
            "agency-head",
            "",
            title,
            "",
            Some(head_actions),
            t,
        ),
    );

    if let Some(error) = &fleet.action_error {
        content = content.child(
            row()
                .key("agency-node-action-error")
                .w_full()
                .child(merchant_ui::info_note(error.clone(), t)),
        );
    }

    if !fleet.has_data() {
        let state_el = if matches!(fleet.status, FleetStatus::Disabled) {
            let can_admin = agency_ops::can(
                s.agency.role_view,
                agency_ops::FleetAction::RunDiagnostics,
            );
            let action = can_admin.then(|| {
                pill_button(
                    "agency-open-admin".to_string(),
                    "Abrir Administración",
                    t,
                    true,
                    |state| state.selected = 6,
                )
            });
            merchant_ui::empty_state(
                "agency-node-disabled",
                &ACTIVITY_ICON,
                "Servicio desactivado",
                "Actívalo desde Administración para ver couriers y métricas.",
                action,
                t,
            )
        } else {
            node_empty_or_loading(s, t, None)
        };
        return panel_shell("panel-left", t).child(content.child(state_el));
    }

    if fleet.couriers.is_empty() {
        let can_invite = agency_ops::can(
            s.agency.role_view,
            agency_ops::FleetAction::ManageInvites,
        );
        let action = if can_invite && online {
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
        content = content.child(merchant_ui::empty_state(
            "agency-node-empty-couriers",
            &CUSTOMERS_ICON,
            "Aún no hay couriers",
            if !online {
                "Sin conexión. Espera a que se actualice la lista."
            } else if can_invite {
                "Crea un código QR para que se una desde la app Lumon."
            } else {
                "El equipo aparecerá aquí al aceptar una invitación."
            },
            action,
            t,
        ));
        return panel_shell("panel-left", t).child(content);
    }

    let metrics = fleet.metrics.as_ref();
    let (couriers_value, couriers_delta) = metrics
        .map(|m| {
            (
                m.couriers_total.to_string(),
                format!("{} con acceso", m.couriers_active),
            )
        })
        .unwrap_or_else(|| ("—".to_string(), "Sin datos".to_string()));
    let (shifts_value, shifts_delta) = metrics
        .map(|m| (m.active_shifts.to_string(), format!("{} finalizados", m.shifts_ended)))
        .unwrap_or_else(|| ("—".to_string(), "Sin datos".to_string()));
    let (incidents_value, incidents_delta) = metrics
        .map(|m| {
            (
                m.incidents_open.to_string(),
                format!("{} en total", m.incidents_total),
            )
        })
        .unwrap_or_else(|| ("—".to_string(), "Sin datos".to_string()));
    let no_signal = on_shift.saturating_sub(fresh);
    let locations_delta = if !online {
        "Sin conexión".to_string()
    } else {
        format!("{no_signal} sin señal en turno")
    };
    content = content.child(merchant_ui::summary(
        "agency-kpis",
        [
            merchant_ui::Metric {
                key: "agency-kpi-active",
                eyebrow: "Couriers",
                value: couriers_value,
                detail: couriers_delta,
                icon: &CUSTOMERS_ICON,
            },
            merchant_ui::Metric {
                key: "agency-kpi-shifts",
                eyebrow: "Turnos activos",
                value: shifts_value,
                detail: shifts_delta,
                icon: &CLOCK_ICON,
            },
            merchant_ui::Metric {
                key: "agency-kpi-locations",
                eyebrow: "En el mapa",
                value: fresh.to_string(),
                detail: locations_delta,
                icon: &MAP_PIN_ICON,
            },
            merchant_ui::Metric {
                key: "agency-kpi-incidents",
                eyebrow: "Incidentes",
                value: incidents_value,
                detail: incidents_delta,
                icon: &SHIELD_ICON,
            },
        ],
        t,
    ));
    content = content.child(node_priority_panel(s, t, on_shift, no_signal));

    if can_view_roster {
        content = content.child(node_courier_picker(s, t, now, online));
    }

    let mut columns = row().w_full().flex_wrap().gap(16.0);
    if can_view_map {
        columns = columns.child(
            col()
                .key("agency-map-section")
                .grow(1.6)
                .min_w(440.0)
                .gap(10.0)
                .child(merchant_ui::section_bar(
                    "agency-map-header",
                    "Couriers en el mapa",
                    format!("{fresh} en vivo · {stale} anteriores"),
                    None,
                    t,
                ))
                .child(node_fleet_map(s, t))
                .child(node_map_caption(s, t, fresh, stale)),
        );
    } else {
        columns = columns.child(
            col()
                .key("agency-map-denied")
                .grow(1.0)
                .min_w(320.0)
                .child(merchant_ui::info_note(
                    "Tu rol local ve agregados sin ubicación.",
                    t,
                )),
        );
    }
    if can_view_roster {
        if let Some(courier) = fleet.effective_selected_courier() {
            let fix = fleet_node::courier_fix(courier, now, online);
            columns = columns.child(
                col()
                    .grow(1.0)
                    .min_w(320.0)
                    .gap(10.0)
                    .child(merchant_ui::section_bar(
                        "agency-node-detail-header",
                        "Courier seleccionado",
                        String::new(),
                        None,
                        t,
                    ))
                    .child(node_courier_detail(s, courier, fix, online, now, t)),
            );
        }
    }
    content = content.child(columns);

    panel_shell("panel-left", t).child(content)
}

fn node_priority_panel(s: &State, t: &Tokens, on_shift: usize, no_signal: usize) -> El {
    use agency_ops::{FleetAction, can};
    use merchant_ui::{Tone, shortcut};
    let role = s.agency.role_view;
    let online = s.fleet.online();
    let synced = s.fleet.last_sync_ms.map(|ms| fleet_node::relative_age_label(s.fleet.node_now_ms(), ms));
    let mut actions = row().key("agency-priority").w_full().flex_wrap().gap(10.0);
    let can_roster = can(role, FleetAction::ViewRoster);
    actions = actions.child(if !online {
        shortcut(
            "agency-priority-connection", &ACTIVITY_ICON, "Sin conexión",
            synced.map_or_else(|| "Datos sin actualizar".to_string(), |age| format!("Últimos datos {age}")),
            Tone::Warning, if can(role, FleetAction::RunDiagnostics) {
                Some(|state| state.go_to(6))
            } else { None }, t,
        )
    } else if no_signal > 0 {
        shortcut(
            "agency-priority-connection", &MAP_PIN_ICON, format!("{no_signal} sin señal"),
            "En turno sin ubicación", Tone::Warning,
            if can_roster { Some(|state| open_roster(state, RosterFilter::WithoutSignal)) } else { None }, t,
        )
    } else {
        shortcut(
            "agency-priority-connection", &ACTIVITY_ICON, "En línea",
            synced.map_or_else(|| "Servicio conectado".to_string(), |age| format!("Actualizado {age}")),
            Tone::Success, None, t,
        )
    });
    if can_roster {
        actions = actions.child(shortcut(
            "agency-priority-availability", &CUSTOMERS_ICON, "Ver equipo",
            if online { format!("{on_shift} en turno") } else { "Última lista disponible".into() },
            Tone::Neutral, Some(|state| open_roster(state, RosterFilter::All)), t,
        ));
    }
    if can(role, FleetAction::ViewIncidents) {
        let mut active = 0;
        let mut urgent = 0;
        for incident in &s.fleet.incidents {
            if matches!(incident.status.as_str(), "open" | "acknowledged" | "in_progress") {
                active += 1;
                urgent += usize::from(matches!(incident.severity.as_str(), "critical" | "high"));
            }
        }
        actions = actions.child(shortcut(
            "agency-priority-incidents", &SHIELD_ICON, "Ver incidentes",
            if urgent > 0 { format!("{urgent} de alta prioridad") }
            else if active > 0 { format!("{active} por resolver") }
            else { "Sin pendientes".to_string() },
            if urgent > 0 { Tone::Danger } else { Tone::Neutral },
            Some(|state| {
                if can(state.agency.role_view, FleetAction::ViewIncidents) {
                    agency_ops::set_incident_filter(state, agency_ops::IncidentFilter::All);
                    state.go_to(4);
                }
            }), t,
        ));
    }
    actions
}

fn select_courier(state: &mut State, member_id: &str) {
    use agency_ops::{FleetAction, can};
    if !can(state.agency.role_view, FleetAction::ViewRoster) {
        return;
    }
    state.fleet.selected_member = Some(member_id.to_owned());
    if can(state.agency.role_view, FleetAction::ViewFleetMap) {
        let now = state.fleet.node_now_ms();
        if let Some(courier) = state.fleet.selected_courier()
            && courier.member.status == "active"
            && let Some(point) = fleet_node::courier_last_known(courier, now)
            && location::valid_coords(point.lat as f32, point.lng as f32)
        {
            state.agency.map_center = Some((point.lat as f32, point.lng as f32));
            state.agency.map_drag_start = None;
        }
    }
    state.go_to(0);
}

fn node_courier_picker(s: &State, t: &Tokens, now: i64, online: bool) -> El {
    let fleet = &s.fleet;
    let selected = fleet.effective_selected_courier().map(|c| c.member.id.as_str());
    let mut options: Vec<El> = Vec::new();
    // Keep the selected courier reachable even when it is far down a large roster.
    let selected_idx = fleet.effective_selected_index().unwrap_or(0);
    let limit = 2;
    for idx in (0..fleet.couriers.len().min(limit))
        .map(|idx| if idx == limit - 1 && selected_idx >= limit { selected_idx } else { idx })
    {
        let courier = &fleet.couriers[idx];
        let fix = fleet_node::courier_fix(courier, now, online);
        let (short, _) = node_fix_copy(courier, fix, now);
        let label = fleet_node::courier_label(courier);
        let id = courier.member.id.clone();
        let is_selected = selected == Some(courier.member.id.as_str());
        options.push(
            interactive(
                row()
                    .key(format!("agency-node-picker-{idx}"))
                    .role("radio")
                    .label(format!("{label}, {short}"))
                    .checked(is_selected)
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(2.0, 2.0, t.focus)
                    .h(32.0).max_w(250.0)
                    .px(11.0)
                    .gap(6.0)
                    .radius(17.0)
                    .center_y()
                    .fill(if is_selected { t.accent_soft } else { t.control })
                    .border(1.0, if is_selected { t.accent_border } else { t.control_border })
                    .border_layout()
                    .hover(t.hover)
                    .press(t.press)
                    .hover_fill(if is_selected { t.accent_wash } else { t.control_strong })
                    .on_press(move |state: &mut State| {
                        select_courier(state, &id);
                    })
                    .child(el().size(7.0, 7.0).radius(3.5).fill(if is_selected {
                        t.accent
                    } else {
                        t.text_secondary
                    }))
                    .child(text(label.clone()).font(theme::TAB_LABEL).color(t.text).min_w(0.0).truncate().help_when_truncated(label))
                    .child(
                        text(short)
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary),
                    ),
            ),
        );
    }
    let picker = crate::ui::choice_group("agency-node-picker", "Elegir courier", true, options)
        .flex_wrap().min_w(0.0);
    let mut strip = row().w_full().center_y().gap(8.0).flex_wrap().child(picker);
    if fleet.couriers.len() > limit {
        strip = strip.child(pill_button(
            "agency-picker-all".into(), "Ver todos", t, false,
            |state| open_roster(state, RosterFilter::All),
        ));
    }
    strip
}

const AGENCY_MAP_MIN_ZOOM: u8 = 9;
/// Manual zoom can still go closer than the auto-fit detail setting.
const AGENCY_MAP_MAX_MANUAL_ZOOM: u8 = 17;

/// Center and logical zoom for the agency live map (manual view when the admin
/// has panned/zoomed, otherwise auto-fit). Only fresh courier fixes and the
/// selected trail influence auto-fit; stale positions never pull the map as
/// if current.
pub(crate) fn map_view(s: &State) -> (f32, f32, u8) {
    if let Some(center) = s.agency.map_center {
        let max_manual = s
            .map_layer
            .max_display_zoom()
            .min(AGENCY_MAP_MAX_MANUAL_ZOOM);
        let zoom = s
            .agency
            .map_zoom
            .unwrap_or(s.map_detail.max_zoom())
            .clamp(AGENCY_MAP_MIN_ZOOM, max_manual);
        return (center.0, center.1, zoom);
    }
    if !s.map_auto_fit {
        if let Some(location) = &s.user_location {
            return (
                location.lat,
                location.lng,
                s.map_detail
                    .fallback_zoom()
                    .min(s.map_layer.max_display_zoom()),
            );
        }
        let (lat, lng) = location::map_bounds_center();
        return (
            lat,
            lng,
            s.map_detail
                .fallback_zoom()
                .min(s.map_layer.max_display_zoom()),
        );
    }
    let max_zoom = s
        .map_detail
        .max_zoom()
        .min(s.map_layer.max_display_zoom());
    let online = s.fleet.online();
    let now = s.fleet.node_now_ms();
    let mut points: Vec<(f32, f32)> = Vec::new();
    for courier in &s.fleet.couriers {
        if let CourierFix::Live { lat, lng } = fleet_node::courier_fix(courier, now, online)
            && location::valid_coords(lat as f32, lng as f32)
        {
            points.push((lat as f32, lng as f32));
        }
    }
    // Without a live fix, frame the last known position instead of falling
    // back to the generic map center: the selected courier first, otherwise
    // every active courier with a recent last signal.
    if points.is_empty() {
        let mut framed_selected = false;
        if let Some(selected) = s.fleet.selected_member.as_deref()
            && let Some(courier) = s.fleet.couriers.iter().find(|c| c.member.id == selected)
            && let Some(known) = fleet_node::courier_last_known(courier, now)
            && location::valid_coords(known.lat as f32, known.lng as f32)
        {
            points.push((known.lat as f32, known.lng as f32));
            framed_selected = true;
        }
        if !framed_selected {
            for courier in &s.fleet.couriers {
                if courier.member.status != "active" {
                    continue;
                }
                if let Some(known) = fleet_node::courier_last_known(courier, now)
                    && location::valid_coords(known.lat as f32, known.lng as f32)
                {
                    points.push((known.lat as f32, known.lng as f32));
                }
            }
        }
    }
    if let Some(selected) = s.fleet.selected_member.as_deref()
        && let Some(samples) = s.fleet.trails.get(selected)
    {
        let cutoff = now.saturating_sub(10 * 60 * 1000);
        for sample in samples {
            let lat = sample.lat as f32;
            let lng = sample.lng as f32;
            if sample.observed_at >= cutoff && location::valid_coords(lat, lng) {
                points.push((lat, lng));
            }
        }
    }
    if points.is_empty() {
        if let Some(location) = &s.user_location {
            return (location.lat, location.lng, s.map_detail.fallback_zoom());
        }
        let (lat, lng) = location::map_bounds_center();
        return (lat, lng, s.map_detail.fallback_zoom());
    }
    let mut min_lat = f32::INFINITY;
    let mut max_lat = f32::NEG_INFINITY;
    let mut min_lng = f32::INFINITY;
    let mut max_lng = f32::NEG_INFINITY;
    for &(lat, lng) in &points {
        min_lat = min_lat.min(lat);
        max_lat = max_lat.max(lat);
        min_lng = min_lng.min(lng);
        max_lng = max_lng.max(lng);
    }
    let center_lat = (min_lat + max_lat) / 2.0;
    let center_lng = (min_lng + max_lng) / 2.0;
    let (x0, y0) = location::focus_px(min_lat, min_lng, 0);
    let (x1, y1) = location::focus_px(max_lat, max_lng, 0);
    let span_x = (x1 - x0).abs();
    let span_y = (y0 - y1).abs();
    let fit_w = crate::map_tiles::MAP_W as f64 * 0.72;
    let fit_h = crate::map_tiles::MAP_H as f64 * 0.72;
    let zoom = if span_x < 0.01 && span_y < 0.01 {
        max_zoom
    } else {
        let zx = if span_x > 1e-6 {
            (fit_w / span_x).log2()
        } else {
            20.0
        };
        let zy = if span_y > 1e-6 {
            (fit_h / span_y).log2()
        } else {
            20.0
        };
        zx.min(zy).floor().clamp(9.0, max_zoom as f64) as u8
    };
    (center_lat, center_lng, zoom)
}

fn zoom_agency_map(state: &mut State, delta: i8) {
    let (lat, lng, zoom) = map_view(state);
    let max_manual = state
        .map_layer
        .max_display_zoom()
        .min(AGENCY_MAP_MAX_MANUAL_ZOOM);
    let next = if delta > 0 {
        (zoom + 1).min(max_manual)
    } else {
        zoom.saturating_sub(1).max(AGENCY_MAP_MIN_ZOOM)
    };
    if next == zoom {
        return;
    }
    state.agency.map_center = Some((lat, lng));
    state.agency.map_zoom = Some(next);
    crate::cloud::ensure_map(state);
}

fn reset_agency_map(state: &mut State) {
    state.agency.map_center = None;
    state.agency.map_zoom = None;
    state.agency.map_drag_start = None;
    crate::cloud::ensure_map(state);
}

fn map_courier_label(courier: &fleet_protocol::types::CourierSummary) -> String {
    let raw = fleet_node::courier_label(courier);
    let mut chars = raw.chars();
    let short: String = chars.by_ref().take(16).collect();
    if chars.next().is_some() {
        format!("{short}…")
    } else {
        raw
    }
}

#[derive(Clone, Copy)]
enum NodeMarkerKind {
    Live,
    Selected,
    Ghost,
    Trail,
    TrailHead,
}

#[derive(Clone, Copy)]
struct NodeMarkerStyle {
    fill: rune::Color,
    border: rune::Color,
    foreground: rune::Color,
    focus: rune::Color,
    size: f32,
    trail_alpha: f32,
}

fn node_marker(kind: NodeMarkerKind, t: &Tokens) -> NodeMarkerStyle {
    match kind {
        NodeMarkerKind::Live => NodeMarkerStyle {
            fill: t.text,
            border: t.panel,
            foreground: t.panel,
            focus: t.focus,
            size: 24.0,
            trail_alpha: 0.55,
        },
        NodeMarkerKind::Selected => NodeMarkerStyle {
            fill: t.accent,
            border: t.panel,
            foreground: t.on_accent,
            focus: t.focus,
            size: 28.0,
            trail_alpha: 0.55,
        },
        NodeMarkerKind::Ghost => NodeMarkerStyle {
            fill: t.panel_alt,
            border: t.text_secondary,
            foreground: t.text_secondary,
            focus: t.focus,
            size: 22.0,
            trail_alpha: 0.55,
        },
        NodeMarkerKind::Trail => NodeMarkerStyle {
            fill: t.accent,
            border: t.panel,
            foreground: t.on_accent,
            focus: t.focus,
            size: 6.0,
            trail_alpha: 0.55,
        },
        NodeMarkerKind::TrailHead => NodeMarkerStyle {
            fill: t.accent,
            border: t.panel,
            foreground: t.on_accent,
            focus: t.focus,
            size: 9.0,
            trail_alpha: 0.95,
        },
    }
}

fn node_label_offsets(x: f32, y: f32, selected: bool) -> (f32, f32) {
    let (ox, oy) = if x > 0.70 { (-92.0, -12.0) } else if selected { (20.0, -12.0) } else { (16.0, -12.0) };
    let clamp_y = y.clamp(0.10, 0.86);
    (ox, oy + (clamp_y - y) * 310.0)
}

fn node_fleet_map(s: &State, t: &Tokens) -> El {
    let (view_lat, view_lng, display_zoom) = map_view(s);
    let view = crate::map_tiles::TileView::centered(view_lat, view_lng, display_zoom);
    let tile_mode = view.has_tiles(s);
    let project = |lat: f32, lng: f32| -> (f32, f32) {
        if tile_mode {
            view.project(lat, lng)
        } else {
            location::map_frac(lat, lng)
        }
    };
    let map = el()
        .key("agency-map")
        .role("group")
        .label("Mapa de couriers en vivo")
        .w_full()
        .aspect_ratio(768.0 / 310.0)
        .radius(16.0)
        .clip_rounded(16.0)
        .fill(t.control_strong);
    let mut map = view.layer(map, s, "agency", "agency-map-img");
    let online = s.fleet.online();
    let now = s.fleet.node_now_ms();
    let selected_idx = s.fleet.effective_selected_index();

    // Rolling ten-minute trace for the selected courier; decimated so a long
    // trail never costs hundreds of nodes during a drag.
    if let Some(selected) = s.fleet.effective_selected_courier()
        && let Some(samples) = s.fleet.trails.get(&selected.member.id)
    {
        let cutoff = now.saturating_sub(10 * 60 * 1000);
        let recent: Vec<_> = samples
            .iter()
            .filter(|sample| sample.observed_at >= cutoff)
            .collect();
        let skip = recent.len().saturating_sub(120);
        let trail = node_marker(NodeMarkerKind::Trail, t);
        let head = node_marker(NodeMarkerKind::TrailHead, t);
        for (idx, sample) in recent.iter().enumerate().skip(skip) {
            let (x, y) = project(sample.lat as f32, sample.lng as f32);
            let is_last = idx + 1 == recent.len();
            let style = if is_last { head } else { trail };
            map = map.child(
                el().key(format!("agency-trail-dot-{idx}"))
                    .inert()
                    .absolute_frac(x, y)
                    .offset(-style.size / 2.0, -style.size / 2.0)
                    .size(style.size, style.size)
                    .radius(style.size / 2.0)
                    .fill(style.fill.alpha(style.trail_alpha))
                    .border(1.0, style.border),
            );
        }
    }

    struct MarkerEntry<'a> {
        idx: usize,
        selected: bool,
        live: bool,
        lat: f64,
        lng: f64,
        courier: &'a fleet_protocol::types::CourierSummary,
    }
    let mut entries: Vec<MarkerEntry> = Vec::with_capacity(s.fleet.couriers.len());
    for (idx, courier) in s.fleet.couriers.iter().enumerate() {
        let selected = selected_idx == Some(idx);
        let fix = fleet_node::courier_fix(courier, now, online);
        if let CourierFix::Live { lat, lng } = fix {
            entries.push(MarkerEntry {
                idx,
                selected,
                live: true,
                lat,
                lng,
                courier,
            });
        } else if courier.member.status == "active"
            && let Some(known) = fleet_node::courier_last_known(courier, now)
        {
            entries.push(MarkerEntry {
                idx,
                selected,
                live: false,
                lat: known.lat,
                lng: known.lng,
                courier,
            });
        }
    }
    // Non-selected first; the selected courier paints last so nothing covers it.
    let label_limit = 6usize;
    let show_all_labels = entries.len() <= label_limit;

    for entry in entries.iter().filter(|entry| !entry.selected) {
        let (x, y) = project(entry.lat as f32, entry.lng as f32);
        // The map clips to its rounded frame; skip markers that project outside
        // the visible map area instead of building off-screen elements.
        if !(-0.1..=1.1).contains(&x) || !(-0.1..=1.1).contains(&y) {
            continue;
        }
        let style = node_marker(
            if entry.live {
                NodeMarkerKind::Live
            } else {
                NodeMarkerKind::Ghost
            },
            t,
        );
        let label = fleet_node::courier_label(entry.courier);
        let member_id = entry.courier.member.id.clone();
        let pin_key = if entry.live {
            format!("agency-node-pin-{}", entry.idx)
        } else {
            format!("agency-node-ghost-pin-{}", entry.idx)
        };
        let full = if entry.live {
            format!("{} · En vivo", label)
        } else {
            format!("{} · Última señal", label)
        };
        map = map.child(
            interactive(
                row()
                    .key(pin_key)
                    .role("button")
                    .label(full.clone())
                    .checked(false)
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(2.0, 2.0, style.focus)
                    .absolute_frac(x, y)
                    .offset(-17.0, -17.0)
                    .size(34.0, 34.0)
                    .center()
                    .on_press(move |state: &mut State| {
                        select_courier(state, &member_id);
                    })
                    .help(full)
                    .child(
                        el().size(style.size, style.size)
                            .radius(style.size / 2.0)
                            .center()
                            .fill(style.fill)
                            .border(2.0, style.border)
                            .border_layout()
                            .child(icon(&TRUCK_ICON, style.size * 0.5).color(style.foreground)),
                    ),
            ),
        );
        if show_all_labels && entry.live {
            let (ox, oy) = node_label_offsets(x, y, entry.selected);
            let member_id = entry.courier.member.id.clone();
            let short = map_courier_label(entry.courier);
            let label_key = if entry.live {
                format!("agency-node-label-{}", entry.idx)
            } else {
                format!("agency-node-ghost-label-{}", entry.idx)
            };
            map = map.child(
                interactive(
                    row()
                        .key(label_key)
                        .role("button")
                        .label(format!("Seleccionar {label}"))
                        .checked(false)
                        .focusable(true)
                        .press_on_return()
                        .focus_ring(2.0, 2.0, style.focus)
                        .absolute_frac(x, y)
                        .offset(ox, oy)
                        .h(24.0)
                        .px(8.0)
                        .gap(5.0)
                        .radius(12.0)
                        .center_y()
                        .fill(t.panel)
                        .border(1.0, if entry.live { style.border } else { style.border })
                        .border_layout()
                        .hover(t.hover)
                        .press(t.press)
                        .on_press(move |state: &mut State| {
                            select_courier(state, &member_id);
                        })
                        .child(el().size(6.0, 6.0).radius(3.0).fill(style.fill))
                        .child(
                            text(short)
                                .font(theme::SMALL_BOLD)
                                .color(if entry.live { t.text } else { t.text_secondary }),
                        ),
                ),
            );
        }
    }

    // Selected halo + selected pin/label last.
    if let Some(entry) = entries.iter().find(|entry| entry.selected) {
        let (x, y) = project(entry.lat as f32, entry.lng as f32);
        let label = fleet_node::courier_label(entry.courier);
        let short = map_courier_label(entry.courier);
        let selected_style = node_marker(
            if entry.live {
                NodeMarkerKind::Selected
            } else {
                NodeMarkerKind::Ghost
            },
            t,
        );
        if entry.live {
            map = map.child(
                el().key("agency-node-pin-halo")
                    .inert()
                    .absolute_frac(x, y)
                    .offset(-22.0, -22.0)
                    .size(44.0, 44.0)
                    .radius(22.0)
                    .border(2.0, selected_style.fill.alpha(0.8))
                    .fill(selected_style.fill.alpha(0.12))
                    .looping(LoopSpec::opacity(2.6, 0.0, 0.35, 0.9)),
            );
        }
        let member_id = entry.courier.member.id.clone();
        let pin_key = if entry.live {
            format!("agency-node-pin-{}", entry.idx)
        } else {
            format!("agency-node-ghost-pin-{}", entry.idx)
        };
        let full = if entry.live {
            format!("{} · En vivo", label)
        } else {
            format!("{} · Última señal", label)
        };
        map = map.child(
            interactive(
                row()
                    .key(pin_key)
                    .role("button")
                    .label(full.clone())
                    .checked(true)
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(2.0, 2.0, t.focus)
                    .absolute_frac(x, y)
                    .offset(-17.0, -17.0)
                    .size(34.0, 34.0)
                    .center()
                    .on_press(move |state: &mut State| {
                        select_courier(state, &member_id);
                    })
                    .help(full)
                    .child(
                        el().size(selected_style.size, selected_style.size)
                            .radius(selected_style.size / 2.0)
                            .center()
                            .fill(selected_style.fill)
                            .border(2.5, selected_style.border)
                            .border_layout()
                            .child(
                                icon(&TRUCK_ICON, selected_style.size * 0.5)
                                    .color(selected_style.foreground),
                            ),
                    ),
            ),
        );
        let (ox, oy) = node_label_offsets(x, y, true);
        let member_id = entry.courier.member.id.clone();
        let label_key = if entry.live {
            format!("agency-node-label-{}", entry.idx)
        } else {
            format!("agency-node-ghost-label-{}", entry.idx)
        };
        map = map.child(
            interactive(
                row()
                    .key(label_key)
                    .role("button")
                    .label(format!("Seleccionar {label}"))
                    .checked(true)
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(2.0, 2.0, t.focus)
                    .absolute_frac(x, y)
                    .offset(ox, oy)
                    .h(24.0)
                    .px(8.0)
                    .gap(5.0)
                    .radius(12.0)
                    .center_y()
                    .fill(t.panel)
                    .border(1.5, selected_style.fill)
                    .border_layout()
                    .hover(t.hover)
                    .press(t.press)
                    .on_press(move |state: &mut State| {
                        select_courier(state, &member_id);
                    })
                    .child(el().size(6.0, 6.0).radius(3.0).fill(selected_style.fill))
                    .child(
                        text(short)
                            .font(theme::SMALL_BOLD)
                            .color(t.text),
                    ),
            ),
        );
    }

    let (_, _, zoom) = map_view(s);
    let max_manual = s
        .map_layer
        .max_display_zoom()
        .min(AGENCY_MAP_MAX_MANUAL_ZOOM);
    let zoom_in_disabled = zoom >= max_manual;
    let zoom_out_disabled = zoom <= AGENCY_MAP_MIN_ZOOM;
    let center_disabled = s.agency.map_center.is_none();
    let controls = col()
        .key("agency-map-controls")
        .pin(None, Some(12.0), Some(12.0), None)
        .gap(6.0)
        .child(merchant_ui::icon_button_state(
            "agency-map-zoom-in",
            "Acercar mapa",
            &PLUS_ICON,
            zoom_in_disabled,
            zoom_in_disabled.then_some("Zoom máximo de esta capa."),
            t,
            |state| zoom_agency_map(state, 1),
        ))
        .child(merchant_ui::icon_button_state(
            "agency-map-zoom-out",
            "Alejar mapa",
            &MINUS_ICON,
            zoom_out_disabled,
            zoom_out_disabled.then_some("Zoom mínimo del mapa."),
            t,
            |state| zoom_agency_map(state, -1),
        ))
        .child(merchant_ui::icon_button_state(
            "agency-map-center",
            "Centrar mapa en los couriers",
            &LOCATE_ICON,
            center_disabled,
            center_disabled.then_some("La vista ya sigue a los couriers."),
            t,
            |state| reset_agency_map(state),
        ));

    let mut overlay = controls;
    if !online {
        overlay = overlay.child(
            row()
                .key("agency-map-offline")
                .pin(Some(12.0), None, Some(12.0), None)
                .h(28.0)
                .px(10.0)
                .radius(14.0)
                .center_y()
                .fill(t.panel)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(el().size(6.0, 6.0).radius(3.0).fill(t.warning))
                .child(
                    text("Sin conexión")
                        .font(theme::CHIP_SUB)
                        .color(t.text),
                ),
        );
    }

    let frame = el()
        .key("agency-map-border")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(16.0)
        .border(1.0, t.panel_border)
        .inert();
    map.child(overlay)
        .child(frame)
        .touch_drags_at_once()
        .on_wheel(|state: &mut State, e: rune::WheelEvent, _tx: &mut rune::Tx| -> bool {
            if e.dy == 0.0 {
                return false;
            }
            zoom_agency_map(state, if e.dy < 0.0 { 1 } else { -1 });
            true
        })
        .on_drag(|state: &mut State, d: &mut rune::Drag, _tx: &mut rune::Tx| {
            let (lat, lng, z) = map_view(state);
            match d.phase {
                rune::Phase::Down => {
                    let (cx, cy) = location::focus_px(lat, lng, z);
                    state.agency.map_center = Some((lat, lng));
                    state.agency.map_zoom = Some(z);
                    state.agency.map_drag_start = Some((cx, cy));
                }
                rune::Phase::Move => {
                    if d.w > 0.0
                        && d.h > 0.0
                        && let Some((start_cx, start_cy)) = state.agency.map_drag_start
                    {
                        let dx = (d.dx / d.w) as f64 * crate::map_tiles::MAP_W as f64;
                        let dy = (d.dy / d.h) as f64 * crate::map_tiles::MAP_H as f64;
                        let (next_lat, next_lng) =
                            location::lat_lng_from_px(start_cx - dx, start_cy - dy, z);
                        state.agency.map_center = Some((next_lat, next_lng));
                        state.agency.map_zoom = Some(z);
                        crate::cloud::ensure_map(state);
                    }
                }
                rune::Phase::Up => {
                    if d.cancelled()
                        && let Some((start_cx, start_cy)) = state.agency.map_drag_start
                    {
                        let (next_lat, next_lng) =
                            location::lat_lng_from_px(start_cx, start_cy, z);
                        state.agency.map_center = Some((next_lat, next_lng));
                    }
                    state.agency.map_drag_start = None;
                    crate::cloud::ensure_map(state);
                }
            }
        })
}

fn node_map_caption(s: &State, t: &Tokens, fresh: usize, _stale: usize) -> El {
    let fleet = &s.fleet;
    let now = fleet.node_now_ms();
    let last = fleet
        .last_sync_ms
        .map(|ms| fleet_node::relative_age_label(now, ms))
        .unwrap_or_else(|| "sin sincronizar".to_string());
    let status_copy = if fleet.online() {
        format!("En vivo · actualizado {last}")
    } else {
        format!("Sin conexión · actualizado {last}")
    };
    let ghost_count = fleet
        .couriers
        .iter()
        .filter(|courier| courier.member.status == "active")
        .filter(|courier| {
            !matches!(
                fleet_node::courier_fix(courier, now, fleet.online()),
                CourierFix::Live { .. }
            ) && fleet_node::courier_last_known(courier, now).is_some()
        })
        .count();
    let live = node_marker(NodeMarkerKind::Live, t);
    let ghost = node_marker(NodeMarkerKind::Ghost, t);
    let trail = node_marker(NodeMarkerKind::Trail, t);
    let mut legend = row()
        .key("agency-node-legend")
        .flex_wrap()
        .center_y()
        .gap(12.0)
        .child(
            row()
                .center_y()
                .gap(5.0)
                .child(el().size(9.0, 9.0).radius(4.5).fill(live.fill))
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
                .child(el().size(9.0, 9.0).radius(4.5).fill(ghost.fill).border(1.0, ghost.border))
                .child(
                    text(format!("{ghost_count} última señal"))
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary),
                ),
        );
    let has_trail = fleet
        .effective_selected_courier()
        .and_then(|courier| fleet.trails.get(&courier.member.id))
        .is_some_and(|samples| {
            samples
                .iter()
                .any(|sample| sample.observed_at >= now.saturating_sub(10 * 60 * 1000))
        });
    if has_trail {
        legend = legend.child(
            row()
                .center_y()
                .gap(5.0)
                .child(el().size(7.0, 7.0).radius(3.5).fill(trail.fill.alpha(0.7)))
                .child(
                    text("Ruta 10 min")
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary),
                ),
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
                    text(s.map_layer.attribution())
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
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
                        .child(merchant_ui::icon_button_state(
                            "agency-refresh",
                            "Actualizar datos del Fleet Node",
                            &REPEAT_ICON,
                            s.fleet.rest_busy,
                            s.fleet.rest_busy.then_some("Actualizando datos…"),
                            t,
                            |state| {
                                let _ = fleet_node::request_refresh(state);
                                state.fleet.trail_last_ms = Some(0);
                            },
                        )),
                ),
        )
        .child(legend)
}

fn compact_shift(started_at_ms: i64, now_ms: i64) -> String {
    let mins = now_ms.saturating_sub(started_at_ms).max(0) / 60_000;
    match mins {
        0..=0 => "Hace menos de 1 min".to_string(),
        1..=59 => format!("Hace {mins} min"),
        m if m < 60 * 24 => {
            let h = m / 60;
            let rem = m % 60;
            if rem == 0 {
                format!("Hace {h} h")
            } else {
                format!("Hace {h} h {rem} min")
            }
        }
        m => format!("Hace {} d", m / (60 * 24)),
    }
}

fn node_courier_detail(
    s: &State,
    courier: &fleet_protocol::types::CourierSummary,
    fix: CourierFix,
    _online: bool,
    now: i64,
    t: &Tokens,
) -> El {
    let (fix_short, fix_detail) = node_fix_copy(courier, fix, now);
    let label = fleet_node::courier_label(courier);
    let shared_lines = fleet_node::courier_shared_contact_lines(courier);
    let courier_id = format!("ID: {}", courier.member.id);
    let status = if courier.member.status == "active" {
        "Miembro activo"
    } else {
        "Acceso revocado"
    };
    let (shift_value, shift_help) = match &courier.active_shift {
        Some(shift) => (
            compact_shift(shift.started_at, now),
            format!(
                "En turno desde {}",
                fleet_node::format_node_timestamp(shift.started_at)
            ),
        ),
        None => ("Sin turno".to_string(), "Sin turno activo".to_string()),
    };
    let mut stat_row = row().w_full().flex_wrap().gap(8.0);
    for (label, value, help, key) in [
        ("Estado", status.to_string(), status.to_string(), "member"),
        ("Ubicación", fix_short.to_string(), fix_detail.clone(), "fix"),
        ("Dispositivos", courier.devices.len().to_string(), String::new(), "devices"),
        (
            "Sesiones activas",
            courier.active_session_count.max(0).to_string(),
            String::new(),
            "sessions",
        ),
        ("Turno", shift_value, shift_help, "shift"),
    ] {
        let mut stat = col()
            .key(format!("agency-node-stat-{key}"))
            .min_w(118.0)
            .grow(1.0)
            .gap(1.0)
            .child(
                text(label)
                    .font(theme::CAPTION)
                    .color(t.text_secondary)
                    .truncate(),
            )
            .child(
                text(value)
                    .font(theme::CARD_TITLE)
                    .color(t.text)
                    .truncate(),
            );
        if !help.is_empty() {
            stat = stat.help(help);
        }
        stat_row = stat_row.child(stat);
    }
    let mut detail = merchant_ui::surface("agency-node-detail", t)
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
                            text(courier_id)
                                .font(theme::CAPTION)
                                .color(t.text_secondary)
                                .wrap(),
                        ),
                ),
        )
        .child(stat_row)
        .child(
            text(fix_detail)
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .wrap(),
        );
    if !shared_lines.is_empty() {
        detail = detail
            .child(merchant_ui::divider(t))
            .child(
                text("Datos compartidos")
                    .font(theme::CAPTION)
                    .color(t.text_secondary),
            );
        for line in &shared_lines {
            detail = detail.child(
                text(line.clone())
                    .font(theme::CAPTION)
                    .color(t.text_secondary)
                    .wrap(),
            );
        }
    }
    if let Some(metrics) = fleet_node::courier_metrics_summary(courier) {
        let metrics = metrics.trim_start_matches('★').trim().to_string();
        detail = detail.child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(icon(&STAR_ICON, 13.0).color(t.text_secondary))
                .child(
                    text(metrics)
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .wrap()
                        .grow(1.0)
                        .min_w(0.0),
                ),
        );
    }
    if courier.member.status != "active"
        && agency_ops::can(s.agency.role_view, agency_ops::FleetAction::ManageCouriers)
    {
        let member_id = courier.member.id.clone();
        detail = detail.child(
            row().w_full().justify_end().child(crate::ui::button(
                "agency-node-detail-delete",
                "Eliminar del Fleet Node",
                Some(&TRASH_ICON),
                crate::ui::ButtonTone::Danger,
                crate::ui::ButtonSize::Compact,
                None,
                t,
                move |state: &mut State| {
                    agency_ops::open_confirm_delete_node_courier(state, &member_id);
                },
            )),
        );
    }
    col()
        .key("agency-node-detail-section")
        .w_full()
        .gap(8.0)
        .child(detail)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RosterFilter {
    #[default]
    All,
    OnShift,
    WithoutSignal,
    OffShift,
}

fn open_roster(s: &mut State, filter: RosterFilter) {
    if !agency_ops::can(s.agency.role_view, agency_ops::FleetAction::ViewRoster) {
        return;
    }
    s.roster_query = TextEdit::default();
    s.disclosure.roster_filter = filter;
    s.go_to(1);
}

fn matches_courier(courier: &fleet_protocol::types::CourierSummary, query: &str, label: &str) -> bool {
    query.is_empty()
        || crate::index::fold(label).contains(query)
        || crate::index::fold(&courier.member.id).contains(query)
        || courier.member.profile.as_ref().is_some_and(|profile| {
            [profile.vehicle_plate.as_deref(), profile.service_area.as_deref()]
                .into_iter().flatten().any(|field| crate::index::fold(field).contains(query))
        })
}

fn roster_filters(s: &State, t: &Tokens) -> El {
    use RosterFilter::*;
    let choices = [
        ("all", "Todos", All),
        ("shift", "En turno", OnShift),
        ("signal", "Sin señal en turno", WithoutSignal),
        ("off", "Fuera de turno", OffShift),
    ];
    let items = choices.into_iter().map(|(key, label, filter)| {
        crate::ui::choice_pill(
            format!("agency-roster-filter-{key}"), label, label, s.disclosure.roster_filter == filter,
            t, move |state| state.disclosure.roster_filter = filter,
        )
    }).collect();
    crate::ui::choice_group("agency-roster-filters", "Filtrar couriers", true, items)
        .w_full().flex_wrap()
}

const ROSTER_ROW_STRIDE: f32 = 156.0;
const ROSTER_CARD_H: f32 = ROSTER_ROW_STRIDE - 10.0;

/// Active couriers matching the session search, ordered with on-shift and
/// live-GPS couriers first so the virtual roster and map stay in sync.
fn node_roster_active_ids(state: &State) -> Vec<String> {
    let query = crate::index::fold(state.roster_query.text.trim());
    let online = state.fleet.online();
    let now = state.fleet.node_now_ms();
    struct Entry<'a> {
        courier: &'a fleet_protocol::types::CourierSummary,
        label: String,
        live: bool,
    }
    let mut couriers: Vec<Entry<'_>> = state
        .fleet
        .couriers
        .iter()
        .filter(|courier| courier.member.status == "active")
        .filter_map(|courier| {
            let label = fleet_node::courier_label(courier);
            if !matches_courier(courier, &query, &label) {
                return None;
            }
            let live = matches!(
                fleet_node::courier_fix(courier, now, online),
                CourierFix::Live { .. }
            );
            let shift = courier.active_shift.is_some();
            let matches_filter = match state.disclosure.roster_filter {
                RosterFilter::All => true,
                RosterFilter::OnShift => shift,
                RosterFilter::WithoutSignal => shift && !live,
                RosterFilter::OffShift => !shift,
            };
            if !matches_filter {
                return None;
            }
            Some(Entry {
                courier,
                label,
                live,
            })
        })
        .collect();
    couriers.sort_by(|a, b| {
        b.courier
            .active_shift
            .is_some()
            .cmp(&a.courier.active_shift.is_some())
            .then_with(|| b.live.cmp(&a.live))
            .then_with(|| a.label.cmp(&b.label))
            .then_with(|| a.courier.member.id.cmp(&b.courier.member.id))
    });
    couriers
        .into_iter()
        .map(|entry| entry.courier.member.id.clone())
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn node_active_courier_card(
    state: &State,
    courier: &fleet_protocol::types::CourierSummary,
    idx: usize,
    now: i64,
    online: bool,
    can_manage: bool,
    t: &Tokens,
) -> El {
    let fix = fleet_node::courier_fix(courier, now, online);
    let (fix_short, fix_detail) = node_fix_copy(courier, fix, now);
    let label = fleet_node::courier_label(courier);
    let shared = fleet_node::courier_shared_summary(courier);
    let selected = state
        .fleet
        .selected_member
        .as_deref()
        .is_some_and(|id| id == courier.member.id);
    let member_id = courier.member.id.clone();
    let remove_id = courier.member.id.clone();
    let shift = courier.active_shift.as_ref().map(|shift| {
        format!("Turno iniciado {}", fleet_node::relative_age_label(now, shift.started_at))
    }).unwrap_or_else(|| "Sin turno activo".into());
    let location_available = agency_ops::can(state.agency.role_view, agency_ops::FleetAction::ViewFleetMap)
        && fleet_node::courier_last_known(courier, now).is_some();
    let action = if location_available { "Ver en el mapa" } else { "Ver detalle" };
    let tone = if matches!(fix, CourierFix::Live { .. }) {
        merchant_ui::Tone::Success
    } else if courier.active_shift.is_some() {
        merchant_ui::Tone::Warning
    } else {
        merchant_ui::Tone::Neutral
    };
    let courier_short = fleet_node::short_id(&courier.member.id);
    let mut identity = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(1.0)
        .child(
            text(label.clone())
                .font(theme::CARD_TITLE)
                .color(t.text)
                .truncate(),
        )
        .child(
            text(format!(
                "ID {courier_short} · {} · {} · {}",
                if courier.member.status == "active" {
                    "Activo"
                } else {
                    "Revocado"
                },
                plural_text(courier.devices.len(), "dispositivo", "dispositivos"),
                plural_text(
                    courier.active_session_count.max(0) as usize,
                    "sesión",
                    "sesiones"
                ),
            ))
            .font(theme::CHIP_SUB)
            .color(t.text_secondary)
            .truncate(),
        );
    if let Some(shared) = &shared {
        identity = identity.child(
            text(shared.clone())
                .font(theme::CHIP_SUB)
                .color(t.text_secondary)
                .max_lines(1)
                .truncate()
                .help(shared.clone()),
        );
    }
    let mut card = col()
        .key(format!("agency-node-courier-card-{idx}"))
        .w_full()
        .h(ROSTER_CARD_H)
        .padding(12.0)
        .gap(6.0)
        .radius(crate::ui::CARD_RADIUS)
        .fill(if selected { t.accent_soft } else { t.panel })
        .border(1.0, if selected { t.accent_border } else { t.control_border })
        .border_layout();
    let select = interactive(
        row()
            .key(format!("agency-node-courier-{idx}"))
            .role("button")
            .label(format!("{action}, {label}, {fix_short}"))
            .checked(selected)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .w_full()
            .center_y()
            .gap(10.0)
            .hover(t.hover)
            .press(t.press)
            .on_press(move |state: &mut State| {
                select_courier(state, &member_id);
            })
            .child(
                el().size(38.0, 38.0)
                    .radius(12.0)
                    .center()
                    .fill(t.panel)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .child(icon(&CUSTOMERS_ICON, 17.0).color(t.accent_text)),
            )
            .child(identity)
            .child(merchant_ui::badge(fix_short, tone, t))
            .child(text(action).font(theme::TAB_LABEL).color(t.accent_text))
            .child(icon(&crate::icons::CHEVRON_RIGHT_ICON, 15.0).color(t.accent_text)),
    );
    card = card
        .child(select)
        .child(
            text(fix_detail.clone())
                .font(theme::CHIP_SUB)
                .color(t.text_secondary)
                .max_lines(2)
                .wrap()
                .help(fix_detail),
        )
        ;
    let mut footer = row().w_full().center_y().gap(8.0)
        .child(text(shift).font(theme::CAPTION).color(t.text_secondary).grow(1.0).min_w(0.0).truncate());
    if can_manage {
        footer = footer.child(crate::ui::button(
                    format!("agency-node-remove-{idx}"),
                    "Revocar acceso",
                    Some(&X_ICON),
                    crate::ui::ButtonTone::Quiet,
                    crate::ui::ButtonSize::Compact,
                    (!online).then_some("Se necesita conexión para revocar el acceso."),
                    t,
                    move |state: &mut State| {
                        agency_ops::open_confirm_remove_node_courier(state, &remove_id);
                    },
                ));
    }
    card.child(footer)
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
    let active_count = s
        .fleet
        .couriers
        .iter()
        .filter(|courier| courier.member.status == "active")
        .count();
    let revoked_count = s.fleet.couriers.len().saturating_sub(active_count);
    let count = match (active_count, revoked_count) {
        (active, 0) => plural_text(active, "courier activo", "couriers activos"),
        (0, revoked) => plural_text(revoked, "courier revocado", "couriers revocados"),
        (active, revoked) => format!(
            "{} · {}",
            plural_text(active, "courier activo", "couriers activos"),
            plural_text(revoked, "revocado", "revocados")
        ),
    };
    let can_manage = agency_ops::can(
        s.agency.role_view,
        agency_ops::FleetAction::ManageCouriers,
    );
    let mut header_actions = row().flex_wrap().center_y().gap(8.0).child(node_status_badge(
        "agency-node-roster-badge".to_string(),
        &s.fleet,
        t,
    ));
    if can_invite && s.fleet.online() {
        header_actions = header_actions.child(pill_button(
            "agency-node-invite".to_string(),
            "Invitar courier",
            t,
            true,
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
            Some(if matches!(s.fleet.status, FleetStatus::Error(_)) {
                "agency-node-roster-error"
            } else {
                "agency-node-roster-loading"
            }),
        )
    } else if s.fleet.couriers.is_empty() {
        let action = if can_invite && s.fleet.online() {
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
            "Aún no hay couriers",
            "Tu equipo aparecerá aquí cuando acepte la invitación desde la app Lumon.",
            action,
            t,
        )
    } else {
        let search = merchant_ui::list_search(
            "agency-roster-search-input", "agency-roster-clear",
            "Buscar por nombre, placa, zona o ID", &s.roster_query,
            |state| &mut state.roster_query,
            |state| state.roster_query = TextEdit::default(), t,
        ).key("agency-roster-search");
        let list = col()
            .key("agency-node-roster-list")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(10.0)
            .child(search)
            .child(roster_filters(s, t));
        let mut viewport = merchant_ui::page_scroll("agency-node-roster-viewport").gap(10.0);
        let visible_ids: std::rc::Rc<Vec<String>> =
            std::rc::Rc::new(node_roster_active_ids(s));
        let active_total = visible_ids.len();
        let query = crate::index::fold(s.roster_query.text.trim());
        let revoked: Vec<_> = s.fleet.couriers.iter()
            .filter(|courier| s.disclosure.roster_filter == RosterFilter::All
                && courier.member.status != "active"
                && matches_courier(courier, &query, &fleet_node::courier_label(courier)))
            .collect();
        if active_total == 0 && revoked.is_empty() {
            viewport = viewport.child(merchant_ui::empty_state(
                "agency-roster-filter-empty", &crate::icons::SEARCH_ICON, "Sin coincidencias",
                "Prueba con otro nombre o cambia el filtro.",
                Some(merchant_ui::button("agency-roster-reset", "Ver todo el equipo", None, false, t,
                    |state| open_roster(state, RosterFilter::All))), t,
            ));
        } else if active_total > 0 {
            let key_ids = visible_ids.clone();
            let row_ids = visible_ids.clone();
            let tokens = *t;
            let rows = col()
                .key("agency-node-roster-rows")
                .w_full()
                .growth(GrowthSpec::default())
                .virtual_rows(
                    active_total,
                    ROSTER_ROW_STRIDE,
                    move |_: &State, i| {
                        key_ids
                            .get(i)
                            .map(|id| format!("agency-roster-row-{id}"))
                            .unwrap_or_else(|| format!("agency-roster-row-{i}"))
                            .into()
                    },
                    move |state: &State, i| {
                        let Some(member_id) = row_ids.get(i) else {
                            return el().w_full().h(ROSTER_ROW_STRIDE);
                        };
                        let Some(courier) = state
                            .fleet
                            .couriers
                            .iter()
                            .find(|courier| courier.member.id.as_str() == member_id.as_str())
                        else {
                            return el().w_full().h(ROSTER_ROW_STRIDE);
                        };
                        let now = state.fleet.node_now_ms();
                        let online = state.fleet.online();
                        col()
                            .key(format!("agency-roster-slot-{i}"))
                            .w_full()
                            .h(ROSTER_ROW_STRIDE)
                            .pb(10.0)
                            .child(node_active_courier_card(
                                state, courier, i, now, online, can_manage, &tokens,
                            ))
                    },
                )
                .virtual_overscan(1.0, 0.5);
            viewport = viewport.child(rows);
        }
        for (idx, courier) in revoked.into_iter().enumerate() {
            let label = fleet_node::courier_label(courier);
            let shared = fleet_node::courier_shared_summary(courier);
            let delete_id = courier.member.id.clone();
            let courier_short = fleet_node::short_id(&courier.member.id);
            let mut identity = col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(label.clone())
                        .font(theme::CARD_TITLE)
                        .color(t.text)
                        .truncate(),
                )
                .child(
                    text(format!(
                        "ID {courier_short} · Revocado · {} · {}",
                        plural_text(
                            courier.devices.len(),
                            "dispositivo",
                            "dispositivos"
                        ),
                        plural_text(
                            courier.active_session_count.max(0) as usize,
                            "sesión",
                            "sesiones"
                        ),
                    ))
                    .font(theme::CHIP_SUB)
                    .color(t.text_secondary)
                    .truncate(),
                );
            if let Some(shared) = &shared {
                identity = identity.child(
                    text(shared.clone())
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary)
                        .wrap(),
                );
            }
            let mut card = col()
                .key(format!("agency-node-revoked-card-{idx}"))
                .w_full()
                .padding(12.0)
                .gap(6.0)
                .radius(14.0)
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(
                    row()
                        .key(format!("agency-node-revoked-{idx}"))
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
                                .child(icon(&CUSTOMERS_ICON, 17.0).color(t.text_secondary)),
                        )
                        .child(identity)
                        .child(badge("Revocado".to_string(), t)),
                );
            if can_manage {
                card = card.child(
                    row()
                        .w_full()
                        .justify_end()
                        .child(crate::ui::button(
                            format!("agency-node-delete-revoked-{idx}"),
                            "Eliminar registro",
                            Some(&TRASH_ICON),
                            crate::ui::ButtonTone::Danger,
                            crate::ui::ButtonSize::Compact,
                            (!s.fleet.online()).then_some("Se necesita conexión para eliminar el registro."),
                            t,
                            move |state: &mut State| {
                                agency_ops::open_confirm_delete_node_courier(
                                    state,
                                    &delete_id,
                                );
                            },
                        )),
                );
            }
            viewport = viewport.child(card);
        }
        list.child(viewport)
    };

    let mut content = if can_view_roster && s.fleet.has_data() && !s.fleet.couriers.is_empty() {
        col().key("agency-roster-scroll").grow(1.0).w_full().min_h(0.0).px(4.0).pt(4.0)
    } else {
        merchant_ui::page_scroll("agency-roster-scroll")
    }.gap(14.0)
        .child(merchant_ui::page_header(
            "agency-roster-header", "", "Couriers",
            if can_view_roster && s.fleet.has_data() { count } else { String::new() },
            Some(header_actions), t,
        ));
    if can_view_roster && s.fleet.has_data() && !s.fleet.online() {
        content = content.child(merchant_ui::info_note(
            "Sin conexión. Los turnos y las ubicaciones corresponden a la última actualización.", t,
        ));
    }
    content = content.child(body);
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
            .focus_ring(2.0, 2.0, t.focus)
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
                .focus_within_ring(1.5, 0.0, t.focus)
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
        .backdrop_blur(rune::BackdropBlur::new(10.0))
        .fill(t.scrim)
        .child(body)
}
