#![forbid(unsafe_code)]

mod agency;
mod auth;
mod catalog;
mod cloud;
mod chat;
mod deals;
mod explore;
mod home;
mod icons;
mod index;
mod location;
mod merchant;
mod merchant_ui;
mod notifications;
mod onboarding;
mod palette;
mod persistence;
mod photos;
mod roles;
mod settings;
mod shop;
mod storefront;
mod theme;
mod toasts;
mod tracking;
mod transition;
mod view;

use std::time::Duration;

use rune::{AppSpec, KeyEvent, TextEdit, Titlebar};

use crate::photos::Photos;
use crate::shop::{CartItem, Flow, PlacedOrder, ProductView};

/// The three LUMON profiles. Each one has its own navigation, home and
/// content — never mix them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    Cliente,
    CourierAdmin,
    Negocio,
}

impl Role {
    pub fn label(self) -> &'static str {
        match self {
            Role::Cliente => "Cliente",
            Role::CourierAdmin => "Courier admin",
            Role::Negocio => "Negocio",
        }
    }

    /// Pre-auth profile switch (profile chip). Replaced by the auth session.
    pub fn next(self) -> Self {
        match self {
            Role::Cliente => Role::CourierAdmin,
            Role::CourierAdmin => Role::Negocio,
            Role::Negocio => Role::Cliente,
        }
    }
}

/// An active delivery order. Presence opens the temporary customer↔courier chat
/// for the Cliente profile; there is no manual toggle. Real order fields arrive
/// with the API connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActiveOrder;

pub struct State {
    pub role: Role,
    pub selected: usize,
    pub sidebar_open: bool,
    pub left_tab: usize,
    pub draft: TextEdit,
    pub search: TextEdit,
    pub category: usize,
    pub business_filter: Option<usize>,
    pub zone: usize,
    pub location_modal: bool,
    pub favorites: Vec<usize>,
    pub active_order: Option<ActiveOrder>,
    pub photos: Option<Photos>,
    pub product_view: Option<ProductView>,
    pub cart: Vec<CartItem>,
    pub flow: Option<Flow>,
    pub orders: Vec<PlacedOrder>,
    pub order_seq: u32,
    /// Product sort order on the Cliente home: 0 relevance, 1 price ↑, 2 price ↓.
    pub sort: usize,
    pub command_open: bool,
    pub command_query: TextEdit,
    /// Selected business on the Negocio panel (index into `catalog::businesses()`).
    pub negocio_business: usize,
    /// Address / reference typed in the location modal.
    pub pickup_address: TextEdit,
    pub toasts: Vec<toasts::Toast>,
    /// Theme axes: monochrome is the main look, Color is the extra option.
    pub theme_style: theme::ThemeStyle,
    pub appearance: theme::Appearance,
    /// Session-only notifications (newest first) and the popover flag.
    pub notifications: Vec<notifications::Notice>,
    pub notifications_open: bool,
    pub notice_seq: u64,
    /// First-run welcome overlay; persisted once dismissed.
    pub onboarding: bool,
    /// Order number whose tracking modal is open.
    pub order_tracking: Option<String>,
    /// Temporary customer↔courier chat messages; never persisted.
    pub chat_messages: Vec<chat::ChatMessage>,
    /// Only show favorited products in the Cliente home grid.
    pub only_favorites: bool,
    /// Active slide of the home hero carousel (0..HERO_SLIDES).
    pub hero_slide: usize,
    /// User override: hold decorative loops and motion at their calm pose.
    pub reduce_motion: bool,
    /// Most recently opened product indices (newest first, max 8, session-local).
    pub recent: Vec<usize>,
    /// Storefront business index while a business page is open (Cliente).
    pub business_view: Option<usize>,
    /// Collapse the temporary chat panel to give the marketplace full width.
    pub chat_collapsed: bool,
    /// Explorar filter column visibility.
    pub explore_filters_open: bool,
    /// Explorar price interval (0 all, 1 <2000, 2 2000-5000, 3 >5000).
    pub explore_price: usize,
    /// Explorar max distance from zone in km (0 all, 1 <=1, 2 <=3).
    pub explore_distance: usize,
    /// Explorar business selector search.
    pub explore_biz_query: TextEdit,
    /// Explorar incremental page size (cursor-style "load more").
    pub explore_limit: usize,
    /// Storefront search, selected category chip and incremental page size.
    pub storefront_query: TextEdit,
    pub storefront_category: usize,
    pub storefront_limit: usize,
    /// Session recent search queries for the command palette.
    pub recent_searches: Vec<String>,
    /// Shell hot-swap mask: kind, progress, start clock and trigger sequence.
    pub swap_kind: Option<transition::SwapKind>,
    pub swap_progress: f32,
    pub swap_started: Option<f64>,
    pub swap_seq: u32,
    /// Normalized [x, y] origin of the update wave (near the update button).
    pub swap_origin: [f32; 2],
    /// An update is available; the update popover offers the Actualizar action.
    pub update_available: bool,
    /// Merchant-owned local catalog products (session-local / persisted).
    pub merchant: merchant::MerchantState,
    /// Courier admin agency roster, metrics and 5-minute refresh state.
    pub agency: agency::AgencyState,
    /// Local account authentication overlay and active session.
    pub auth: auth::AuthState,
    pub account: Option<auth::Session>,
    pub account_menu_open: bool,
    /// Cloudflare Worker connectivity and Better Auth backend state.
    pub cloud: cloud::CloudState,
    pub cloud_user_name: Option<String>,
    /// Clock deadline for the post-update notice card; `None` when hidden.
    pub update_notice_until: Option<f64>,
    /// Set when Reduce Motion accepts an update so the notice appears next poll.
    pub update_notice_pending: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            role: Role::Cliente,
            selected: 0,
            sidebar_open: true,
            left_tab: 0,
            draft: TextEdit::default(),
            search: TextEdit::default(),
            category: 0,
            business_filter: None,
            zone: 0,
            location_modal: false,
            favorites: Vec::new(),
            active_order: None,
            photos: None,
            product_view: None,
            cart: Vec::new(),
            flow: None,
            orders: Vec::new(),
            order_seq: 0,
            sort: 0,
            command_open: false,
            command_query: TextEdit::default(),
            negocio_business: 0,
            pickup_address: TextEdit::default(),
            toasts: Vec::new(),
            theme_style: theme::ThemeStyle::default(),
            appearance: theme::Appearance::default(),
            notifications: Vec::new(),
            notifications_open: false,
            notice_seq: 0,
            onboarding: false,
            order_tracking: None,
            chat_messages: Vec::new(),
            hero_slide: 0,
            only_favorites: false,
            reduce_motion: false,
            recent: Vec::new(),
            business_view: None,
            chat_collapsed: false,
            explore_filters_open: true,
            explore_price: 0,
            explore_distance: 0,
            explore_biz_query: TextEdit::default(),
            explore_limit: 24,
            storefront_query: TextEdit::default(),
            storefront_category: 0,
            storefront_limit: 24,
            recent_searches: Vec::new(),
            swap_kind: None,
            swap_progress: 0.0,
            swap_started: None,
            swap_seq: 0,
            swap_origin: [0.13, 0.86],
            update_available: false,
            merchant: merchant::MerchantState::default(),
            agency: agency::AgencyState::default(),
            auth: auth::AuthState::default(),
            account: None,
            account_menu_open: false,
            cloud: cloud::CloudState::default(),
            cloud_user_name: None,
            update_notice_until: None,
            update_notice_pending: false,
        }
    }
}

impl State {
    pub fn photos_ready(&self) -> bool {
        self.photos.as_ref().is_some_and(|photos| photos.ready())
    }

    /// Opens the product window and records the product in Recientes.
    pub fn open_product(&mut self, idx: usize) {
        if idx < catalog::products().len() {
            self.recent.retain(|seen| *seen != idx);
            self.recent.insert(0, idx);
            self.recent.truncate(8);
        }
        self.product_view = Some(ProductView::new(idx));
    }

    /// Opens a business storefront, resetting its in-store filters.
    pub fn open_storefront(&mut self, idx: usize) {
        self.business_view = Some(idx);
        self.storefront_query.replace_text("");
        self.storefront_category = 0;
        self.storefront_limit = 24;
    }

    /// Closes the open storefront back to the current section.
    pub fn close_storefront(&mut self) {
        self.business_view = None;
    }

    /// Navigates to a Cliente section, leaving any open storefront.
    pub fn go_to(&mut self, section: usize) {
        self.selected = section;
        self.business_view = None;
    }

    /// Switches the active left-panel tab.
    pub fn set_left_tab(&mut self, tab: usize) {
        self.left_tab = tab;
    }

    /// Switches profile and resets per-profile shell state.
    pub fn set_role(&mut self, role: Role) {
        if self.role == role {
            return;
        }
        self.role = role;
        self.selected = 0;
        self.left_tab = 0;
        self.business_view = None;
        self.chat_collapsed = false;
        self.search.replace_text("");
        self.draft.replace_text("");
    }

    /// Cycles the profile, resetting per-profile shell state.
    pub fn cycle_profile(&mut self) {
        self.set_role(self.role.next());
    }

    /// Switches the colour style without restarting or masking the shell.
    pub fn set_theme_style(&mut self, style: theme::ThemeStyle) {
        self.theme_style = style;
    }

    /// Switches the appearance axis without restarting or masking the shell.
    pub fn set_appearance(&mut self, appearance: theme::Appearance) {
        self.appearance = appearance;
    }
}

/// Ctrl/Cmd+K toggles the command palette. Returns `true` when consumed.
fn palette_shortcut(s: &mut State, ev: &KeyEvent) -> bool {
    if ev.is_command('k') {
        s.command_open = !s.command_open;
        if !s.command_open {
            s.command_query.replace_text("");
        }
        return true;
    }
    false
}

fn on_key(s: &mut State, ev: &KeyEvent, _tx: &mut rune::Tx) -> bool {
    if s.auth.open {
        return false;
    }
    if s.swap_active() {
        s.finish_swap();
    }
    palette_shortcut(s, ev)
}

/// Named snapshot states. Each entry mutates a fresh `State`.
const SCENES: &[(&str, fn(&mut State))] = &[
    ("chat", |s| s.active_order = Some(ActiveOrder)),
    ("courier", |s| s.role = Role::CourierAdmin),
    ("courier-admin", |s| {
        s.role = Role::CourierAdmin;
        agency::load_sample(s);
    }),
    ("merchant", |s| s.role = Role::Negocio),
    ("merchant-setup", |s| {
        s.role = Role::Negocio;
        s.account = Some(auth::Session {
            email: "negocio@lumon.cr".to_string(),
            role: Role::Negocio,
        });
    }),
    ("merchant-catalog", |s| {
        s.role = Role::Negocio;
        s.selected = 2;
    }),
    ("merchant-promos", |s| {
        s.role = Role::Negocio;
        s.selected = 3;
        merchant::open_new_promo(s, 0);
        if let Some(draft) = s.merchant.promo_draft.as_mut() {
            draft.code.replace_text("BARRIO10");
            draft.value.replace_text("10");
            draft.min_order.replace_text("5000");
        }
        merchant::save_promo(s);
    }),
    ("merchant-hours", |s| {
        s.role = Role::Negocio;
        s.selected = 5;
        merchant::ensure_hours(s, 0);
        merchant::toggle_day(s, 0, 0);
    }),
    ("merchant-locations", |s| {
        s.role = Role::Negocio;
        s.selected = 6;
    }),
    ("merchant-team", |s| {
        s.role = Role::Negocio;
        s.selected = 7;
        merchant::open_team_form(s);
        if let Some(draft) = s.merchant.team_draft.as_mut() {
            draft.name.replace_text("María Fernández");
            draft.role = merchant::TeamRole::Manager;
        }
        merchant::save_team_member(s, 0);
    }),
    ("merchant-analytics", |s| {
        s.role = Role::Negocio;
        s.selected = 8;
    }),
    ("location", |s| s.location_modal = true),
    ("product", |s| s.product_view = Some(ProductView::new(42))),
    ("cart", |s| {
        s.cart = vec![
            CartItem {
                product_idx: 0,
                qty: 2,
                choices: Vec::new(),
                unit_price: catalog::products()[0].price,
            },
            CartItem {
                product_idx: 42,
                qty: 1,
                choices: vec![("Pollo".to_string(), 400)],
                unit_price: catalog::products()[42].price + 400,
            },
        ];
        s.flow = Some(Flow::default());
    }),
    ("payment", |s| {
        s.cart = vec![CartItem {
            product_idx: 0,
            qty: 1,
            choices: Vec::new(),
            unit_price: catalog::products()[0].price,
        }];
        let mut flow = Flow::default();
        flow.step = shop::Step::Payment;
        s.flow = Some(flow);
    }),
    ("palette", |s| s.command_open = true),
    ("onboarding", |s| s.onboarding = true),
    ("explore", |s| s.selected = 1),
    ("notifications", |s| {
        s.notifications_open = true;
        s.notice_seq = 3;
        s.notifications = vec![
            notifications::Notice {
                id: 3,
                title: format!("{} confirmado", catalog::products()[0].name),
                detail: format!(
                    "{} · {}",
                    catalog::products()[0].business,
                    home::format_price(catalog::products()[0].price)
                ),
                kind: notifications::NoticeKind::Order,
                read: false,
            },
            notifications::Notice {
                id: 2,
                title: "Guardado en favoritos".to_string(),
                detail: format!(
                    "{} · {}",
                    catalog::products()[35].name, catalog::products()[35].business
                ),
                kind: notifications::NoticeKind::Favorite,
                read: false,
            },
            notifications::Notice {
                id: 1,
                title: "Bienvenido a LUMON".to_string(),
                detail: "Explora el catálogo completo de tu barrio.".to_string(),
                kind: notifications::NoticeKind::System,
                read: true,
            },
        ];
    }),
    ("tracking", |s| {
        let item = CartItem {
            product_idx: 0,
            qty: 1,
            choices: Vec::new(),
            unit_price: catalog::products()[0].price,
        };
        s.orders = vec![PlacedOrder {
            number: "LM-0001".to_string(),
            subtotal: item.unit_price,
            total: item.unit_price,
            items: vec![item],
            fulfillment: shop::Fulfillment::Pickup,
            payment: shop::Payment::Sinpe,
            address: String::new(),
            payment_note: String::new(),
            fee: 0,
        }];
        s.order_seq = 1;
        s.order_tracking = Some("LM-0001".to_string());
    }),
    ("color-dark", |s| {
        s.theme_style = theme::ThemeStyle::Color;
        s.appearance = theme::Appearance::Dark;
    }),
    ("color-light", |s| {
        s.theme_style = theme::ThemeStyle::Color;
        s.appearance = theme::Appearance::Light;
    }),
    ("emerald-dark", |s| {
        s.theme_style = theme::ThemeStyle::Emerald;
        s.appearance = theme::Appearance::Dark;
    }),
    ("emerald-light", |s| {
        s.theme_style = theme::ThemeStyle::Emerald;
        s.appearance = theme::Appearance::Light;
    }),
    ("sunset-dark", |s| {
        s.theme_style = theme::ThemeStyle::Sunset;
        s.appearance = theme::Appearance::Dark;
    }),
    ("sunset-light", |s| {
        s.theme_style = theme::ThemeStyle::Sunset;
        s.appearance = theme::Appearance::Light;
    }),
    ("violet-dark", |s| {
        s.theme_style = theme::ThemeStyle::Violet;
        s.appearance = theme::Appearance::Dark;
    }),
    ("violet-light", |s| {
        s.theme_style = theme::ThemeStyle::Violet;
        s.appearance = theme::Appearance::Light;
    }),
    ("mono-light", |s| s.appearance = theme::Appearance::Light),
    ("mono-dark", |s| s.appearance = theme::Appearance::Dark),
    ("done", |s| {
        let product = &catalog::products()[0];
        let item = shop::CartItem {
            product_idx: 0,
            qty: 1,
            choices: Vec::new(),
            unit_price: product.price,
        };
        let order = shop::PlacedOrder {
            number: "LM-0001".to_string(),
            items: vec![item],
            fulfillment: shop::Fulfillment::Pickup,
            payment: shop::Payment::Cash,
            address: String::new(),
            payment_note: "Efectivo al retirar".to_string(),
            subtotal: product.price,
            fee: 0,
            total: product.price,
        };
        s.orders = vec![order.clone()];
        s.order_seq = 1;
        s.active_order = Some(ActiveOrder);
        let mut flow = shop::Flow::default();
        flow.step = shop::Step::Done;
        flow.order = Some(order);
        s.flow = Some(flow);
    }),
    ("recent", |s| s.recent = vec![42, 5, 0]),
    ("storefront", |s| s.open_storefront(0)),
    ("search", |s| s.search.replace_text("pollo")),
    ("explore-filters", |s| {
        s.selected = 1;
        s.explore_price = 2;
        s.explore_distance = 1;
        s.explore_limit = 12;
    }),
    ("chat-collapsed", |s| {
        s.active_order = Some(ActiveOrder);
        s.chat_collapsed = true;
    }),
    ("settings", |s| s.selected = 4),
    ("hero-1", |s| s.hero_slide = 1),
    ("hero-2", |s| s.hero_slide = 2),
    ("update", |s| s.update_available = true),
    ("signin", |s| {
        s.auth.open = true;
        s.auth.screen = auth::Screen::SignIn;
    }),
    ("signin-cloud", |s| {
        s.auth.open = true;
        s.auth.screen = auth::Screen::SignIn;
        s.cloud.enabled = true;
        s.cloud.providers_loaded = true;
        s.cloud.providers = cloud::Providers {
            apple: true,
            google: true,
            passkey: true,
            passkey_rp: "lumon.sh".to_string(),
        };
    }),
    ("signup", |s| {
        s.auth.open = true;
        s.auth.screen = auth::Screen::Register;
        s.auth.email.replace_text("cliente@lumon.cr");
        s.auth.role = Role::Cliente;
    }),
    ("verify", |s| {
        s.auth.open = true;
        s.auth.screen = auth::Screen::Verify;
        s.auth.email.replace_text("cliente@lumon.cr");
        s.auth.pending_email = Some("cliente@lumon.cr".to_string());
        s.auth.local_code = Some("482913".to_string());
        s.auth.notice =
            Some("Enviamos un código de verificación a cliente@lumon.cr.".to_string());
    }),
    ("favorites", |s| {
        s.favorites = vec![0, 35, 42];
        s.selected = 3;
    }),
];

/// Update-service hook: a signed manifest check can set `State::update_available`
/// before the first frame; the env flag keeps the prompt reproducible in dev.
fn update_available_on_launch() -> bool {
    std::env::var_os("LUMON_UPDATE_AVAILABLE").is_some_and(|value| !value.is_empty())
}

#[cfg(test)]
fn apply_scene(name: &str, s: &mut State) {
    let (_, scene) = SCENES
        .iter()
        .find(|(scene, _)| *scene == name)
        .unwrap_or_else(|| panic!("unknown scene: {name}"));
    scene(s);
    s.finish_swap();
}

fn main() {
    #[cfg(target_os = "windows")]
    rune::set_app_icon_resource(1);
    #[cfg(not(target_os = "windows"))]
    let _ = rune::set_app_icon(include_bytes!("../assets/icons/lumon-app-icon-512.png").to_vec());

    if !rune::is_headless() {
        rune::url_schemes(["pymeshub"]);
        if !rune::single_instance("lumon-desktop") {
            return;
        }
    }

    let app = rune::App::new(AppSpec::<State> {
        min_size: Some((960.0, 600.0)),
        scenes: SCENES,
        setup: Some(|s, waker| {
            s.photos = Some(Photos::load(waker));
            // Headless snapshots and scripted runs must start from a clean
            // state; interactive launches restore the saved preferences.
            if !std::env::args().any(|arg| arg == "--snap" || arg == "--script") {
                persistence::load_into(s);
            }
            // Interactive launches require an authenticated account; headless
            // snapshots/scripts keep deterministic scene state. Interactive runs
            // also connect to the Cloudflare Worker backend.
            if !rune::is_headless() {
                s.cloud.enable();
                auth::load_into(s);
                cloud::startup(s);
            }
            // Scene and saved-preference application never animate on launch.
            s.finish_swap();
            if update_available_on_launch() {
                s.update_available = true;
            }
        }),
        poll: Some(|s, t, tx| {
            let a = toasts::poll(s);
            let b = s.advance_swap(t, tx);
            let c = agency::advance(s, t, tx);
            let d = cloud::poll(s, tx);
            cloud::ensure_map(s);
            let e = persistence::autosave(s);
            a || b || c || d || e
        }),
        on_key: Some(on_key),
        ..AppSpec::new("Lumon", (1280.0, 800.0), State::default, view::view)
    })
    .settle_ready(Duration::from_secs(5), |s| s.photos_ready())
    .rest_after(Duration::from_secs(60))
    .titlebar(Titlebar::new(view::TITLEBAR_H))
    .compositor(transition::HotSwapCompositor::new())
    .on_open_url(cloud::on_open_url);
    if rune::is_headless() {
        app.run();
    } else {
        let handle = app.handle();
        app.on_ready(move |_| {
            // Register the deep-link handler for this executable so the browser's
            // OAuth/passkey return reaches the running app on Windows.
            let _ = handle.register_url_scheme("pymeshub");
        })
        .run();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn clicking_a_nav_item_selects_that_section() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut rt = Runtime::new(State::default(), view::view, (1280.0, 800.0), env);
        rt.frame(0.0);
        assert_eq!(rt.state.selected, 0);

        let (x, y) = rt.find("nav-1").expect("nav item rendered");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.selected, 1);
        assert!(rt.find("explore-scroll").is_some(), "nav-1 opens Explorar");
        assert!(!rt.state.swap_active(), "navigation never masks the shell");
    }

    #[test]
    fn shell_changes_do_not_start_the_update_swap() {
        let mut state = State::default();
        state.set_theme_style(theme::ThemeStyle::Color);
        assert!(!state.swap_active());

        state.set_appearance(theme::Appearance::Dark);
        assert!(!state.swap_active());

        state.cycle_profile();
        assert_eq!(state.role, Role::CourierAdmin);
        assert!(!state.swap_active());

        state.set_role(Role::Cliente);
        state.open_storefront(0);
        assert!(!state.swap_active());
        state.close_storefront();
        assert!(!state.swap_active());

        state.set_left_tab(1);
        assert_eq!(state.left_tab, 1);
        assert!(!state.swap_active());

        state.go_to(1);
        assert_eq!(state.selected, 1);
        assert!(!state.swap_active());
    }

    #[test]
    fn hot_swap_effect_slot_is_inert_and_skips_under_reduce_motion() {
        let mut rt = Runtime::new(State::default(), view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(
            rt.find("hot-swap-transition").is_some(),
            "the compositor slot is always mounted for frame capture"
        );
        rt.click("nav-1");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.selected, 1);

        let mut state = State {
            reduce_motion: true,
            update_available: true,
            ..State::default()
        };
        state.accept_update();
        assert!(!state.swap_active(), "Reduce Motion cuts straight to the destination");
        assert!(!state.update_available);
    }

    #[test]
    fn update_popup_accept_plays_the_hot_swap_and_dismiss_hides_it() {
        let mut rt = Runtime::new(
            State {
                update_available: true,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("update-popup").is_some(), "update prompt pops up");
        press(&mut rt, "update-button");
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.update_available);
        assert_eq!(rt.state.selected, 0);
        assert_eq!(rt.state.swap_kind, Some(transition::SwapKind::Update));
        assert!(rt.state.swap_active());

        let mut dismiss_rt = Runtime::new(
            State {
                update_available: true,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        dismiss_rt.frame(0.0);
        press(&mut dismiss_rt, "update-dismiss");
        dismiss_rt.frame(1.0 / 60.0);
        assert!(!dismiss_rt.state.update_available);
        assert!(!dismiss_rt.state.swap_active());

        let mut reduced = State {
            reduce_motion: true,
            ..State::default()
        };
        reduced.trigger_update();
        assert!(!reduced.swap_active(), "Reduce Motion keeps the cut");
    }

    #[test]
    fn update_button_stays_hidden_until_an_update_is_available() {
        let mut rt = Runtime::new(State::default(), view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("update-popup").is_none());
        assert!(rt.find("update-button").is_none());
    }

    #[test]
    fn update_notice_shows_after_settle_and_expires() {
        let mut state = State {
            update_available: true,
            ..State::default()
        };
        state.accept_update();
        let mut tx = rune::Tx::default();
        assert!(state.advance_swap(0.0, &mut tx));
        assert!(state.swap_active());
        state.swap_progress = 0.05;
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(
            rt.find("update-popup").is_some(),
            "prompt stays during the early Reiniciando frame"
        );

        assert!(rt.state.advance_swap(transition::SWAP_SECS, &mut tx));
        assert!(!rt.state.swap_active());
        assert!(rt.state.update_notice_until.is_some());
        rt.frame(1.0 / 60.0);
        rt.settle_all();
        rt.frame(0.0);
        assert!(rt.find("update-notice").is_some());
        assert!(rt.find("update-popup").is_none());

        let done = transition::SWAP_SECS + transition::UPDATE_NOTICE_SECS;
        assert!(rt.state.advance_swap(done, &mut tx));
        assert!(rt.state.update_notice_until.is_none());
        rt.frame(1.0 / 60.0);
        rt.settle_all();
        rt.frame(0.0);
        assert!(rt.find("update-notice").is_none());
    }

    #[test]
    fn hot_swap_skips_on_a_second_accept_and_ignores_persistence() {
        let mut state = State {
            update_available: true,
            ..State::default()
        };
        state.accept_update();
        assert!(state.swap_active());
        assert!(!persistence::encode(&state).contains("swap"));

        state.trigger_update();
        assert!(!state.swap_active(), "a second trigger finishes the running swap");
    }

    #[test]
    fn home_category_filters_products_and_businesses() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        // Zero-product categories are hidden; every shown category has products.
        let cats = home::product_categories();
        assert_eq!(cats.len(), 25);
        assert!(cats.iter().all(|(_, count, _)| *count > 0));
        assert_eq!(cats.iter().map(|(_, c, _)| *c).sum::<usize>(), catalog::products().len());

        let mut rt = Runtime::new(State::default(), view::view, (1280.0, 800.0), env);
        rt.frame(0.0);
        assert_eq!(rt.state.category, 0);
        assert!(rt.find("cat-1").is_some());
        assert!(rt.find("cat-26").is_none(), "only 25 product categories exist");

        let (x, y) = rt.find("cat-1").expect("first category rendered");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.category, 1);

        let (x, y) = rt.find("cat-all").expect("Todos pill rendered");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.category, 0);
    }

    #[test]
    fn sidebar_toggle_collapses_and_reopens() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut rt = Runtime::new(State::default(), view::view, (1280.0, 800.0), env);
        rt.frame(0.0);
        assert!(rt.state.sidebar_open);

        let (x, y) = rt.find("sidebar-toggle").expect("toggle rendered");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.sidebar_open);

        let (x, y) = rt.find("sidebar-toggle").expect("toggle still rendered");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.sidebar_open);
    }

    #[test]
    fn chat_panel_opens_only_with_an_active_order() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut rt = Runtime::new(State::default(), view::view, (1280.0, 800.0), env);
        rt.frame(0.0);
        assert!(rt.find("panel-right").is_none(), "no chat without an active order");
        assert!(rt.find("composer").is_none());
        assert!(rt.find("panel-left").is_some());

        let busy = State {
            active_order: Some(ActiveOrder),
            ..State::default()
        };
        let mut rt = Runtime::new(busy, view::view, (1280.0, 800.0), env);
        rt.frame(0.0);
        assert!(rt.find("panel-right").is_some(), "chat opens with an active order");
        assert!(rt.find("composer").is_some());
        assert!(rt.find("panel-left").is_some());
    }

    #[test]
    fn product_window_options_and_checkout_flow() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        // Sandwich (catalog idx 42) has a required option group.
        let mut rt = Runtime::new(
            State {
                product_view: Some(ProductView::new(42)),
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env,
        );
        rt.frame(0.0);
        assert!(rt.find("add-to-cart-disabled").is_some(), "required option pending");

        let (x, y) = rt.find("opt-0-1").expect("Pollo option rendered");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert!(rt.find("add-to-cart").is_some(), "option selected");

        let (x, y) = rt.find("add-to-cart").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.product_view.is_none());
        assert_eq!(rt.state.cart.len(), 1);
        assert_eq!(rt.state.cart[0].unit_price, catalog::products()[42].price + 400);

        let press = |rt: &mut Runtime<State>, key: &str| {
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} not found"));
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(1.0 / 60.0);
        };
        press(&mut rt, "cart-button");
        assert_eq!(rt.state.flow.as_ref().unwrap().step, shop::Step::Cart);
        press(&mut rt, "cart-next");
        assert_eq!(rt.state.flow.as_ref().unwrap().step, shop::Step::Fulfillment);
        press(&mut rt, "ful-next");
        assert_eq!(rt.state.flow.as_ref().unwrap().step, shop::Step::Payment);
        press(&mut rt, "pay-next");
        assert_eq!(rt.state.flow.as_ref().unwrap().step, shop::Step::Review);
        press(&mut rt, "order-confirm");
        assert_eq!(rt.state.flow.as_ref().unwrap().step, shop::Step::Done);
        assert_eq!(rt.state.orders.len(), 1);
        assert!(rt.state.cart.is_empty());
        assert!(rt.state.active_order.is_some(), "active order opens the temporary chat");
    }

    #[test]
    fn product_modal_dismisses_only_outside() {
        let mut rt = Runtime::new(
            State {
                product_view: Some(ProductView::new(42)),
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("product-dialog").is_some());

        press(&mut rt, "product-name");
        assert!(
            rt.state.product_view.is_some(),
            "clicking the product title keeps the window open"
        );
        press(&mut rt, "product-description");
        assert!(
            rt.state.product_view.is_some(),
            "clicking inside the product window keeps it open"
        );

        rt.pointer_down(24.0, 24.0);
        rt.pointer_up(24.0, 24.0);
        rt.frame(1.0 / 60.0);
        assert!(
            rt.state.product_view.is_none(),
            "clicking outside the product window closes it"
        );
    }

    #[test]
    fn profiles_are_separate_shells() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut rt = Runtime::new(State::default(), view::view, (1280.0, 800.0), env);
        rt.frame(0.0);
        assert_eq!(rt.state.role, Role::Cliente);
        assert!(rt.find("business-0").is_some(), "consumer marketplace on Cliente");

        let (x, y) = rt.find("profile-chip").expect("profile chip rendered");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.role, Role::CourierAdmin);
        assert_eq!(rt.state.selected, 0);
        assert!(rt.find("business-0").is_none(), "no marketplace in Courier admin");
        assert!(
            rt.find("agency-scroll").is_some(),
            "Courier admin agency dashboard"
        );

        // Courier admin has 4 sections (Panel, Couriers, Entregas, Ajustes).
        assert!(rt.find("nav-3").is_some());
        assert!(rt.find("nav-4").is_none());

        let (x, y) = rt.find("profile-chip").expect("profile chip rendered");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.role, Role::Negocio);
        assert!(rt.find("business-0").is_none(), "no marketplace in Negocio");
        assert!(
            rt.find("negocio-scroll").is_some(),
            "Negocio merchant panel"
        );
        // Negocio has 5 sections.
        assert!(rt.find("nav-4").is_some());
    }

    fn press(rt: &mut Runtime<State>, key: &str) {
        // `click` resolves the visible point inside ancestor clips, so pills inside
        // the home scroll can be pressed even when only partly in view.
        rt.click(key);
    }

    fn scroll_home(rt: &mut Runtime<State>, dy: f32) {
        rt.set_wheel_glide(false);
        rt.wheel(640.0, 400.0, dy);
        for _ in 0..4 {
            rt.frame(1.0 / 60.0);
        }
    }

    fn env_dark() -> Env {
        Env {
            system_dark: true,
            scale: 1.0,
        }
    }

    #[test]
    fn ctrl_k_toggles_the_command_palette() {
        let mut state = State::default();
        let ev = KeyEvent {
            key: rune::Key::Command('k'),
            mods: rune::Mods::CMD,
        };
        assert!(palette_shortcut(&mut state, &ev));
        assert!(state.command_open);
        assert!(palette_shortcut(&mut state, &ev));
        assert!(!state.command_open);
    }

    #[test]
    fn palette_opens_from_titlebar_and_activates_a_row() {
        let mut rt = Runtime::new(
            State {
                selected: 2,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(!rt.state.command_open);
        assert!(rt.find("command-open").is_some(), "titlebar capsule rendered");

        press(&mut rt, "command-open");
        assert!(rt.state.command_open);
        assert!(rt.find("command-dialog").is_some());
        assert!(rt.find("cmd-0").is_some(), "first palette row rendered");

        press(&mut rt, "cmd-0");
        assert!(!rt.state.command_open, "row action closes the palette");
        assert_eq!(rt.state.selected, 0, "Ir a Inicio selects Inicio");
    }

    #[test]
    fn palette_carousel_action_advances_hero_slide() {
        let mut rt = Runtime::new(
            State {
                selected: 2,
                command_open: true,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.state.command_query.replace_text("siguiente destacado");
        rt.frame(0.0);
        assert!(rt.find("cmd-0").is_some(), "carousel action row rendered");
        press(&mut rt, "cmd-0");
        assert_eq!(rt.state.hero_slide, 1);
        assert_eq!(rt.state.selected, 0);
        assert!(!rt.state.command_open);
    }

    #[test]
    fn palette_clears_recent_history() {
        let mut rt = Runtime::new(
            State {
                command_open: true,
                recent: vec![3, 5],
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.state.command_query.replace_text("recientes");
        rt.frame(0.0);
        assert!(rt.find("cmd-0").is_some());
        press(&mut rt, "cmd-0");
        assert!(rt.state.recent.is_empty());
        assert!(!rt.state.command_open);
    }

    #[test]
    fn palette_toggles_reduce_motion() {
        let mut rt = Runtime::new(
            State {
                command_open: true,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.state.command_query.replace_text("reducir movimiento");
        rt.frame(0.0);
        assert!(rt.find("cmd-0").is_some());
        press(&mut rt, "cmd-0");
        assert!(rt.state.reduce_motion);
        assert!(!rt.state.command_open);
    }

    #[test]
    fn opening_a_product_records_it_in_recent() {
        let mut state = State::default();
        state.open_product(3);
        assert_eq!(state.product_view.as_ref().map(|v| v.idx), Some(3));
        assert_eq!(state.recent.first().copied(), Some(3));
        state.product_view = None;
        state.open_product(3);
        assert_eq!(state.recent.len(), 1, "no duplicate entries");

        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("recent-section").is_some(), "recent section renders");
    }

    #[test]
    fn clearing_session_data_resets_recent_chat_and_notices() {
        let mut rt = Runtime::new(
            State {
                selected: 4,
                cart: vec![shop::CartItem {
                    product_idx: 0,
                    qty: 1,
                    choices: Vec::new(),
                    unit_price: catalog::products()[0].price,
                }],
                favorites: vec![1, 2],
                orders: vec![shop::PlacedOrder {
                    number: "LM-0001".to_string(),
                    items: Vec::new(),
                    fulfillment: shop::Fulfillment::Pickup,
                    payment: shop::Payment::Cash,
                    address: String::new(),
                    payment_note: String::new(),
                    subtotal: 0,
                    fee: 0,
                    total: 0,
                }],
                recent: vec![3, 4],
                chat_messages: vec![chat::ChatMessage {
                    from_me: true,
                    text: "Hola".to_string(),
                }],
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        press(&mut rt, "settings-clear-session");
        assert!(rt.state.cart.is_empty());
        assert!(rt.state.favorites.is_empty());
        assert!(rt.state.orders.is_empty());
        assert!(rt.state.recent.is_empty());
        assert!(rt.state.chat_messages.is_empty());
    }

    #[test]
    fn hero_compacts_while_chat_panel_is_open() {
        let mut open = Runtime::new(
            State {
                active_order: Some(ActiveOrder),
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        open.frame(0.0);
        assert!(open.find("hero-photo").is_none(), "photo pane hidden with chat");
        assert!(open.find("hero-cta").is_some(), "CTA stays visible");
        assert!(open.find("hero-next").is_some(), "carousel arrows stay visible");

        let mut plain = Runtime::new(State::default(), view::view, (1280.0, 800.0), env_dark());
        plain.frame(0.0);
        assert!(plain.find("hero-photo").is_some(), "photo pane shown normally");
    }

    #[test]
    fn settings_reset_preferences_restores_defaults() {
        let mut rt = Runtime::new(
            State {
                selected: 4,
                theme_style: theme::ThemeStyle::Color,
                appearance: theme::Appearance::Dark,
                reduce_motion: true,
                zone: 2,
                sort: 1,
                favorites: vec![4],
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("settings-reset-prefs").is_some());
        press(&mut rt, "settings-reset-prefs");
        assert_eq!(rt.state.theme_style, theme::ThemeStyle::Mono);
        assert_eq!(rt.state.appearance, theme::Appearance::System);
        assert!(!rt.state.reduce_motion);
        assert_eq!(rt.state.zone, 0);
        assert_eq!(rt.state.sort, 0);
        assert!(rt.state.favorites.is_empty());
    }

    #[test]
    fn settings_reset_theme_restores_defaults() {
        let mut rt = Runtime::new(
            State {
                selected: 4,
                theme_style: theme::ThemeStyle::Color,
                appearance: theme::Appearance::Dark,
                reduce_motion: true,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("settings-reset-theme").is_some());
        press(&mut rt, "settings-reset-theme");
        assert_eq!(rt.state.theme_style, theme::ThemeStyle::Mono);
        assert_eq!(rt.state.appearance, theme::Appearance::System);
        assert!(!rt.state.reduce_motion);
    }

    #[test]
    fn settings_reduce_motion_toggle_sets_state() {
        let mut rt = Runtime::new(
            State {
                selected: 4,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("settings-motion-reduced").is_some());
        assert!(!rt.state.reduce_motion);
        press(&mut rt, "settings-motion-reduced");
        assert!(rt.state.reduce_motion);
        press(&mut rt, "settings-motion-system");
        assert!(!rt.state.reduce_motion);
    }

    #[test]
    fn settings_panel_has_theme_and_appearance_pills() {
        let mut rt = Runtime::new(
            State {
                selected: 4,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("settings-scroll").is_some());
        assert!(rt.find("theme-mono").is_some());
        assert!(rt.find("appearance-dark").is_some());
        assert_eq!(rt.state.theme_style, theme::ThemeStyle::Mono);
        assert_eq!(rt.state.appearance, theme::Appearance::System);

        press(&mut rt, "theme-color");
        assert_eq!(rt.state.theme_style, theme::ThemeStyle::Color);
        press(&mut rt, "appearance-dark");
        assert_eq!(rt.state.appearance, theme::Appearance::Dark);
        press(&mut rt, "theme-mono");
        assert_eq!(rt.state.theme_style, theme::ThemeStyle::Mono);
        press(&mut rt, "appearance-light");
        assert_eq!(rt.state.appearance, theme::Appearance::Light);
    }

    #[test]
    fn extra_color_themes_render_cycle_and_persist() {
        let mut rt = Runtime::new(
            State {
                selected: 4,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        for key in ["theme-emerald", "theme-sunset", "theme-violet"] {
            assert!(rt.find(key).is_some(), "{key} swatch rendered");
        }
        press(&mut rt, "theme-emerald");
        assert_eq!(rt.state.theme_style, theme::ThemeStyle::Emerald);
        press(&mut rt, "theme-sunset");
        assert_eq!(rt.state.theme_style, theme::ThemeStyle::Sunset);
        press(&mut rt, "theme-violet");
        assert_eq!(rt.state.theme_style, theme::ThemeStyle::Violet);
        assert_eq!(theme::ThemeStyle::Mono.next(), theme::ThemeStyle::Color);
        assert_eq!(theme::ThemeStyle::Color.next(), theme::ThemeStyle::Emerald);
        assert_eq!(theme::ThemeStyle::Emerald.next(), theme::ThemeStyle::Sunset);
        assert_eq!(theme::ThemeStyle::Sunset.next(), theme::ThemeStyle::Violet);
        assert_eq!(theme::ThemeStyle::Violet.next(), theme::ThemeStyle::Mono);

        let encoded = persistence::encode(&rt.state);
        assert!(encoded.contains("theme_style=violet"));
        let mut loaded = State::default();
        persistence::apply_text(&mut loaded, &encoded);
        assert_eq!(loaded.theme_style, theme::ThemeStyle::Violet);
        for (alias, expected) in [
            ("theme_style=emerald", theme::ThemeStyle::Emerald),
            ("theme_style=atardecer", theme::ThemeStyle::Sunset),
            ("theme_style=esmeralda", theme::ThemeStyle::Emerald),
            ("theme_style=color", theme::ThemeStyle::Color),
        ] {
            let mut state = State::default();
            persistence::apply_text(&mut state, alias);
            assert_eq!(state.theme_style, expected, "{alias}");
        }
    }

    #[test]
    fn negocio_role_renders_merchant_panel() {
        let mut rt = Runtime::new(
            State {
                role: Role::Negocio,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("negocio-scroll").is_some());
        assert!(rt.find("biz-pick-0").is_some(), "business picker rendered");
        assert_eq!(rt.state.negocio_business, 0);

        press(&mut rt, "biz-pick-1");
        assert_eq!(rt.state.negocio_business, 1);
    }

    #[test]
    fn courier_admin_role_renders_monitoring_panel() {
        let rt_state = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        let mut rt = Runtime::new(rt_state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("agency-scroll").is_some());
        assert!(rt.find("agency-empty").is_some(), "no seeded fake couriers");
        assert!(rt.find("agency-map").is_none(), "map waits for a roster");

        press(&mut rt, "nav-1");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-roster-empty").is_some());

        press(&mut rt, "nav-2");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("courier-scroll").is_some());
        assert!(rt.find("courier-kpis").is_some());
        assert!(rt.find("deliveries-section").is_some());
    }

    #[test]
    fn merchant_creates_edits_hides_and_deletes_local_products() {
        let mut rt = Runtime::new(
            State {
                role: Role::Negocio,
                selected: 2,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("merchant-catalog-scroll").is_some());
        assert!(rt.find("mcatalog-grid").is_some(), "bundled catalog kept");

        press(&mut rt, "merchant-add-product-page");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.merchant.draft.is_some());
        press(&mut rt, "merchant-product-save");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.merchant.draft.is_some());
        assert!(rt.state.merchant.draft.as_ref().unwrap().error.is_some());
        assert!(rt.find("merchant-product-error").is_some());

        if let Some(draft) = rt.state.merchant.draft.as_mut() {
            draft.name.replace_text("Casado local");
            draft.price.replace_text("4500");
            draft.category.replace_text("Casados");
            draft.description.replace_text("Porción de la casa");
        }
        press(&mut rt, "merchant-product-save");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.merchant.draft.is_none());
        assert_eq!(rt.state.merchant.products.len(), 1);
        assert_eq!(rt.state.merchant.products[0].price, 4500);
        assert!(rt.find("merchant-local-product-1").is_some());

        rt.set_wheel_glide(false);
        rt.wheel(640.0, 400.0, -900.0);
        for _ in 0..4 {
            rt.frame(1.0 / 60.0);
        }
        press(&mut rt, "merchant-edit-1");
        rt.frame(1.0 / 60.0);
        if let Some(draft) = rt.state.merchant.draft.as_mut() {
            draft.price.replace_text("5000");
        }
        press(&mut rt, "merchant-product-save");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.merchant.products[0].price, 5000);

        press(&mut rt, "merchant-toggle-1");
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.merchant.products[0].available);

        press(&mut rt, "merchant-delete-1");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.merchant.products.is_empty());
    }

    #[test]
    fn merchant_setup_owns_business_and_client_buys_local_product() {
        let mut state = State {
            role: Role::Negocio,
            account: Some(auth::Session {
                email: "duena@lumon.cr".to_string(),
                role: Role::Negocio,
            }),
            ..State::default()
        };
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("business-setup").is_some(), "Negocio owns a business first");
        assert!(rt.find("negocio-scroll").is_none());

        rt.state
            .merchant
            .business_draft
            .name
            .replace_text("Panadería La Marina");
        rt.state
            .merchant
            .business_draft
            .category
            .replace_text("Panadería");
        rt.state
            .merchant
            .business_draft
            .address
            .replace_text("Avenida 2, Limón centro");
        rt.state
            .merchant
            .business_draft
            .lat
            .replace_text("9.987654");
        rt.state
            .merchant
            .business_draft
            .lng
            .replace_text("-83.041234");
        press(&mut rt, "business-create");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("business-setup").is_none());
        assert!(rt.find("negocio-scroll").is_some());
        assert_eq!(rt.state.merchant.local_businesses.len(), 1);
        let local_biz = merchant::owned_business_index(&rt.state).expect("owned business");
        assert_eq!(local_biz, catalog::SNAPSHOT_BUSINESSES.len());
        assert_eq!(
            catalog::businesses().len(),
            catalog::SNAPSHOT_BUSINESSES.len() + 1
        );
        assert_eq!(
            catalog::businesses()[local_biz].name,
            "Panadería La Marina"
        );
        assert_eq!(catalog::businesses()[local_biz].rating_count, 0);

        press(&mut rt, "nav-2");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("merchant-catalog-scroll").is_some());
        press(&mut rt, "merchant-add-product-page");
        rt.frame(1.0 / 60.0);
        if let Some(draft) = rt.state.merchant.draft.as_mut() {
            draft.name.replace_text("Pan artesanal");
            draft.price.replace_text("2500");
            draft.category.replace_text("Panadería");
        }
        press(&mut rt, "merchant-product-save");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.merchant.products.len(), 1);

        let local_idx = catalog::SNAPSHOT_PRODUCTS.len();
        assert_eq!(catalog::products().len(), local_idx + 1);
        assert_eq!(catalog::products()[local_idx].name, "Pan artesanal");
        assert_eq!(
            catalog::products()[local_idx].business,
            "Panadería La Marina"
        );
        assert!(index::search_products("pan artesanal").contains(&local_idx));
        assert!(index::business_products(local_biz).contains(&local_idx));
        assert_eq!(catalog::products()[local_idx].price, 2500);

        // Client sees the same runtime catalog index and can add it to cart.
        let mut client = rt.state;
        client.role = Role::Cliente;
        client.account = Some(auth::Session {
            email: "cliente@lumon.cr".to_string(),
            role: Role::Cliente,
        });
        client.product_view = Some(ProductView::new(local_idx));
        let mut crt = Runtime::new(client, view::view, (1280.0, 800.0), env_dark());
        crt.frame(0.0);
        assert!(crt.find("product-dialog").is_some());
        press(&mut crt, "add-to-cart");
        crt.frame(1.0 / 60.0);
        assert_eq!(crt.state.cart.len(), 1);
        assert_eq!(crt.state.cart[0].product_idx, local_idx);
        assert_eq!(crt.state.cart[0].unit_price, 2500);
        assert_eq!(
            catalog::products()[crt.state.cart[0].product_idx].name,
            "Pan artesanal"
        );
    }

    #[test]
    fn cloud_auth_dialog_offers_google_apple_and_passkey() {
        let mut cloud = cloud::CloudState::default();
        cloud.enabled = true;
        cloud.providers_loaded = true;
        cloud.providers = cloud::Providers {
            apple: true,
            google: true,
            passkey: true,
            passkey_rp: "lumon.sh".to_string(),
        };
        let mut rt = Runtime::new(
            State {
                auth: auth::AuthState {
                    open: true,
                    screen: auth::Screen::SignIn,
                    ..auth::AuthState::default()
                },
                cloud,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("auth-google").is_some());
        assert!(rt.find("auth-apple").is_some());
        assert!(rt.find("auth-passkey").is_some());
        press(&mut rt, "auth-passkey");
        rt.frame(1.0 / 60.0);
        assert!(
            rt.state.cloud.desktop_attempt.is_some(),
            "passkey starts a browser handoff attempt"
        );
        assert!(
            rt.state.auth.notice.as_deref().is_some_and(|n| n.contains("Passkey")),
            "passkey opens the browser sign-in page"
        );
        rt.state.cloud.busy = false;
        press(&mut rt, "auth-apple");
        rt.frame(1.0 / 60.0);
        assert!(
            rt.state.cloud.desktop_attempt.is_some(),
            "apple starts a browser handoff attempt"
        );
        assert!(
            rt.state.auth.notice.as_deref().is_some_and(|n| n.contains("Apple")),
            "apple opens the public site sign-in"
        );
        press(&mut rt, "auth-go-register");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("auth-name").is_some());
        assert!(rt.find("auth-terms").is_some());
        assert!(rt.find("auth-age").is_some());
    }

    #[test]
    fn agency_binding_scopes_fleet_to_the_signed_in_admin() {
        let mut state = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        agency::load_sample(&mut state);
        state.agency.owner = Some("ana@lumon.cr".to_string());
        assert_eq!(state.agency.couriers.len(), 4);
        agency::bind_owner(&mut state, "ana@lumon.cr");
        assert_eq!(state.agency.couriers.len(), 4, "same owner keeps agency");
        agency::bind_owner(&mut state, "otro@lumon.cr");
        assert_eq!(state.agency.owner.as_deref(), Some("otro@lumon.cr"));
        assert!(state.agency.couriers.is_empty(), "other agency starts clean");
        assert!(!state.agency.sample);
    }

    #[test]
    fn negocio_nav_sections_are_wired() {
        let mut rt = Runtime::new(
            State {
                role: Role::Negocio,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        press(&mut rt, "nav-1");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("negocio-orders-scroll").is_some());
        press(&mut rt, "nav-2");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("merchant-catalog-scroll").is_some());
        press(&mut rt, "nav-1");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("negocio-orders-scroll").is_some());
        press(&mut rt, "nav-2");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("merchant-catalog-scroll").is_some());
        press(&mut rt, "nav-3");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("merchant-promos-scroll").is_some());
        press(&mut rt, "nav-4");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("negocio-customers-scroll").is_some());
        press(&mut rt, "nav-5");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("merchant-hours-scroll").is_some());
        press(&mut rt, "nav-6");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("merchant-locations-scroll").is_some());
        press(&mut rt, "nav-7");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("merchant-team-scroll").is_some());
        press(&mut rt, "nav-8");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("merchant-analytics-scroll").is_some());
        press(&mut rt, "nav-9");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("settings-scroll").is_some());
    }

    #[test]
    fn merchant_operations_promos_hours_team_orders_and_persistence() {
        let mut state = State::default();
        merchant::ensure_hours(&mut state, 0);
        merchant::toggle_day(&mut state, 0, 0);
        merchant::open_hours_edit(&mut state, 0, 0);
        if let Some(draft) = state.merchant.hours_draft.as_mut() {
            draft.from.replace_text("08:30");
            draft.to.replace_text("20:00");
        }
        merchant::save_hours_edit(&mut state);
        assert_eq!(merchant::hours_for(&state, 0)[0].from, "08:30");

        merchant::open_new_promo(&mut state, 0);
        if let Some(draft) = state.merchant.promo_draft.as_mut() {
            draft.code.replace_text("barrio10");
            draft.value.replace_text("10");
            draft.min_order.replace_text("5000");
        }
        merchant::save_promo(&mut state);
        assert_eq!(state.merchant.promotions.len(), 1);
        assert_eq!(state.merchant.promotions[0].code, "BARRIO10");
        merchant::toggle_promo(&mut state, 1);
        assert!(!state.merchant.promotions[0].active);

        merchant::open_team_form(&mut state);
        if let Some(draft) = state.merchant.team_draft.as_mut() {
            draft.name.replace_text("María Fernández");
            draft.role = merchant::TeamRole::Manager;
        }
        merchant::save_team_member(&mut state, 0);
        assert_eq!(state.merchant.team.len(), 1);
        assert_eq!(state.merchant.team[0].role, merchant::TeamRole::Manager);

        merchant::advance_order_stage(&mut state, "LM-0001");
        merchant::advance_order_stage(&mut state, "LM-0001");
        assert_eq!(merchant::order_stage(&state, "LM-0001"), 2);

        let encoded = persistence::encode(&state);
        let mut loaded = State::default();
        persistence::apply_text(&mut loaded, &encoded);
        assert_eq!(loaded.merchant.promotions.len(), 1);
        assert!(!loaded.merchant.promotions[0].active);
        assert_eq!(loaded.merchant.hours.len(), 7);
        assert_eq!(loaded.merchant.team.len(), 1);
        assert_eq!(merchant::order_stage(&loaded, "LM-0001"), 2);
    }

    #[test]
    fn merchant_categories_stock_and_featured_round_trip() {
        let mut state = State::default();
        merchant::open_new_category(&mut state, 0);
        if let Some(draft) = state.merchant.category_draft.as_mut() {
            draft.name.replace_text("Casados");
        }
        merchant::save_category(&mut state);
        assert_eq!(state.merchant.categories.len(), 1);

        merchant::open_new(&mut state, 0);
        if let Some(draft) = state.merchant.draft.as_mut() {
            draft.name.replace_text("Casado de la casa");
            draft.price.replace_text("4500");
            draft.category.replace_text("Casados");
            draft.sku.replace_text("CAS-01");
            draft.track_stock = true;
            draft.stock.replace_text("0");
            draft.featured = true;
        }
        merchant::save(&mut state);
        assert_eq!(state.merchant.products[0].sku, "CAS-01");
        assert!(state.merchant.products[0].track_stock);
        assert!(state.merchant.products[0].featured);
        let base = catalog::SNAPSHOT_PRODUCTS.len();
        assert_eq!(catalog::products().len(), base, "sold-out local product hidden from Client catalog");
        if let Some(draft) = state.merchant.draft.as_mut() {
            let _ = draft;
        }
        merchant::open_edit(&mut state, 1);
        if let Some(draft) = state.merchant.draft.as_mut() {
            draft.stock.replace_text("4");
        }
        merchant::save(&mut state);
        assert_eq!(catalog::products().len(), base + 1, "stocked product published");

        if let Some(cat) = state.merchant.categories.get_mut(0) {
            cat.name = "Casados".to_string();
        }
        merchant::open_edit_category(&mut state, 1);
        if let Some(draft) = state.merchant.category_draft.as_mut() {
            draft.name.replace_text("Platos fuertes");
        }
        merchant::save_category(&mut state);
        assert_eq!(state.merchant.products[0].category, "Platos fuertes");

        let encoded = persistence::encode(&state);
        let mut loaded = State::default();
        persistence::apply_text(&mut loaded, &encoded);
        assert_eq!(loaded.merchant.products[0].sku, "CAS-01");
        assert_eq!(loaded.merchant.products[0].stock, 4);
        assert!(loaded.merchant.products[0].featured);
        assert_eq!(loaded.merchant.categories[0].name, "Platos fuertes");

        merchant::delete_category(&mut state, 1);
        assert_eq!(state.merchant.products[0].category, "Varios");
    }

    #[test]
    fn local_business_uses_real_coordinates_and_remote_image_urls() {
        let mut state = State::default();
        state.merchant.local_businesses.push(merchant::LocalBusiness {
            id: 1,
            owner_email: "duena@lumon.cr".to_string(),
            cloud_id: Some("biz_demo".to_string()),
            name: "Soda Real".to_string(),
            category: "Restaurantes".to_string(),
            address: "Calle 1, Limón".to_string(),
            prep_minutes: 20,
            paused: false,
            rating_avg: 4.7,
            rating_count: 12,
            lat: 9.987_654,
            lng: -83.041_234,
            image_url: "https://api.pymeshub.lat/files/cover".to_string(),
        });
        state.merchant.products.push(merchant::MerchantProduct {
            id: 1,
            business_idx: catalog::SNAPSHOT_BUSINESSES.len(),
            name: "Casado".to_string(),
            description: String::new(),
            category: "Casados".to_string(),
            price: 3500,
            available: true,
            sku: String::new(),
            track_stock: false,
            stock: 0,
            featured: false,
            image_url: "https://api.pymeshub.lat/files/product".to_string(),
        });
        merchant::sync_catalog(&state);
        let biz_idx = catalog::SNAPSHOT_BUSINESSES.len();
        let product_idx = catalog::SNAPSHOT_PRODUCTS.len();
        let business = &catalog::businesses()[biz_idx];
        assert!((business.lat - 9.987_654).abs() < 0.000_01);
        assert!((business.lng + 83.041_234).abs() < 0.000_01);
        assert_eq!(business.rating_count, 12);
        assert_eq!(
            catalog::business_image_url(biz_idx).as_deref(),
            Some("https://api.pymeshub.lat/files/cover")
        );
        assert_eq!(
            catalog::product_image_url(product_idx).as_deref(),
            Some("https://api.pymeshub.lat/files/product")
        );
        state.role = Role::Negocio;
        state.account = Some(auth::Session {
            email: "duena@lumon.cr".to_string(),
            role: Role::Negocio,
        });
        let (lat, lng) = location::map_focus(&state);
        assert!((lat - 9.987_654).abs() < 0.000_01);
        assert!((lng + 83.041_234).abs() < 0.000_01);
    }

    #[test]
    fn merchant_can_click_and_drag_the_map_to_pick_location() {
        let mut rt = Runtime::new(
            State {
                role: Role::Negocio,
                account: Some(auth::Session {
                    email: "duena@lumon.cr".to_string(),
                    role: Role::Negocio,
                }),
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        let (mx, my) = rt.find("osm-map").expect("map rendered");
        rt.pointer_down(mx, my);
        rt.pointer_up(mx, my);
        for _ in 0..2 {
            rt.frame(1.0 / 60.0);
        }
        let lat: f32 = rt.state.merchant.business_draft.lat.text.parse().expect("lat picked");
        let lng: f32 = rt.state.merchant.business_draft.lng.text.parse().expect("lng picked");
        assert!((-90.0..=90.0).contains(&lat));
        assert!((-180.0..=180.0).contains(&lng));
        let picked = (lat, lng);

        let before_drag = rt.state.merchant.map_center;
        rt.pointer_down(mx, my);
        rt.pointer_move(mx + 50.0, my + 10.0);
        rt.frame(1.0 / 60.0);
        let live_center = rt.state.merchant.map_center;
        assert!(
            live_center.is_some() && live_center != before_drag,
            "map pans live while dragging"
        );
        rt.pointer_up(mx + 50.0, my + 10.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(
            rt.state.merchant.map_center, live_center,
            "releasing keeps the panned center without snapping back"
        );
        let lat_after: f32 = rt.state.merchant.business_draft.lat.text.parse().unwrap();
        let lng_after: f32 = rt.state.merchant.business_draft.lng.text.parse().unwrap();
        assert_eq!((lat_after, lng_after), picked, "dragging does not overwrite the picked point");
        assert!(rt.find("map-zoom-in").is_some());
        assert!(rt.find("map-zoom-out").is_some());

        let zoom_before = rt.state.merchant.map_zoom;
        rt.wheel_event(rune::WheelEvent::new(0.0, 20.0).at(mx, my));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.merchant.map_zoom, zoom_before, "plain wheel does not zoom");
        rt.wheel_event(
            rune::WheelEvent::new(0.0, -40.0)
                .at(mx, my)
                .mods(rune::Mods::CTRL),
        );
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.merchant.map_zoom, (zoom_before + 1).min(18));
        rt.wheel_event(
            rune::WheelEvent::new(0.0, 40.0)
                .at(mx, my)
                .mods(rune::Mods::CTRL),
        );
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.merchant.map_zoom, zoom_before);
    }

    #[test]
    fn agency_sample_roster_refreshes_every_five_minutes() {
        let mut state = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        assert!(state.agency.couriers.is_empty());
        agency::load_sample(&mut state);
        assert_eq!(state.agency.couriers.len(), 4);
        assert!(state.agency.sample);
        let m = agency::metrics(&state);
        assert_eq!(m.total, 4);
        assert_eq!(m.active, 3, "one courier is off shift");
        assert_eq!(m.busy, 2);
        assert_eq!(m.accepted, 62);
        assert_eq!(m.denied, 10);
        assert_eq!(m.pending, 6);
        let rate = m.acceptance_rate().expect("decided offers");
        assert!((rate - 62.0 / 72.0).abs() < 0.001);

        let mut tx = rune::Tx::default();
        assert!(agency::advance(&mut state, 0.0, &mut tx));
        assert_eq!(state.agency.last_refresh, Some(0.0));
        assert!(state.agency.couriers[0].last_fix.is_some());
        let first_pos = (state.agency.couriers[0].lat, state.agency.couriers[0].lng);

        assert!(!agency::advance(&mut state, 299.0, &mut tx));
        assert!(agency::advance(&mut state, 300.0, &mut tx));
        assert_eq!(state.agency.last_refresh, Some(300.0));
        let second_pos = (state.agency.couriers[0].lat, state.agency.couriers[0].lng);
        assert_ne!(first_pos, second_pos, "active courier moved on refresh");
    }

    #[test]
    fn agency_add_courier_validates_and_computes_metrics() {
        let mut state = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        agency::open_add(&mut state);
        agency::add_courier(&mut state);
        assert!(state.agency.couriers.is_empty());
        assert!(state.agency.add.error.is_some());

        state.agency.add.name.replace_text("Sofía Méndez");
        state.agency.add.zone = 1;
        agency::add_courier(&mut state);
        assert_eq!(state.agency.couriers.len(), 1);
        assert!(!state.agency.add_open);
        let c = &state.agency.couriers[0];
        assert_eq!(c.zone_idx, 1);
        assert_eq!(c.presence, agency::Presence::Available);
        assert_eq!(agency::acceptance_rate(c), None, "no decided offers yet");
        assert_eq!(agency::metrics(&state).acceptance_rate(), None);

        let id = c.id;
        agency::set_presence(&mut state, id, agency::Presence::Busy);
        agency::record_offer_accepted(&mut state, id);
        agency::record_offer_denied(&mut state, id);
        agency::record_delivery(&mut state, id);
        let c = &state.agency.couriers[0];
        assert_eq!(c.presence, agency::Presence::Busy);
        assert_eq!(c.offers_accepted, 1);
        assert_eq!(c.offers_denied, 1);
        assert_eq!(c.deliveries_completed, 1);
        assert_eq!(agency::acceptance_rate(c), Some(0.5));

        // Adding a real courier to the labelled sample roster replaces the
        // demo fleet instead of mixing it with real agency data.
        agency::load_sample(&mut state);
        agency::open_add(&mut state);
        state.agency.add.name.replace_text("Courier real");
        agency::add_courier(&mut state);
        assert_eq!(state.agency.couriers.len(), 1);
        assert!(!state.agency.sample);
        assert_eq!(state.agency.name, "Mi agencia");
        assert_eq!(state.agency.couriers[0].name, "Courier real");
    }

    #[test]
    fn courier_admin_sample_scene_renders_map_and_roster() {
        let mut rt = Runtime::new(
            State {
                role: Role::CourierAdmin,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        press(&mut rt, "agency-load-sample");
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-kpis").is_some());
        assert!(rt.find("agency-map").is_some());
        assert!(rt.find("agency-pin-1").is_some());
        assert!(rt.find("agency-refresh").is_some());
        assert!(rt.find("agency-detail-1").is_some());

        press(&mut rt, "nav-1");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-roster-list").is_some());
        assert!(rt.find("agency-courier-1").is_some());

        press(&mut rt, "agency-add-courier");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-add-form").is_some());
    }

    #[test]
    fn sort_pills_change_product_sort() {
        let mut rt = Runtime::new(State::default(), view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert_eq!(rt.state.sort, 0);
        scroll_home(&mut rt, -140.0);
        press(&mut rt, "sort-1");
        assert_eq!(rt.state.sort, 1, "price ascending");
        press(&mut rt, "sort-2");
        assert_eq!(rt.state.sort, 2, "price descending");
        press(&mut rt, "sort-0");
        assert_eq!(rt.state.sort, 0, "relevance");
    }

    #[test]
    fn favorite_heart_toggles_product_favorite() {
        let mut rt = Runtime::new(State::default(), view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(!rt.state.favorites.contains(&0));
        assert!(rt.find("fav-0").is_some(), "favorite heart rendered");
        scroll_home(&mut rt, -140.0);

        press(&mut rt, "fav-0");
        assert!(rt.state.favorites.contains(&0));
        assert!(
            rt.state.product_view.is_none(),
            "heart press must not open the product modal"
        );
        assert!(rt.find("toast-0").is_some(), "favorite toast rendered");
        assert_eq!(rt.state.notifications.len(), 1, "favorite notice pushed");
        assert_eq!(
            rt.state.notifications[0].title,
            "Guardado en favoritos"
        );

        press(&mut rt, "fav-0");
        assert!(!rt.state.favorites.contains(&0));
        assert_eq!(rt.state.notifications.len(), 1, "removal does not notify");
    }

    #[test]
    fn favorites_empty_state_opens_explorar() {
        let mut rt = Runtime::new(
            State {
                selected: 3,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("favorites-empty-action").is_some());
        press(&mut rt, "favorites-empty-action");
        assert_eq!(rt.state.selected, 1);
    }

    #[test]
    fn favorites_panel_clears_all_favorites() {
        let mut rt = Runtime::new(
            State {
                selected: 3,
                favorites: vec![3, 5],
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("favorites-clear").is_some());
        press(&mut rt, "favorites-clear");
        assert!(rt.state.favorites.is_empty());
    }

    #[test]
    fn toasts_view_renders_state_toasts() {
        let state = State {
            toasts: vec![toasts::Toast {
                text: "Guardado en favoritos".to_string(),
                kind: toasts::ToastKind::Success,
                created: std::time::Instant::now(),
            }],
            ..State::default()
        };
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("toasts").is_some());
        assert!(rt.find("toast-0").is_some());
    }

    #[test]
    fn favorites_scene_lists_saved_products() {
        let mut state = State::default();
        apply_scene("favorites", &mut state);
        assert_eq!(state.selected, 3);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("favorites-scroll").is_some());
        assert!(rt.find("favorites-grid").is_some());

        // Favoritos lives at nav slot 3 after Explorar joined at slot 1.
        press(&mut rt, "nav-1");
        assert_eq!(rt.state.selected, 1);
        press(&mut rt, "nav-3");
        assert_eq!(rt.state.selected, 3);
        assert!(rt.find("favorites-scroll").is_some());
    }

    #[test]
    fn explore_scene_renders_catalog_browser() {
        let mut state = State::default();
        apply_scene("explore", &mut state);
        assert_eq!(state.selected, 1);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("explore-scroll").is_some());
        assert!(rt.find("explore-filters").is_some());
        assert!(rt.find("explore-product-0").is_some());

        press(&mut rt, "explore-cat-1");
        assert_eq!(rt.state.category, 1, "category pill filters the catalog");
        assert!(rt.find("explore-grid").is_some(), "filtered grid renders");
        press(&mut rt, "explore-cat-all");
        assert_eq!(rt.state.category, 0, "Todas restores the full catalog");
        press(&mut rt, "explore-product-0");
        assert!(rt.state.product_view.is_some(), "product row opens the product window");
    }

    #[test]
    fn onboarding_scene_opens_and_start_closes() {
        let mut state = State::default();
        apply_scene("onboarding", &mut state);
        assert!(state.onboarding);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("onboarding-dialog").is_some());

        press(&mut rt, "onboarding-start");
        assert!(!rt.state.onboarding);
        assert!(rt.find("onboarding-dialog").is_none());
        assert_eq!(rt.state.selected, 1, "start opens Explorar");
    }

    #[test]
    fn notifications_bell_toggles_panel_and_rows_render() {
        let mut rt = Runtime::new(State::default(), view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(!rt.state.notifications_open);
        assert!(rt.find("notif-panel").is_none());

        press(&mut rt, "notif-bell");
        assert!(rt.state.notifications_open);
        assert!(rt.find("notif-panel").is_some());
        assert!(rt.find("notif-empty").is_some(), "honest empty state");
        press(&mut rt, "notif-bell");
        assert!(!rt.state.notifications_open);
        assert!(rt.find("notif-panel").is_none());

        let mut state = State::default();
        apply_scene("notifications", &mut state);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("notif-panel").is_some());
        assert!(rt.find("notif-3").is_some());
        assert!(rt.find("notif-2").is_some());
        assert!(rt.find("notif-1").is_some());
        assert!(rt.find("notif-badge").is_some(), "unread count on the bell");
    }

    #[test]
    fn notification_row_marks_read_and_navigates() {
        let mut rt = Runtime::new(
            State {
                notifications_open: true,
                notifications: vec![notifications::Notice {
                    id: 7,
                    title: "Pedido confirmado".to_string(),
                    detail: "LM-0001".to_string(),
                    kind: notifications::NoticeKind::Order,
                    read: false,
                }],
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        press(&mut rt, "notif-7");
        assert!(rt.state.notifications[0].read);
        assert!(!rt.state.notifications_open);
        assert_eq!(rt.state.selected, 2, "order notice opens Pedidos");
    }

    #[test]
    fn tracking_modal_opens_when_order_tracking_is_set() {
        let mut state = State::default();
        apply_scene("tracking", &mut state);
        assert!(state.order_tracking.is_some());
        assert_eq!(state.orders.len(), 1);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("tracking-dialog").is_some());
        assert!(rt.find("tracking-title").is_some());
        assert!(rt.find("tracking-steps").is_some());

        press(&mut rt, "tracking-close");
        assert!(rt.state.order_tracking.is_none());
        assert!(rt.find("tracking-dialog").is_none());
    }

    #[test]
    fn chat_send_adds_a_message() {
        let mut draft = TextEdit::default();
        draft.replace_text("Ya voy en camino");
        let state = State {
            active_order: Some(ActiveOrder),
            draft,
            ..State::default()
        };
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("chat-send").is_some());

        press(&mut rt, "chat-send");
        assert_eq!(rt.state.chat_messages.len(), 1);
        assert!(rt.state.chat_messages[0].from_me);
        assert_eq!(rt.state.chat_messages[0].text, "Ya voy en camino");
        assert!(rt.state.draft.text.is_empty(), "draft clears after sending");
        assert!(rt.find("chat-bubble-0").is_some());
    }

    #[test]
    fn home_renders_deals_picks_section() {
        let mut rt = Runtime::new(State::default(), view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("picks-section").is_some());
        assert!(rt.find("picks-row").is_some());
    }

    #[test]
    fn palette_navigation_uses_new_cliente_indices() {
        let mut rt = Runtime::new(State::default(), view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        press(&mut rt, "command-open");
        press(&mut rt, "cmd-4");
        assert_eq!(rt.state.selected, 4, "Ir a Ajustes");
        assert!(rt.find("settings-scroll").is_some());

        press(&mut rt, "command-open");
        press(&mut rt, "cmd-3");
        assert_eq!(rt.state.selected, 3, "Ir a Favoritos");
        assert!(rt.find("favorites-scroll").is_some());

        press(&mut rt, "command-open");
        press(&mut rt, "cmd-2");
        assert_eq!(rt.state.selected, 2, "Ir a Pedidos");
        assert!(rt.find("orders-scroll").is_some());

        press(&mut rt, "command-open");
        press(&mut rt, "cmd-1");
        assert_eq!(rt.state.selected, 1, "Ir a Explorar");
        assert!(rt.find("explore-scroll").is_some());
    }

    #[test]
    fn persistence_encode_reflects_theme_and_appearance() {
        let state = State {
            theme_style: theme::ThemeStyle::Color,
            appearance: theme::Appearance::Dark,
            ..State::default()
        };
        let encoded = persistence::encode(&state);
        assert!(encoded.contains("theme_style=color"));
        assert!(encoded.contains("appearance=dark"));
        assert!(encoded.contains("onboarding_seen=true"));
        assert!(!encoded.contains("first_run=1"));
    }

    #[test]
    fn persistence_encode_reflects_reduce_motion() {
        let state = State {
            reduce_motion: true,
            ..State::default()
        };
        assert!(persistence::encode(&state).contains("motion=reduced"));
        let state = State::default();
        assert!(persistence::encode(&state).contains("motion=system"));
    }

    #[test]
    fn done_step_copies_order_number() {
        let mut state = State::default();
        apply_scene("done", &mut state);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("done-copy").is_some());
        press(&mut rt, "done-copy");
        assert!(
            rt.state.toasts.iter().any(|t| t.text == "Número copiado"),
            "copy confirmation toast shown"
        );
    }

    #[test]
    fn cart_footer_clears_cart() {
        let mut state = State::default();
        apply_scene("cart", &mut state);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("cart-clear").is_some());
        press(&mut rt, "cart-clear");
        assert!(rt.state.cart.is_empty());
        assert!(rt.state.flow.is_some(), "cart step stays open in empty state");
    }

    #[test]
    fn hero_featured_card_opens_featured_product() {
        let mut rt = Runtime::new(State::default(), view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("hero-featured").is_some());
        press(&mut rt, "hero-featured");
        assert!(rt.state.product_view.is_some());
        assert!(rt.state.recent.contains(&rt.state.product_view.as_ref().unwrap().idx));
    }

    #[test]
    fn home_can_filter_to_favorites_only() {
        let mut rt = Runtime::new(
            State {
                favorites: vec![0],
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        scroll_home(&mut rt, -140.0);
        assert!(rt.find("products-fav-filter").is_some());
        press(&mut rt, "products-fav-filter");
        assert!(rt.state.only_favorites);
        rt.frame(0.0);
        assert!(rt.find("product-0").is_some(), "saved product stays visible");
        assert!(
            rt.find("product-1").is_none(),
            "unsaved product filtered out"
        );
    }

    #[test]
    fn palette_enables_favorites_only_filter() {
        let mut rt = Runtime::new(
            State {
                command_open: true,
                selected: 1,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.state.command_query.replace_text("solo favoritos");
        rt.frame(0.0);
        let mut activated = false;
        for i in 0..12 {
            if rt.find(&format!("cmd-{i}")).is_some() {
                press(&mut rt, &format!("cmd-{i}"));
                if rt.state.only_favorites {
                    activated = true;
                    break;
                }
                rt.state.command_open = true;
                rt.state.command_query.replace_text("solo favoritos");
                rt.frame(0.0);
            }
        }
        assert!(
            rt.state.only_favorites || activated,
            "favorites filter action reachable from palette"
        );
    }

    #[test]
    fn tracking_footer_copies_order_number() {
        let mut state = State::default();
        apply_scene("tracking", &mut state);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("tracking-copy").is_some());
        press(&mut rt, "tracking-copy");
        assert!(
            rt.state.toasts.iter().any(|t| t.text == "Número copiado"),
            "copy confirmation toast shown"
        );
    }

    #[test]
    fn explore_can_filter_to_favorites_only() {
        let mut rt = Runtime::new(
            State {
                selected: 1,
                favorites: vec![0],
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("explore-fav-filter").is_some());
        press(&mut rt, "explore-fav-filter");
        assert!(rt.state.only_favorites);
        rt.frame(0.0);
        assert!(rt.find("explore-product-0").is_some());
    }

    #[test]
    fn business_card_opens_storefront_and_back_returns_home() {
        let mut rt = Runtime::new(State::default(), view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("business-0").is_some());
        scroll_home(&mut rt, -700.0);
        press(&mut rt, "business-0");
        assert_eq!(rt.state.business_view, Some(0));
        assert!(rt.find("storefront-scroll").is_some());
        assert!(rt.find("storefront-product-0").is_some());
        press(&mut rt, "storefront-back");
        assert!(rt.state.business_view.is_none());
        assert!(rt.find("home-scroll").is_some());
    }

    #[test]
    fn chat_collapse_hides_panel_and_expand_restores_it() {
        let mut rt = Runtime::new(
            State {
                active_order: Some(ActiveOrder),
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("composer").is_some());
        assert!(rt.find("chat-collapse").is_some());
        press(&mut rt, "chat-collapse");
        assert!(rt.state.chat_collapsed);
        assert!(rt.find("chat-expand").is_some());
        assert!(rt.find("composer").is_none(), "chat panel hidden");
        rt.frame(0.0);
        assert!(rt.find("hero-photo").is_some(), "full hero returns");
        press(&mut rt, "chat-expand");
        assert!(!rt.state.chat_collapsed);
        assert!(rt.find("composer").is_some());
    }

    #[test]
    fn explore_price_filter_and_load_more() {
        let mut state = State::default();
        apply_scene("explore", &mut state);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert_eq!(rt.state.explore_limit, 24);
        assert!(rt.find("explore-more").is_some());
        press(&mut rt, "explore-more");
        assert_eq!(rt.state.explore_limit, 48, "load more increments page");
        press(&mut rt, "explore-price-2");
        assert_eq!(rt.state.explore_price, 2);
    }

    #[test]
    fn palette_records_and_reuses_recent_search() {
        let mut state = State::default();
        palette::record_search(&mut state, "pollo");
        assert_eq!(state.recent_searches.first().map(String::as_str), Some("pollo"));
        let mut rt = Runtime::new(
            State {
                command_open: true,
                ..state
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("cmd-0").is_some());
        press(&mut rt, "cmd-0");
        assert_eq!(rt.state.search.text.trim(), "pollo");
        assert_eq!(rt.state.selected, 1, "recent search opens Explorar");
        assert!(rt.state.business_view.is_none());
    }

    #[test]
    fn home_search_results_skip_empty_business_notice() {
        let mut state = State::default();
        state.search.replace_text("nachos");
        let mut rt = Runtime::new(
            state,
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("products-header").is_some(), "results shown");
        assert!(rt.find("empty-state").is_none(), "no empty business error");
    }

    fn test_auth_store(name: &str) -> (auth::Store, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "lumon-auth-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        (auth::Store::at(dir.clone()), dir)
    }

    #[test]
    fn auth_register_verify_session_and_sign_out() {
        let (store, dir) = test_auth_store("register");
        let mut state = State::default();
        state.auth.screen = auth::Screen::Register;
        state.auth.email.replace_text("  Cliente@Lumon.cr ");
        state.auth.password.replace_text("secreto123");
        state.auth.confirm.replace_text("secreto123");
        state.auth.role = Role::Cliente;
        auth::register_in(&mut state, &store);
        assert_eq!(state.auth.screen, auth::Screen::Verify);
        assert!(state.account.is_none(), "sign-in waits for email verification");
        let code = state.auth.local_code.clone().expect("local verification code");
        assert_eq!(code.len(), 6);

        let outbox = std::fs::read_to_string(dir.join("email-outbox.txt")).expect("outbox");
        assert!(outbox.contains("cliente@lumon.cr"));
        assert!(outbox.contains(&format!("Código: {code}")));
        let accounts = std::fs::read_to_string(dir.join("accounts.txt")).expect("accounts");
        assert!(accounts.contains("cliente@lumon.cr"));
        assert!(!accounts.contains("secreto123"), "password is never stored plain");

        state.auth.code.replace_text("000000");
        auth::verify_in(&mut state, &store);
        assert_eq!(state.auth.screen, auth::Screen::Verify);
        assert!(state.auth.error.is_some());
        state.auth.code.replace_text(&code);
        auth::verify_in(&mut state, &store);
        assert!(!state.auth.open);
        assert_eq!(
            state.account.as_ref().map(|a| a.email.as_str()),
            Some("cliente@lumon.cr")
        );
        assert_eq!(state.role, Role::Cliente);

        let mut restored = State::default();
        auth::load_into_store(&mut restored, &store);
        assert!(!restored.auth.open);
        assert_eq!(restored.role, Role::Cliente);
        assert_eq!(
            restored.account.as_ref().map(|a| a.email.as_str()),
            Some("cliente@lumon.cr")
        );

        state.favorites = vec![0, 2];
        state.search.replace_text("nachos");
        auth::sign_out_in(&mut state, &store);
        assert!(state.account.is_none());
        assert!(state.auth.open);
        assert_eq!(state.auth.screen, auth::Screen::SignIn);
        assert_eq!(state.role, Role::Cliente);
        assert!(state.favorites.is_empty());
        assert!(state.search.text.is_empty());
        assert!(!dir.join("session.txt").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn auth_merchant_and_courier_sign_in_and_unverified_flow() {
        let (store, dir) = test_auth_store("roles");
        let mut state = State::default();
        state.auth.screen = auth::Screen::Register;
        state.auth.email.replace_text("negocio@lumon.cr");
        state.auth.password.replace_text("secreto123");
        state.auth.confirm.replace_text("secreto123");
        state.auth.role = Role::Negocio;
        auth::register_in(&mut state, &store);
        assert_eq!(state.auth.screen, auth::Screen::Verify);

        // Attempt to sign in before verifying -> verify screen with fresh code.
        state.auth.password.replace_text("secreto123");
        auth::sign_in_in(&mut state, &store);
        assert_eq!(state.auth.screen, auth::Screen::Verify);
        assert!(state.account.is_none());
        let code = state.auth.local_code.clone().expect("resent code");
        state.auth.code.replace_text(&code);
        auth::verify_in(&mut state, &store);
        assert_eq!(state.role, Role::Negocio);
        assert_eq!(
            state.account.as_ref().map(|a| a.role),
            Some(Role::Negocio)
        );

        auth::sign_out_in(&mut state, &store);
        state.auth.password.replace_text("incorrecta");
        auth::sign_in_in(&mut state, &store);
        assert!(state.auth.error.is_some());
        assert!(state.account.is_none());
        state.auth.password.replace_text("secreto123");
        auth::sign_in_in(&mut state, &store);
        assert_eq!(state.role, Role::Negocio);

        // Second account: Courier admin.
        auth::sign_out_in(&mut state, &store);
        state.auth.email.replace_text("courier@lumon.cr");
        state.auth.password.replace_text("secreto123");
        state.auth.confirm.replace_text("secreto123");
        state.auth.role = Role::CourierAdmin;
        state.auth.screen = auth::Screen::Register;
        auth::register_in(&mut state, &store);
        let code = state.auth.local_code.clone().expect("courier code");
        state.auth.code.replace_text(&code);
        auth::verify_in(&mut state, &store);
        assert_eq!(state.role, Role::CourierAdmin);
        assert_eq!(
            state.account.as_ref().map(|a| a.role),
            Some(Role::CourierAdmin)
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn auth_screens_and_account_menu_render() {
        let mut rt = Runtime::new(
            State {
                auth: auth::AuthState {
                    open: true,
                    screen: auth::Screen::SignIn,
                    ..auth::AuthState::default()
                },
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("auth-dialog").is_some());
        assert!(rt.find("auth-email").is_some());
        assert!(rt.find("auth-password").is_some());
        assert!(rt.find("auth-submit").is_some());
        rt.click("nav-1");
        rt.frame(0.0);
        assert_eq!(
            rt.state.selected, 0,
            "auth modal blocks clicks on the shell underneath"
        );
        assert!(rt.state.auth.open);
        press(&mut rt, "auth-go-register");
        rt.frame(0.0);
        assert_eq!(rt.state.auth.screen, auth::Screen::Register);
        assert!(rt.find("auth-confirm").is_some());
        assert!(rt.find("auth-role-cliente").is_some());
        press(&mut rt, "auth-role-negocio");
        rt.frame(0.0);
        assert_eq!(rt.state.auth.role, Role::Negocio);

        let verify = State {
            auth: auth::AuthState {
                open: true,
                screen: auth::Screen::Verify,
                pending_email: Some("cliente@lumon.cr".to_string()),
                local_code: Some("482913".to_string()),
                ..auth::AuthState::default()
            },
            ..State::default()
        };
        let mut rt_verify = Runtime::new(verify, view::view, (1280.0, 800.0), env_dark());
        rt_verify.frame(0.0);
        assert!(rt_verify.find("auth-code").is_some());
        assert!(rt_verify.find("auth-local-code").is_some());
        assert!(rt_verify.find("auth-resend").is_some());
        assert!(rt_verify.find("auth-back").is_some());

        let mut rt_account = Runtime::new(
            State {
                role: Role::Negocio,
                account: Some(auth::Session {
                    email: "negocio@lumon.cr".to_string(),
                    role: Role::Negocio,
                }),
                account_menu_open: true,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt_account.frame(0.0);
        assert!(rt_account.find("account-menu").is_some());
        assert!(rt_account.find("account-sign-out").is_some());
        assert!(rt_account.find("auth-dialog").is_none());
    }

    #[test]
    fn auth_registration_validation() {
        let (store, dir) = test_auth_store("validation");
        let mut state = State::default();
        state.auth.screen = auth::Screen::Register;
        state.auth.email.replace_text("no-es-correo");
        state.auth.password.replace_text("secreto123");
        state.auth.confirm.replace_text("secreto123");
        auth::register_in(&mut state, &store);
        assert_eq!(
            state.auth.error.as_deref(),
            Some("Ingresa un correo válido.")
        );

        state.auth.email.replace_text("cliente@lumon.cr");
        state.auth.password.replace_text("short");
        state.auth.confirm.replace_text("short");
        auth::register_in(&mut state, &store);
        assert_eq!(
            state.auth.error.as_deref(),
            Some("La contraseña debe tener al menos 8 caracteres.")
        );

        state.auth.password.replace_text("secreto123");
        state.auth.confirm.replace_text("otra12345");
        auth::register_in(&mut state, &store);
        assert_eq!(
            state.auth.error.as_deref(),
            Some("Las contraseñas no coinciden.")
        );

        state.auth.confirm.replace_text("secreto123");
        auth::register_in(&mut state, &store);
        assert_eq!(state.auth.screen, auth::Screen::Verify);

        state.auth.screen = auth::Screen::Register;
        state.auth.password.replace_text("secreto123");
        state.auth.confirm.replace_text("secreto123");
        auth::register_in(&mut state, &store);
        assert_eq!(
            state.auth.error.as_deref(),
            Some("Ya existe una cuenta con ese correo.")
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
