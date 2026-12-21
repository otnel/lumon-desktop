#![forbid(unsafe_code)]

mod catalog;
mod home;
mod icons;
mod location;
mod palette;
mod photos;
mod roles;
mod settings;
mod shop;
mod theme;
mod toasts;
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
    /// Selected business on the Negocio panel (index into `catalog::BUSINESSES`).
    pub negocio_business: usize,
    /// Address / reference typed in the location modal.
    pub pickup_address: TextEdit,
    pub toasts: Vec<toasts::Toast>,
    /// Theme axes: monochrome is the main look, Color is the extra option.
    pub theme_style: theme::ThemeStyle,
    pub appearance: theme::Appearance,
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
        }
    }
}

impl State {
    pub fn photos_ready(&self) -> bool {
        self.photos.as_ref().is_some_and(|photos| photos.ready())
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
    palette_shortcut(s, ev)
}

fn main() {
    #[cfg(target_os = "windows")]
    rune::set_app_icon_resource(1);
    #[cfg(not(target_os = "windows"))]
    let _ = rune::set_app_icon(include_bytes!("../assets/icons/lumon-app-icon-512.png").to_vec());

    rune::App::new(AppSpec::<State> {
        min_size: Some((960.0, 600.0)),
        scenes: &[
            ("chat", |s| s.active_order = Some(ActiveOrder)),
            ("courier", |s| s.role = Role::CourierAdmin),
            ("merchant", |s| s.role = Role::Negocio),
            ("location", |s| s.location_modal = true),
            ("product", |s| s.product_view = Some(ProductView::new(42))),
            ("cart", |s| {
                s.cart = vec![
                    CartItem {
                        product_idx: 0,
                        qty: 2,
                        choices: Vec::new(),
                        unit_price: catalog::PRODUCTS[0].price,
                    },
                    CartItem {
                        product_idx: 42,
                        qty: 1,
                        choices: vec![("Pollo".to_string(), 400)],
                        unit_price: catalog::PRODUCTS[42].price + 400,
                    },
                ];
                s.flow = Some(Flow::default());
            }),
            ("payment", |s| {
                s.cart = vec![CartItem {
                    product_idx: 0,
                    qty: 1,
                    choices: Vec::new(),
                    unit_price: catalog::PRODUCTS[0].price,
                }];
                let mut flow = Flow::default();
                flow.step = shop::Step::Payment;
                s.flow = Some(flow);
            }),
            ("palette", |s| s.command_open = true),
            ("color-dark", |s| {
                s.theme_style = theme::ThemeStyle::Color;
                s.appearance = theme::Appearance::Dark;
            }),
            ("color-light", |s| {
                s.theme_style = theme::ThemeStyle::Color;
                s.appearance = theme::Appearance::Light;
            }),
            ("mono-light", |s| s.appearance = theme::Appearance::Light),
            ("favorites", |s| {
                s.favorites = vec![0, 35, 42];
                s.selected = 2;
            }),
        ],
        setup: Some(|s, waker| {
            s.photos = Some(Photos::load(waker));
        }),
        poll: Some(|s, _t, _tx| toasts::poll(s)),
        on_key: Some(on_key),
        ..AppSpec::new("Lumon", (1280.0, 800.0), State::default, view::view)
    })
    .settle_ready(Duration::from_secs(5), |s| s.photos_ready())
    .rest_after(Duration::from_secs(60))
    .titlebar(Titlebar::new(view::TITLEBAR_H))
    .run();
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
        assert_eq!(cats.iter().map(|(_, c, _)| *c).sum::<usize>(), catalog::PRODUCTS.len());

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
        assert_eq!(rt.state.cart[0].unit_price, catalog::PRODUCTS[42].price + 400);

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
            rt.find("courier-scroll").is_some(),
            "Courier admin monitoring panel"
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
    fn settings_panel_has_theme_and_appearance_pills() {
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
        assert!(rt.find("courier-scroll").is_some());
        assert!(rt.find("courier-kpis").is_some());
        assert!(rt.find("deliveries-section").is_some());
    }

    #[test]
    fn sort_pills_change_product_sort() {
        let mut rt = Runtime::new(State::default(), view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert_eq!(rt.state.sort, 0);
        scroll_home(&mut rt, -500.0);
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
        scroll_home(&mut rt, -500.0);

        press(&mut rt, "fav-0");
        assert!(rt.state.favorites.contains(&0));
        assert!(
            rt.state.product_view.is_none(),
            "heart press must not open the product modal"
        );
        assert!(rt.find("toast-0").is_some(), "favorite toast rendered");

        press(&mut rt, "fav-0");
        assert!(!rt.state.favorites.contains(&0));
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
        state.favorites = vec![0, 35, 42];
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        press(&mut rt, "nav-2");
        assert_eq!(rt.state.selected, 2);
        assert!(rt.find("favorites-scroll").is_some());
        assert!(rt.find("favorites-grid").is_some());
    }
}
