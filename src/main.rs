#![forbid(unsafe_code)]

mod catalog;
mod home;
mod icons;
mod location;
mod photos;
mod shop;
mod theme;
mod view;

use std::time::Duration;

use rune::{AppSpec, TextEdit, Titlebar};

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
        }
    }
}

impl State {
    pub fn photos_ready(&self) -> bool {
        self.photos.as_ref().is_some_and(|photos| photos.ready())
    }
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
        ],
        setup: Some(|s, waker| {
            s.photos = Some(Photos::load(waker));
        }),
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
        assert!(rt.find("role-home").is_some());

        // Courier admin has 4 sections (Panel, Couriers, Entregas, Ajustes).
        assert!(rt.find("nav-3").is_some());
        assert!(rt.find("nav-4").is_none());

        let (x, y) = rt.find("profile-chip").expect("profile chip rendered");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.role, Role::Negocio);
        assert!(rt.find("business-0").is_none(), "no marketplace in Negocio");
        assert!(rt.find("role-home").is_some());
        // Negocio has 5 sections.
        assert!(rt.find("nav-4").is_some());
    }
}
