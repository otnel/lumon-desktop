//! Courier agency operator console.
//!
//! A courier admin manages the couriers of their own agency: a dashboard with
//! fleet KPIs, a live OpenStreetMap fleet map refreshed every five minutes,
//! per-courier metrics (presence, offers accepted / denied / pending,
//! completed deliveries and acceptance rate) and a roster. The default roster
//! is empty so no invented couriers or metrics are shown; the explicit
//! "Datos de ejemplo" action loads a clearly labelled sample fleet.

use std::time::Duration;

use rune::{
    Align, El, ScrollSpec, SurfaceFit, TextEdit, col, el, icon, row, text, text_input,
};

use crate::State;
use crate::icons::{
    ACTIVITY_ICON, BANKNOTE_ICON, CHECK_ICON, CUSTOMERS_ICON, REPEAT_ICON, TRUCK_ICON,
    USER_PLUS_ICON, X_ICON,
};
use crate::location;
use crate::roles::{Kpi, empty_state, kpi_row, section_header};
use crate::theme::{self, Tokens};
use crate::view::{interactive, panel_shell};

/// The agency re-checks courier locations every five minutes.
pub const REFRESH_SECS: f64 = 300.0;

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
    pub zone_idx: usize,
    pub presence: Presence,
    pub lat: f32,
    pub lng: f32,
    pub last_fix: Option<f64>,
    pub offers_accepted: u32,
    pub offers_denied: u32,
    pub offers_pending: u32,
    pub deliveries_completed: u32,
}

#[derive(Default)]
pub struct AddCourierDraft {
    pub name: TextEdit,
    pub zone: usize,
    pub error: Option<String>,
}

pub struct AgencyState {
    /// Signed-in Courier admin account that owns this agency (privacy scope).
    pub owner: Option<String>,
    pub name: String,
    pub couriers: Vec<Courier>,
    pub next_id: u32,
    pub selected: Option<u32>,
    pub add_open: bool,
    pub add: AddCourierDraft,
    pub next_refresh: Option<f64>,
    pub last_refresh: Option<f64>,
    pub refresh_now: bool,
    pub refresh_count: u32,
    /// True while the roster holds the explicit labelled sample fleet.
    pub sample: bool,
    pub rename_open: bool,
    pub rename_draft: TextEdit,
    pub rename_error: Option<String>,
}

impl Default for AgencyState {
    fn default() -> Self {
        Self {
            owner: None,
            name: "Mi agencia".to_string(),
            couriers: Vec::new(),
            next_id: 1,
            selected: None,
            add_open: false,
            add: AddCourierDraft::default(),
            next_refresh: None,
            last_refresh: None,
            refresh_now: false,
            refresh_count: 0,
            sample: false,
            rename_open: false,
            rename_draft: TextEdit::default(),
            rename_error: None,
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
            add_open: false,
            add: AddCourierDraft::default(),
            next_refresh: state.agency.next_refresh,
            last_refresh: state.agency.last_refresh,
            refresh_now: state.agency.refresh_now,
            refresh_count: state.agency.refresh_count,
            sample: state.agency.sample,
            rename_open: false,
            rename_draft: TextEdit::default(),
            rename_error: None,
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

/// Deterministic local position inside the courier's zone. Local standalone
/// build: no GPS/backend feed, so positions stay near the zone center and
/// jitter slightly on each 5-minute refresh.
fn patrol_position(id: u32, zone_idx: usize, cycle: u32) -> (f32, f32) {
    let zone = &location::ZONES[zone_idx.min(location::ZONES.len() - 1)];
    let angle = id as f32 * 1.7 + cycle as f32 * 0.9;
    let radius = 0.0009 + (id % 3) as f32 * 0.0005;
    let dlat = angle.sin() * radius;
    let dlng = angle.cos() * radius * 1.3;
    (zone.lat + dlat, zone.lng + dlng)
}

fn fix_label(clock: Option<f64>) -> String {
    match clock {
        Some(_) => "Última posición local registrada".to_string(),
        None => "Sin posición registrada".to_string(),
    }
}

pub fn set_presence(s: &mut State, id: u32, presence: Presence) {
    if let Some(courier) = s.agency.couriers.iter_mut().find(|c| c.id == id) {
        courier.presence = presence;
    }
}

pub fn record_offer_accepted(s: &mut State, id: u32) {
    if let Some(courier) = s.agency.couriers.iter_mut().find(|c| c.id == id) {
        courier.offers_accepted = courier.offers_accepted.saturating_add(1);
        courier.offers_pending = courier.offers_pending.saturating_sub(1);
    }
}

pub fn record_offer_denied(s: &mut State, id: u32) {
    if let Some(courier) = s.agency.couriers.iter_mut().find(|c| c.id == id) {
        courier.offers_denied = courier.offers_denied.saturating_add(1);
        courier.offers_pending = courier.offers_pending.saturating_sub(1);
    }
}

pub fn record_delivery(s: &mut State, id: u32) {
    if let Some(courier) = s.agency.couriers.iter_mut().find(|c| c.id == id) {
        courier.deliveries_completed = courier.deliveries_completed.saturating_add(1);
    }
}

pub fn open_add(s: &mut State) {
    s.agency.add = AddCourierDraft::default();
    s.agency.add_open = true;
}

pub fn open_rename(s: &mut State) {
    s.agency.rename_draft = TextEdit::new(s.agency.name.clone());
    s.agency.rename_error = None;
    s.agency.rename_open = true;
}

pub fn close_rename(s: &mut State) {
    s.agency.rename_open = false;
    s.agency.rename_error = None;
}

pub fn save_rename(s: &mut State) {
    let name = s.agency.rename_draft.text.trim().to_string();
    if name.is_empty() {
        s.agency.rename_error = Some("Ingresa el nombre de tu agencia.".to_string());
        return;
    }
    if name.chars().count() > 80 {
        s.agency.rename_error = Some("El nombre admite hasta 80 caracteres.".to_string());
        return;
    }
    s.agency.name = name;
    s.agency.rename_open = false;
    s.agency.rename_error = None;
}

pub fn close_add(s: &mut State) {
    s.agency.add_open = false;
    s.agency.add.error = None;
}

pub fn add_courier(s: &mut State) {
    let name = s.agency.add.name.text.trim().to_string();
    if name.is_empty() {
        s.agency.add.error = Some("Ingresa el nombre del courier.".to_string());
        return;
    }
    if name.chars().count() > 60 {
        s.agency.add.error = Some("El nombre es demasiado largo.".to_string());
        return;
    }
    if s.agency.couriers.len() >= 64 {
        s.agency.add.error = Some("El equipo alcanzó el máximo local de 64 couriers.".to_string());
        return;
    }
    if s.agency.sample {
        // Adding a real courier replaces the demo fleet; never mix labelled
        // sample data with the agency's own roster.
        s.agency.couriers.clear();
        s.agency.sample = false;
        s.agency.name = "Mi agencia".to_string();
        s.agency.refresh_count = 0;
        s.agency.selected = None;
    }
    let zone = s.agency.add.zone.min(location::ZONES.len() - 1);
    let id = s.agency.next_id.max(1);
    s.agency.next_id = id + 1;
    let cycle = s.agency.refresh_count;
    let (lat, lng) = patrol_position(id, zone, cycle);
    let courier = Courier {
        id,
        name,
        zone_idx: zone,
        presence: Presence::Available,
        lat,
        lng,
        last_fix: s.agency.last_refresh,
        offers_accepted: 0,
        offers_denied: 0,
        offers_pending: 0,
        deliveries_completed: 0,
    };
    s.agency.couriers.push(courier);
    if s.agency.selected.is_none() {
        s.agency.selected = Some(id);
    }
    s.agency.add_open = false;
    s.agency.add.error = None;
    // Start the five-minute cycle as soon as the roster has a courier.
    if s.agency.next_refresh.is_none() {
        s.agency.last_refresh = None;
        s.agency.refresh_now = true;
    }
}

pub fn remove_courier(s: &mut State, id: u32) {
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
}

pub fn request_refresh(s: &mut State) {
    s.agency.refresh_now = true;
}

/// Loads the clearly labelled sample fleet for screenshots and local demos.
pub fn load_sample(s: &mut State) {
    let ids = [1, 2, 3, 4];
    let names = ["Ana Rojas", "Luis Vargas", "Marta Solís", "Diego Mora"];
    let zones = [0usize, 1, 2, 0];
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
        let (lat, lng) = patrol_position(id, zones[i], 0);
        let (accepted, denied, pending, deliveries) = metrics[i];
        s.agency.couriers.push(Courier {
            id,
            name: names[i].to_string(),
            zone_idx: zones[i],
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
}

/// Poll hook: refresh courier locations every five minutes (or on demand)
/// and arm the next wake-up. Returns `true` when state changed.
pub fn advance(s: &mut State, clock: f64, tx: &mut rune::Tx) -> bool {
    if s.agency.couriers.is_empty() {
        if s.agency.next_refresh.is_some() || s.agency.last_refresh.is_some() {
            s.agency.next_refresh = None;
            s.agency.last_refresh = None;
            return true;
        }
        return false;
    }
    if s.agency.next_refresh.is_none() {
        if s.agency.last_refresh.is_none() {
            // Restored or freshly added roster: take its first verified fix
            // on the next poll, then run the 5-minute cycle.
            s.agency.refresh_now = true;
        } else {
            s.agency.next_refresh = Some(clock + REFRESH_SECS);
            tx.wake_after(Duration::from_secs_f64(REFRESH_SECS));
            return false;
        }
    }
    let due = s.agency.refresh_now
        || s
            .agency
            .next_refresh
            .is_some_and(|next| clock >= next - 1e-6);
    if !due {
        return false;
    }
    s.agency.refresh_now = false;
    s.agency.refresh_count = s.agency.refresh_count.wrapping_add(1).max(1);
    let cycle = s.agency.refresh_count;
    for courier in &mut s.agency.couriers {
        if courier.presence.is_active() {
            let (lat, lng) = patrol_position(courier.id, courier.zone_idx, cycle);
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

/// Courier admin dashboard: agency KPIs, live fleet map and selected courier.
pub fn dashboard_panel(s: &State, t: &Tokens) -> El {
    let m = metrics(s);
    let total_accepted = m.accepted;
    let rate = m.acceptance_rate();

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
                        .child(if s.agency.sample {
                            badge("Datos de ejemplo".to_string(), t)
                        } else {
                            badge("Datos locales".to_string(), t)
                        })
                        .child(badge("Cada 5 min".to_string(), t))
                        .child(pill_button(
                            "agency-rename-open".to_string(),
                            "Renombrar",
                            t,
                            false,
                            open_rename,
                        )),
                ),
        );

    if s.agency.couriers.is_empty() {
        content = content.child(
            empty_state(
                "agency-empty",
                &CUSTOMERS_ICON,
                "Sin couriers registrados",
                "Registra a los couriers de tu agencia para ver su estado, ubicación y métricas. También puedes cargar un equipo de ejemplo claramente etiquetado.",
                Some(
                    row()
                        .gap(8.0)
                        .child(pill_button(
                            "agency-add-first".to_string(),
                            "Agregar courier",
                            t,
                            true,
                            open_add,
                        ))
                        .child(pill_button(
                            "agency-load-sample".to_string(),
                            "Cargar ejemplo",
                            t,
                            false,
                            load_sample,
                        )),
                ),
                t,
            ),
        );
        return panel_shell("panel-left", t).child(content);
    }

    content = content
        .child(kpi_row(
            "agency-kpis",
            [
                Kpi {
                    key: "agency-kpi-active",
                    eyebrow: "COURIERS ACTIVOS",
                    value: format!("{} / {}", m.active, m.total),
                    delta: "Ubicación cada 5 min".to_string(),
                    icon: &ACTIVITY_ICON,
                },
                Kpi {
                    key: "agency-kpi-busy",
                    eyebrow: "OCUPADOS",
                    value: m.busy.to_string(),
                    delta: "En entrega ahora".to_string(),
                    icon: &TRUCK_ICON,
                },
                Kpi {
                    key: "agency-kpi-offers",
                    eyebrow: "OFERTAS ACEPTADAS",
                    value: total_accepted.to_string(),
                    delta: format!("{} rechazadas · {}", m.denied, rate_label(rate)),
                    icon: &CHECK_ICON,
                },
                Kpi {
                    key: "agency-kpi-deliveries",
                    eyebrow: "ENTREGAS COMPLETADAS",
                    value: m.deliveries.to_string(),
                    delta: format!("{} pendientes", m.pending),
                    icon: &BANKNOTE_ICON,
                },
            ],
            t,
        ))
        .child(
            col()
                .key("agency-map-section")
                .w_full()
                .gap(8.0)
                .child(section_header(
                    "agency-map-header",
                    "MAPA EN VIVO",
                    "Couriers activos de tu agencia",
                    format!("{} activos", m.active),
                    t,
                ))
                .child(fleet_map(s, t))
                .child(map_caption(s, t)),
        );

    if let Some(courier) = selected_courier(s) {
        content = content.child(courier_detail(courier, t));
    }

    panel_shell("panel-left", t).child(content)
}

fn selected_courier(s: &State) -> Option<&Courier> {
    let id = s.agency.selected?;
    s.agency.couriers.iter().find(|c| c.id == id)
}

fn fleet_map(s: &State, t: &Tokens) -> El {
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

    for courier in &s.agency.couriers {
        if !courier.presence.is_active() {
            continue;
        }
        let (x, y) = location::map_frac(courier.lat, courier.lng);
        let (fg, on_pin) = presence_colors(courier.presence, t);
        let selected = s.agency.selected == Some(courier.id);
        let id = courier.id;
        let zone_name = location::ZONES[courier.zone_idx.min(location::ZONES.len() - 1)].name;
        let label = format!("{} · {} · {}", courier.name, courier.presence.label(), zone_name);
        let initial = courier
            .name
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default();
        let pin = el()
            .key(format!("agency-pin-{id}"))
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
            .fill(fg)
            .border(if selected { 2.5 } else { 1.5 }, if selected { t.text } else { t.panel })
            .child(
                text(initial)
                    .font(theme::SMALL_BOLD)
                    .color(if courier.presence == Presence::Offline {
                        t.text_secondary
                    } else {
                        on_pin
                    }),
            )
            .help(label)
            .on_press(move |state: &mut State| state.agency.selected = Some(id));
        map = map.child(interactive(pin));
    }

    // Selected courier halo sits above the map but never steals clicks from
    // the interactive pin itself.
    if let Some(courier) = selected_courier(s)
        && courier.presence.is_active()
    {
        let (x, y) = location::map_frac(courier.lat, courier.lng);
        map = map.child(
            el().key("agency-pin-halo")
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

fn map_caption(s: &State, t: &Tokens) -> El {
    let m = metrics(s);
    let last = match s.agency.last_refresh {
        Some(_) => "Actualizado en el último ciclo".to_string(),
        None => "Esperando primer ciclo".to_string(),
    };
    let mut legend = row()
        .key("agency-legend")
        .flex_wrap()
        .center_y()
        .gap(10.0)
        .child(
            row()
                .center_y()
                .gap(5.0)
                .child(el().size(8.0, 8.0).radius(4.0).fill(t.accent))
                .child(
                    text(format!("{} disponibles", m.active.saturating_sub(m.busy)))
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary),
                ),
        )
        .child(
            row()
                .center_y()
                .gap(5.0)
                .child(el().size(8.0, 8.0).radius(4.0).fill(t.warning))
                .child(
                    text(format!("{} ocupados", m.busy))
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary),
                ),
        );

    if s.agency.sample {
        legend = legend.child(
            text("Datos de ejemplo")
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
                            text(format!("{} · {last}", "Cada 5 min"))
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary),
                        )
                        .child(
                            interactive(
                                row()
                                    .key("agency-refresh")
                                    .role("button")
                                    .label("Actualizar ubicaciones")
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
                                    .on_press(|state: &mut State| request_refresh(state))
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

fn courier_detail(courier: &Courier, t: &Tokens) -> El {
    let rate = acceptance_rate(courier);
    let zone = location::ZONES[courier.zone_idx.min(location::ZONES.len() - 1)].name;
    let id = courier.id;
    let mut stat_row = row().w_full().flex_wrap().gap(8.0);
    for (label, value, key) in [
        ("Ofertas aceptadas", courier.offers_accepted.to_string(), "accepted"),
        ("Ofertas rechazadas", courier.offers_denied.to_string(), "denied"),
        ("Ofertas pendientes", courier.offers_pending.to_string(), "pending"),
        ("Tasa de aceptación", pct_label(rate), "rate"),
        (
            "Entregas completadas",
            courier.deliveries_completed.to_string(),
            "deliveries",
        ),
    ] {
        stat_row = stat_row.child(
            col()
                .key(format!("agency-stat-{key}"))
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

    col()
        .key("agency-detail-section")
        .w_full()
        .gap(8.0)
        .child(section_header(
            "agency-detail-header",
            "COURIER",
            "Datos por courier",
            courier.presence.label().to_string(),
            t,
        ))
        .child(
            col()
                .key(format!("agency-detail-{}", courier.id))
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
                                    text(courier.name.clone())
                                        .font(theme::CARD_TITLE)
                                        .color(t.text)
                                        .truncate(),
                                )
                                .child(
                                    text(format!("{zone} · {}", fix_label(courier.last_fix)))
                                        .font(theme::CAPTION)
                                        .color(t.text_secondary)
                                        .truncate(),
                                ),
                        )
                        .child(presence_pill(courier.presence, t)),
                )
                .child(stat_row)
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .center_y()
                        .gap(6.0)
                        .child(
                            text("Estado:")
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary),
                        )
                        .child(pill_button(
                            format!("agency-set-available-{id}"),
                            "Disponible",
                            t,
                            courier.presence == Presence::Available,
                            move |state| set_presence(state, id, Presence::Available),
                        ))
                        .child(pill_button(
                            format!("agency-set-busy-{id}"),
                            "Ocupado",
                            t,
                            courier.presence == Presence::Busy,
                            move |state| set_presence(state, id, Presence::Busy),
                        ))
                        .child(pill_button(
                            format!("agency-set-offline-{id}"),
                            "Fuera de turno",
                            t,
                            courier.presence == Presence::Offline,
                            move |state| set_presence(state, id, Presence::Offline),
                        )),
                )
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .center_y()
                        .gap(6.0)
                        .child(
                            text("Registrar:")
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary),
                        )
                        .child(pill_button(
                            format!("agency-offer-accepted-{id}"),
                            "Oferta aceptada",
                            t,
                            false,
                            move |state| record_offer_accepted(state, id),
                        ))
                        .child(pill_button(
                            format!("agency-offer-denied-{id}"),
                            "Oferta rechazada",
                            t,
                            false,
                            move |state| record_offer_denied(state, id),
                        ))
                        .child(pill_button(
                            format!("agency-delivery-{id}"),
                            "Entrega completada",
                            t,
                            false,
                            move |state| record_delivery(state, id),
                        )),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .gap(8.0)
                        .child(
                            text("Ubicaciones y métricas locales; sin GPS ni backend conectado en esta versión.")
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary)
                                .wrap()
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(
                            interactive(
                                row()
                                    .key(format!("agency-remove-{}", courier.id))
                                    .role("button")
                                    .label(format!("Quitar a {}", courier.name))
                                    .focusable(true)
                                    .press_on_return()
                                    .focus_ring(2.0, 2.0, t.accent)
                                    .h(30.0)
                                    .px(10.0)
                                    .radius(15.0)
                                    .center_y()
                                    .fill(t.panel)
                                    .border(1.0, t.panel_border)
                                    .border_layout()
                                    .hover(t.hover)
                                    .press(t.press)
                                    .on_press(move |state: &mut State| remove_courier(state, id))
                                    .child(
                                        text("Quitar")
                                            .font(theme::CHIP_TITLE)
                                            .color(t.text_secondary),
                                    ),
                            ),
                        ),
                ),
        )
}

/// Couriers roster for the Courier admin "Couriers" section.
pub fn couriers_panel(s: &State, t: &Tokens) -> El {
    let m = metrics(s);
    let count = match m.total {
        1 => "1 courier".to_string(),
        n => format!("{n} couriers"),
    };

    let body = if s.agency.couriers.is_empty() {
        empty_state(
            "agency-roster-empty",
            &CUSTOMERS_ICON,
            "Aún no hay couriers en tu agencia",
            "Agrega couriers para monitorear su disponibilidad, ofertas y entregas. El equipo de ejemplo está etiquetado y solo se carga si lo pides.",
            Some(
                row()
                    .gap(8.0)
                    .child(pill_button(
                        "agency-roster-add-empty".to_string(),
                        "Agregar courier",
                        t,
                        true,
                        open_add,
                    ))
                    .child(pill_button(
                        "agency-roster-sample-empty".to_string(),
                        "Cargar ejemplo",
                        t,
                        false,
                        load_sample,
                    )),
            ),
            t,
        )
    } else {
        let mut list = col().key("agency-roster-list").w_full().gap(10.0);
        for courier in &s.agency.couriers {
            list = list.child(courier_row(s, courier, t));
        }
        list
    };

    let content = col()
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
                            text("Tu agencia")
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
                        .child(pill_button(
                            "agency-add-courier".to_string(),
                            "Agregar courier",
                            t,
                            true,
                            open_add,
                        ))
                        .child(pill_button(
                            "agency-refresh-roster".to_string(),
                            "Actualizar",
                            t,
                            false,
                            request_refresh,
                        )),
                ),
        )
        .child(section_header(
            "agency-roster-header",
            "EQUIPO",
            "Couriers de la agencia",
            count,
            t,
        ))
        .child(body)
        .child(presence_legend(t));

    panel_shell("panel-left", t).child(content)
}

fn presence_legend(t: &Tokens) -> El {
    row()
        .key("agency-roster-legend")
        .w_full()
        .flex_wrap()
        .gap(10.0)
        .child(
            text("Estado del courier:")
                .font(theme::CHIP_SUB)
                .color(t.text_secondary),
        )
        .child(presence_pill(Presence::Available, t))
        .child(presence_pill(Presence::Busy, t))
        .child(presence_pill(Presence::Offline, t))
}

fn courier_row(s: &State, courier: &Courier, t: &Tokens) -> El {
    let selected = s.agency.selected == Some(courier.id);
    let id = courier.id;
    let zone = location::ZONES[courier.zone_idx.min(location::ZONES.len() - 1)].name;
    let rate = acceptance_rate(courier);
    interactive(
        col()
            .key(format!("agency-courier-{}", courier.id))
            .role("button")
            .label(format!("{}, {}", courier.name, courier.presence.label()))
            .checked(selected)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .w_full()
            .padding(12.0)
            .gap(8.0)
            .radius(14.0)
            .fill(if selected { t.accent_soft } else { t.control })
            .border(1.0, if selected { t.accent } else { t.panel_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(move |state: &mut State| {
                state.agency.selected = Some(id);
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
                                text(courier.name.clone())
                                    .font(theme::CARD_TITLE)
                                    .color(t.text)
                                    .truncate(),
                            )
                            .child(
                                text(format!("{zone} · {} ofertas aceptadas", courier.offers_accepted))
                                    .font(theme::CHIP_SUB)
                                    .color(t.text_secondary)
                                    .truncate(),
                            ),
                    )
                    .child(presence_pill(courier.presence, t)),
            )
            .child(
                row()
                    .w_full()
                    .flex_wrap()
                    .gap(8.0)
                    .child(
                        text(format!("Rechazadas {}", courier.offers_denied))
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary),
                    )
                    .child(
                        text(format!("Pendientes {}", courier.offers_pending))
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary),
                    )
                    .child(
                        text(format!("Aceptación {}", pct_label(rate)))
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary),
                    )
                    .child(
                        text(format!("Entregas {}", courier.deliveries_completed))
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary),
                    ),
            ),
    )
}

/// Modal: register a courier in the admin's own agency.
pub fn add_courier_modal(s: &State, t: &Tokens) -> El {
    if !s.agency.add_open {
        return col();
    }
    let draft = &s.agency.add;

    let close = interactive(
        row()
            .key("agency-add-close")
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
            .on_press(|state: &mut State| close_add(state))
            .child(icon(&X_ICON, 14.0).color(t.text_secondary)),
    );

    let mut zone_pills = row().key("agency-add-zones").w_full().flex_wrap().gap(8.0);
    for (idx, zone) in location::ZONES.iter().enumerate() {
        let active = draft.zone == idx;
        zone_pills = zone_pills.child(interactive(
            row()
                .key(format!("agency-add-zone-{idx}"))
                .role("radio")
                .label(zone.name)
                .checked(active)
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.accent)
                .h(34.0)
                .px(12.0)
                .radius(17.0)
                .center_y()
                .fill(if active { t.accent } else { t.control })
                .border(1.0, if active { t.accent } else { t.panel_border })
                .border_layout()
                .hover(t.hover)
                .press(t.press)
                .on_press(move |state: &mut State| state.agency.add.zone = idx)
                .child(
                    text(zone.name)
                        .font(theme::TAB_LABEL)
                        .color(if active { t.on_accent } else { t.text }),
                ),
        ));
    }

    let name_input = text_input(&draft.name, theme::BODY)
        .key("agency-add-name")
        .label("Nombre del courier")
        .placeholder("Ej. Ana Rojas", t.text_secondary)
        .color(t.text)
        .align_y(Align::Center)
        .grow(1.0)
        .shrink()
        .h(38.0)
        .single_line()
        .on_edit_opt(|state: &mut State| Some(&mut state.agency.add.name));

    let mut body = col()
        .key("agency-add-form")
        .role("dialog")
        .label("Agregar courier")
        .w(440.0)
        .radius(22.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(22.0)
        .modal_tx(true, |state: &mut State, _tx| close_add(state))
        .on_escape(|state: &mut State, _tx| close_add(state))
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
                        .child(icon(&USER_PLUS_ICON, 18.0).color(t.accent_text))
                        .child(
                            text("Agregar courier")
                                .font(theme::SECTION_TITLE)
                                .color(t.text),
                        ),
                )
                .child(close),
        );

    if let Some(error) = &draft.error {
        body = body.child(
            row()
                .key("agency-add-error")
                .role("alert")
                .w_full()
                .px(12.0)
                .py(9.0)
                .radius(12.0)
                .fill(t.danger_soft)
                .border(1.0, t.danger)
                .border_layout()
                .child(
                    text(error.clone())
                        .font(theme::CHIP_TITLE)
                        .color(t.danger)
                        .wrap(),
                ),
        );
    }

    body = body
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text("Nombre")
                        .font(theme::CARD_TITLE)
                        .color(t.text),
                )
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
                ),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text("Zona de operación")
                        .font(theme::CARD_TITLE)
                        .color(t.text),
                )
                .child(zone_pills),
        )
        .child(
            text("El courier queda local, en tu agencia y disponible. Las ubicaciones se revisan cada 5 minutos; no se conecta GPS real en esta versión.")
                .font(theme::CHIP_SUB)
                .color(t.text_secondary)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .justify_end()
                .gap(8.0)
                .child(pill_button(
                    "agency-add-cancel".to_string(),
                    "Cancelar",
                    t,
                    false,
                    close_add,
                ))
                .child(pill_button(
                    "agency-add-save".to_string(),
                    "Agregar courier",
                    t,
                    true,
                    |state| {
                        // `add_courier` validates the name; the default button
                        // also submits on Enter from the text field.
                        add_courier(state);
                    },
                )),
        );

    row()
        .key("agency-add-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(t.scrim)
        .child(body)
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
