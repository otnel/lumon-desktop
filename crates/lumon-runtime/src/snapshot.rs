//! Serializable handoff snapshot for the real Lumon `State`.
//!
//! Only UI/domain state that is meaningful across a runtime generation swap is
//! included. Tokens, API connectivity, fleet connections, merchant drafts and
//! image caches are rebuilt by the new runtime from disk/Credential Manager and
//! the network, never copied through a snapshot.

use serde::{Deserialize, Serialize};

use lumon_protocol::{SnapshotEnvelope, WireError};

use crate::shop::{CartItem, Fulfillment, Payment, PlacedOrder, ProductView};
use crate::{Role, State, auth, catalog, theme};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSnapshot {
    pub role: String,
    pub selected: usize,
    pub sidebar_open: bool,
    pub left_tab: usize,
    pub category: usize,
    pub business_filter: Option<usize>,
    pub sort: usize,
    pub business_view: Option<usize>,
    pub chat_collapsed: bool,
    pub explore_filters_open: bool,
    pub explore_price: usize,
    pub explore_distance: usize,
    pub explore_limit: usize,
    pub storefront_category: usize,
    pub storefront_limit: usize,
    pub settings_section: usize,
    pub command_open: bool,
    pub account_menu_open: bool,
    pub favorites: Vec<usize>,
    pub recent: Vec<usize>,
    pub recent_searches: Vec<String>,
    pub theme_style: String,
    pub appearance: String,
    pub accent: String,
    pub reduce_motion: bool,
    pub font_family: String,
    pub map_layer: String,
    pub map_detail: String,
    pub map_auto_fit: bool,
    pub map_sync_secs: u8,
    pub map_advanced_open: bool,
    pub notifications_open: bool,
    pub onboarding: bool,
    pub onboarding_more_themes: bool,
    pub only_favorites: bool,
    pub hero_slide: usize,
    pub location_modal: bool,
    pub order_tracking: Option<String>,
    pub landing: bool,
    pub search: String,
    pub draft: String,
    pub storefront_query: String,
    pub explore_biz_query: String,
    pub settings_query: String,
    pub command_query: String,
    pub pickup_address: String,
    pub product_view: Option<ProductViewSnapshot>,
    pub cart: Vec<CartItemSnapshot>,
    pub orders: Vec<OrderSnapshot>,
    pub order_seq: u32,
    pub account: Option<AccountSnapshot>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AccountSnapshot {
    pub email: String,
    pub role: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ProductViewSnapshot {
    pub idx: usize,
    pub qty: u32,
    pub selection: Vec<Vec<bool>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CartItemSnapshot {
    pub product_idx: usize,
    #[serde(default)]
    pub product_id: String,
    pub qty: u32,
    pub choices: Vec<(String, i64)>,
    pub unit_price: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderSnapshot {
    pub number: String,
    pub items: Vec<CartItemSnapshot>,
    pub fulfillment: String,
    pub payment: String,
    pub address: String,
    pub payment_note: String,
    pub subtotal: i64,
    pub fee: i64,
    pub service_fee: i64,
    pub total: i64,
}

fn role_key(role: Role) -> &'static str {
    match role {
        Role::Cliente => "cliente",
        Role::CourierAdmin => "courierAdmin",
        Role::Negocio => "negocio",
    }
}

fn role_from_key(value: &str) -> Option<Role> {
    match value {
        "cliente" => Some(Role::Cliente),
        "courierAdmin" => Some(Role::CourierAdmin),
        "negocio" => Some(Role::Negocio),
        _ => None,
    }
}

fn theme_style_key(style: theme::ThemeStyle) -> &'static str {
    match style {
        theme::ThemeStyle::Mono => "mono",
        theme::ThemeStyle::Color => "color",
        theme::ThemeStyle::Emerald => "emerald",
        theme::ThemeStyle::Sunset => "sunset",
        theme::ThemeStyle::Violet => "violet",
        theme::ThemeStyle::Cobalt => "cobalt",
        theme::ThemeStyle::Gray => "gray",
    }
}

fn theme_style_from_key(value: &str) -> Option<theme::ThemeStyle> {
    match value {
        "mono" => Some(theme::ThemeStyle::Mono),
        "color" => Some(theme::ThemeStyle::Color),
        "emerald" => Some(theme::ThemeStyle::Emerald),
        "sunset" => Some(theme::ThemeStyle::Sunset),
        "violet" => Some(theme::ThemeStyle::Violet),
        "cobalt" => Some(theme::ThemeStyle::Cobalt),
        "gray" => Some(theme::ThemeStyle::Gray),
        _ => None,
    }
}

fn appearance_key(appearance: theme::Appearance) -> &'static str {
    match appearance {
        theme::Appearance::System => "system",
        theme::Appearance::Light => "light",
        theme::Appearance::Dark => "dark",
    }
}

fn appearance_from_key(value: &str) -> Option<theme::Appearance> {
    match value {
        "system" => Some(theme::Appearance::System),
        "light" => Some(theme::Appearance::Light),
        "dark" => Some(theme::Appearance::Dark),
        _ => None,
    }
}

fn fulfillment_key(value: Fulfillment) -> &'static str {
    match value {
        Fulfillment::Pickup => "pickup",
        Fulfillment::Delivery => "delivery",
    }
}

fn fulfillment_from_key(value: &str) -> Fulfillment {
    match value {
        "delivery" => Fulfillment::Delivery,
        _ => Fulfillment::Pickup,
    }
}

fn payment_key(value: Payment) -> &'static str {
    match value {
        Payment::Sinpe => "sinpe",
        Payment::Cash => "cash",
    }
}

fn payment_from_key(value: &str) -> Payment {
    match value {
        "cash" => Payment::Cash,
        _ => Payment::Sinpe,
    }
}

fn cart_item_snapshot(item: &CartItem) -> CartItemSnapshot {
    CartItemSnapshot {
        product_idx: item.product_idx,
        product_id: item.product_id.clone(),
        qty: item.qty,
        choices: item.choices.clone(),
        unit_price: item.unit_price,
    }
}

fn cart_item_from_snapshot(item: CartItemSnapshot) -> CartItem {
    let product_idx = if item.product_id.is_empty() {
        item.product_idx
    } else {
        catalog::product_index_by_id(&item.product_id).unwrap_or(usize::MAX)
    };
    CartItem {
        product_idx,
        product_id: item.product_id,
        qty: item.qty.max(1),
        choices: item.choices,
        unit_price: item.unit_price,
    }
}

impl AppSnapshot {
    pub fn from_state(state: &State) -> Self {
        Self {
            role: role_key(state.role).to_string(),
            selected: state.selected,
            sidebar_open: state.sidebar_open,
            left_tab: state.left_tab,
            category: state.category,
            business_filter: state.business_filter,
            sort: state.sort,
            business_view: state.business_view,
            chat_collapsed: state.chat_collapsed,
            explore_filters_open: state.explore_filters_open,
            explore_price: state.explore_price,
            explore_distance: state.explore_distance,
            explore_limit: state.explore_limit,
            storefront_category: state.storefront_category,
            storefront_limit: state.storefront_limit,
            settings_section: state.settings_section,
            command_open: state.command_open,
            account_menu_open: state.account_menu_open,
            favorites: state.favorites.clone(),
            recent: state.recent.clone(),
            recent_searches: state.recent_searches.clone(),
            theme_style: theme_style_key(state.theme_style).to_string(),
            appearance: appearance_key(state.appearance).to_string(),
            accent: state.accent.key().to_string(),
            reduce_motion: state.reduce_motion,
            font_family: state.font_family.clone(),
            map_layer: state.map_layer.key().to_string(),
            map_detail: state.map_detail.key().to_string(),
            map_auto_fit: state.map_auto_fit,
            map_sync_secs: state.map_sync_secs,
            map_advanced_open: state.map_advanced_open,
            notifications_open: state.notifications_open,
            onboarding: state.onboarding,
            onboarding_more_themes: state.onboarding_more_themes,
            only_favorites: state.only_favorites,
            hero_slide: state.hero_slide,
            location_modal: state.location_modal,
            order_tracking: state.order_tracking.clone(),
            landing: state.landing,
            search: state.search.text.clone(),
            draft: state.draft.text.clone(),
            storefront_query: state.storefront_query.text.clone(),
            explore_biz_query: state.explore_biz_query.text.clone(),
            settings_query: state.settings_query.text.clone(),
            command_query: state.command_query.text.clone(),
            pickup_address: state.pickup_address.text.clone(),
            product_view: state.product_view.as_ref().map(|view| ProductViewSnapshot {
                idx: view.idx,
                qty: view.qty,
                selection: view.selection.clone(),
            }),
            cart: state.cart.iter().map(cart_item_snapshot).collect(),
            orders: state
                .orders
                .iter()
                .map(|order| OrderSnapshot {
                    number: order.number.clone(),
                    items: order.items.iter().map(cart_item_snapshot).collect(),
                    fulfillment: fulfillment_key(order.fulfillment).to_string(),
                    payment: payment_key(order.payment).to_string(),
                    address: order.address.clone(),
                    payment_note: order.payment_note.clone(),
                    subtotal: order.subtotal,
                    fee: order.fee,
                    service_fee: order.service_fee,
                    total: order.total,
                })
                .collect(),
            order_seq: state.order_seq,
            account: state.account.as_ref().map(|session| AccountSnapshot {
                email: session.email.clone(),
                role: role_key(session.role).to_string(),
            }),
        }
    }

    pub fn apply_to(self, state: &mut State) {
        if let Some(role) = role_from_key(&self.role) {
            state.role = role;
        }
        state.selected = self.selected;
        state.sidebar_open = self.sidebar_open;
        state.left_tab = self.left_tab;
        state.category = self.category;
        state.business_filter = self.business_filter;
        state.sort = self.sort;
        state.business_view = self.business_view;
        state.chat_collapsed = self.chat_collapsed;
        state.explore_filters_open = self.explore_filters_open;
        state.explore_price = self.explore_price;
        state.explore_distance = self.explore_distance;
        state.explore_limit = self.explore_limit.max(1);
        state.storefront_category = self.storefront_category;
        state.storefront_limit = self.storefront_limit.max(1);
        state.settings_section = self.settings_section;
        state.command_open = self.command_open;
        state.account_menu_open = self.account_menu_open;
        state.favorites = self.favorites;
        state.recent = self.recent;
        state.recent_searches = self.recent_searches;
        if let Some(style) = theme_style_from_key(&self.theme_style) {
            state.theme_style = style;
        }
        if let Some(appearance) = appearance_from_key(&self.appearance) {
            state.appearance = appearance;
        }
        if let Some(accent) = theme::AccentStyle::from_key(&self.accent) {
            state.accent = accent;
        }
        state.reduce_motion = self.reduce_motion;
        if !self.font_family.is_empty() {
            state.font_family = self.font_family;
        }
        if let Some(layer) = crate::map_tiles::MapLayer::from_key(&self.map_layer) {
            state.map_layer = layer;
        }
        if let Some(detail) = crate::map_tiles::MapDetail::from_key(&self.map_detail) {
            state.map_detail = detail;
        }
        state.map_auto_fit = self.map_auto_fit;
        state.map_sync_secs = self.map_sync_secs;
        state.map_advanced_open = self.map_advanced_open;
        state.notifications_open = self.notifications_open;
        state.onboarding = self.onboarding;
        state.onboarding_more_themes = self.onboarding_more_themes;
        state.only_favorites = self.only_favorites;
        state.hero_slide = self.hero_slide;
        state.location_modal = self.location_modal;
        state.order_tracking = self.order_tracking;
        state.landing = self.landing;
        state.search.replace_text(self.search);
        state.draft.replace_text(self.draft);
        state.storefront_query.replace_text(self.storefront_query);
        state.explore_biz_query.replace_text(self.explore_biz_query);
        state.settings_query.replace_text(self.settings_query);
        state.command_query.replace_text(self.command_query);
        state.pickup_address.replace_text(self.pickup_address);
        let product_count = catalog::products().len();
        state.product_view = self.product_view.and_then(|view| {
            if view.idx >= product_count {
                return None;
            }
            let product = &catalog::products()[view.idx];
            let selection_ok = view.selection.len() == product.options.len()
                && view
                    .selection
                    .iter()
                    .zip(product.options.iter())
                    .all(|(row, group)| row.len() == group.choices.len());
            Some(if selection_ok {
                ProductView {
                    idx: view.idx,
                    qty: view.qty.max(1),
                    selection: view.selection,
                }
            } else {
                ProductView::new(view.idx)
            })
        });
        let product_count = catalog::products().len();
        state.cart = self
            .cart
            .into_iter()
            .map(cart_item_from_snapshot)
            .filter(|item| item.product_idx == usize::MAX || item.product_idx < product_count)
            .collect();
        state.orders = self
            .orders
            .into_iter()
            .map(|order| PlacedOrder {
                number: order.number,
                items: order
                    .items
                    .into_iter()
                    .map(cart_item_from_snapshot)
                    .collect(),
                fulfillment: fulfillment_from_key(&order.fulfillment),
                payment: payment_from_key(&order.payment),
                address: order.address,
                payment_note: order.payment_note,
                subtotal: order.subtotal,
                fee: order.fee,
                service_fee: order.service_fee,
                total: order.total,
            })
            .collect();
        state.order_seq = self.order_seq;
        state.account = self.account.map(|account| auth::Session {
            email: account.email,
            role: role_from_key(&account.role).unwrap_or(state.role),
        });
        state.auth.open = false;
        if state.account.is_none() {
            state.account_menu_open = false;
        }
        // The shell owns the update lens and generation swap; no local mask runs here.
        state.finish_swap();
        state.update_apply_pending = false;
        state.update_available = false;
    }
}

pub fn capture(state: &State) -> Result<SnapshotEnvelope, WireError> {
    SnapshotEnvelope::new(&AppSnapshot::from_state(state))
}

pub fn apply(state: &mut State, snapshot: &SnapshotEnvelope) -> Result<(), String> {
    let parsed: AppSnapshot = snapshot.decode().map_err(|error| error.to_string())?;
    parsed.apply_to(state);
    Ok(())
}
