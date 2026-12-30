//! Application state and root helpers shared by `lumon-desktop` and the
//! shell-hosted `lumon-runtime` entry point.

use rune::{KeyEvent, TextEdit};

use crate::photos::Photos;
use crate::shop::{CartItem, Flow, PlacedOrder, ProductView};
use crate::{
    agency, agency_ops, auth, catalog, chat, cloud, explore, fleet_node, fonts, location,
    map_tiles, merchant, notifications, persistence, theme, toasts, transition, ui, updater,
};

/// OpenMono (SIL OFL 1.1) replaces Rune's built-in Inter faces for the window,
/// and Space Grotesk (SIL OFL 1.1) sets the landing wordmark.
pub static BUNDLED_FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/OpenMono-Regular.ttf"),
    include_bytes!("../assets/fonts/OpenMono-Medium.ttf"),
    include_bytes!("../assets/fonts/OpenMono-SemiBold.ttf"),
    include_bytes!("../assets/fonts/OpenMono-Bold.ttf"),
    include_bytes!("../assets/fonts/OpenMono-ExtraBold.ttf"),
    include_bytes!("../assets/fonts/SpaceGrotesk.ttf"),
];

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
    /// User-entered location (label + coordinates). No hardcoded zones.
    pub user_location: Option<location::UserLocation>,
    /// Cliente Inicio view: false = full-bleed business map (default),
    /// true = catalog discovery (the classic Home feed).
    pub home_catalog: bool,
    /// Session-only Cliente map-home camera; `None` follows the saved location.
    pub home_map_center: Option<(f32, f32)>,
    pub home_map_zoom: u8,
    pub home_map_drag_start: Option<(f32, f32)>,
    /// Business whose products are shown inside the map-home card.
    pub home_map_business: Option<usize>,
    /// Whether the floating map-home card is expanded; false leaves a compact
    /// reopen pill so the full map stays visible.
    pub home_map_card_open: bool,
    /// Session-only Ajustes dropdown menus for theme and accent color.
    pub theme_menu_open: bool,
    pub accent_menu_open: bool,
    /// Draft fields for the user location modal.
    pub location_draft: location::LocationDraft,
    pub location_modal: bool,
    pub disclosure: ui::Disclosure,
    pub results: explore::ResultsCache,
    /// IDs in the currently published local slice, after the bundled products.
    pub local_product_ids: Vec<u32>,
    pub favorites: Vec<usize>,
    /// Stable server product ids for favorites; survived catalog reloads and
    /// resolve to current positions only when rendering or scoring.
    pub favorite_ids: Vec<String>,
    pub active_order: Option<ActiveOrder>,
    pub photos: Option<Photos>,
    pub product_view: Option<ProductView>,
    pub cart: Vec<CartItem>,
    pub flow: Option<Flow>,
    pub orders: Vec<PlacedOrder>,
    pub order_seq: u32,
    /// Shared catalog sort: relevance, ascending/descending price, distance, rating.
    pub sort: usize,
    pub command_open: bool,
    pub command_query: TextEdit,
    /// Session search query for the Courier admin Fleet roster.
    pub roster_query: TextEdit,
    /// Address / reference typed in the location modal.
    pub pickup_address: TextEdit,
    pub toasts: Vec<toasts::Toast>,
    /// Theme axes: monochrome is the main look, Color is the extra option.
    pub theme_style: theme::ThemeStyle,
    pub appearance: theme::Appearance,
    /// Persisted accent colour for buttons, indicators, badges and focus.
    pub accent: theme::AccentStyle,
    /// Basemap layer, auto-fit detail, follow mode and trail refresh interval.
    pub map_layer: map_tiles::MapLayer,
    pub map_detail: map_tiles::MapDetail,
    pub map_auto_fit: bool,
    pub map_sync_secs: u8,
    /// Session-only map settings disclosure.
    pub map_advanced_open: bool,
    /// Session-only notifications (newest first) and the popover flag.
    pub notifications: Vec<notifications::Notice>,
    pub notifications_open: bool,
    pub notice_seq: u64,
    /// Branded landing cover shown on launch and after sign-out.
    pub landing: bool,
    /// Session-only location gate shown after entering with no saved location.
    pub location_setup: bool,
    /// Second stage of the location gate: full-window interactive map with the
    /// floating glossy address box (opened by pressing Enter in the input).
    pub location_setup_map_open: bool,
    /// Wall-clock deadline for the automatic signed-in landing -> app entry.
    pub landing_enter_at: Option<f64>,
    /// Pointer-reactive landing scene values (live bindings; no view rebuilds).
    pub landing_motion: crate::landing::LandingMotion,
    /// First-run welcome overlay; persisted once dismissed.
    pub onboarding: bool,
    /// Session-only "Más temas" disclosure in the onboarding sheet.
    pub onboarding_more_themes: bool,
    /// Order number whose tracking modal is open.
    pub order_tracking: Option<String>,
    /// Temporary customer↔courier chat messages; never persisted.
    pub chat_messages: Vec<chat::ChatMessage>,
    /// Only show favorites in the Home and Explore product results.
    pub only_favorites: bool,
    /// Active slide of the home hero carousel (0..HERO_SLIDES).
    pub hero_slide: usize,
    /// User override: hold decorative loops and motion at their calm pose.
    pub reduce_motion: bool,
    /// Experimental Rune design explorations (persisted; defaults on).
    pub experimental_aurora: bool,
    pub experimental_glass: bool,
    pub experimental_metal: bool,
    pub experimental_wow: bool,
    /// Compact developer HUD overlay (persisted, default off).
    pub developer_hud: bool,
    /// Renderer preference for the next launch: automatic or CPU-only.
    pub renderer_mode: persistence::RendererMode,
    pub diagnostics: crate::diagnostics::Diagnostics,
    /// Opt-in personalization consent and account-scoped learning events.
    pub personalization: crate::personalization::PersonalizationState,
    pub(crate) next_prefs_check: Option<std::time::Instant>,
    /// Interface font family (OpenMono by default, or any bundled/installed family).
    pub font_family: String,
    /// Session-only font picker modal and its search draft.
    pub font_picker_open: bool,
    pub font_query: TextEdit,
    /// Active Ajustes page (inner settings navigation) and search filter.
    pub settings_section: usize,
    pub settings_query: TextEdit,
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
    /// Maximum distance from the selected location in km (0 all, 1 <=1, 2 <=3).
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
    /// Signed GitHub Releases updater state (download, verify, stage).
    pub updater: updater::UpdaterState,
    /// The update swap animation finished and `updater::launch_prepared` runs
    /// on the next poll.
    pub update_apply_pending: bool,
    /// Merchant-owned local catalog products (session-local / persisted).
    pub merchant: merchant::MerchantState,
    /// Courier admin agency roster, metrics and 5-minute refresh state.
    pub agency: agency::AgencyState,
    /// Fleet Node bridge status and node-sourced Courier admin data.
    pub fleet: fleet_node::FleetState,
    /// Local account authentication overlay and active session.
    pub auth: auth::AuthState,
    pub account: Option<auth::Session>,
    pub account_menu_open: bool,
    /// LUMON API connectivity and auth backend state.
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
            user_location: None,
            home_catalog: false,
            home_map_center: None,
            home_map_zoom: crate::map_home::DEFAULT_ZOOM,
            home_map_drag_start: None,
            home_map_business: None,
            home_map_card_open: true,
            theme_menu_open: false,
            accent_menu_open: false,
            location_draft: location::LocationDraft::default(),
            location_modal: false,
            disclosure: Default::default(),
            results: Default::default(),
            local_product_ids: Vec::new(),
            favorites: Vec::new(),
            favorite_ids: Vec::new(),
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
            roster_query: TextEdit::default(),
            pickup_address: TextEdit::default(),
            toasts: Vec::new(),
            theme_style: theme::ThemeStyle::default(),
            appearance: theme::Appearance::default(),
            accent: theme::AccentStyle::default(),
            map_layer: map_tiles::MapLayer::default(),
            map_detail: map_tiles::MapDetail::default(),
            map_auto_fit: true,
            map_sync_secs: 8,
            map_advanced_open: false,
            notifications: Vec::new(),
            notifications_open: false,
            notice_seq: 0,
            landing: false,
            location_setup: false,
            location_setup_map_open: false,
            landing_enter_at: None,
            landing_motion: crate::landing::LandingMotion::default(),
            onboarding: false,
            onboarding_more_themes: false,
            order_tracking: None,
            chat_messages: Vec::new(),
            hero_slide: 0,
            only_favorites: false,
            reduce_motion: false,
            experimental_aurora: true,
            experimental_glass: true,
            experimental_metal: true,
            experimental_wow: true,
            developer_hud: false,
            renderer_mode: persistence::RendererMode::Auto,
            diagnostics: Default::default(),
            personalization: Default::default(),
            next_prefs_check: None,
            font_family: fonts::DEFAULT_FONT_FAMILY.to_string(),
            font_picker_open: false,
            font_query: TextEdit::default(),
            settings_section: 0,
            settings_query: TextEdit::default(),
            recent: Vec::new(),
            business_view: None,
            chat_collapsed: false,
            explore_filters_open: true,
            explore_price: 0,
            explore_distance: 0,
            explore_biz_query: TextEdit::default(),
            explore_limit: explore::PAGE_SIZE,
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
            updater: updater::UpdaterState::default(),
            update_apply_pending: false,
            merchant: merchant::MerchantState::default(),
            agency: agency::AgencyState::default(),
            fleet: fleet_node::FleetState::default(),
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

    /// Stable ids of favorite products. Server products use their product id;
    /// local/offline products keep a positional token until they can be
    /// resolved by the catalog.
    pub fn favorite_product_ids(&self) -> Vec<String> {
        let mut ids = self.favorite_ids.clone();
        for &idx in &self.favorites {
            let id = crate::catalog::remote_product(idx)
                .map(|(id, _)| id)
                .unwrap_or_else(|| idx.to_string());
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids
    }

    /// Current catalog positions for favorites, resolving stable ids first.
    pub fn favorite_indices(&self) -> Vec<usize> {
        let mut indices = Vec::new();
        for id in &self.favorite_ids {
            if let Some(idx) = catalog::product_index_by_id(id)
                && !indices.contains(&idx)
            {
                indices.push(idx);
            }
        }
        let total = catalog::products().len();
        for &idx in &self.favorites {
            if idx < total && !indices.contains(&idx) {
                indices.push(idx);
            }
        }
        indices
    }

    /// Whether the product at `idx` is favorited, resolving its stable id
    /// first so catalog reordering does not detach favorites in memory.
    pub fn is_favorite(&self, idx: usize) -> bool {
        if let Some((id, _)) = crate::catalog::remote_product(idx) {
            return self.favorite_ids.iter().any(|saved| saved == &id)
                || self.favorites.iter().any(|&saved| {
                    crate::catalog::remote_product(saved)
                        .is_some_and(|(saved_id, _)| saved_id == id)
                });
        }
        self.favorites.contains(&idx)
    }

    pub fn clear_favorites(&mut self) {
        self.favorites.clear();
        self.favorite_ids.clear();
    }

    /// Promote positional favorites to stable ids when the current catalog
    /// knows their server product id.
    pub fn migrate_favorites_to_ids(&mut self) {
        if self.favorites.is_empty() {
            return;
        }
        let mut retained = Vec::with_capacity(self.favorites.len());
        for idx in self.favorites.drain(..) {
            match crate::catalog::remote_product(idx) {
                Some((id, _)) if !id.is_empty() => {
                    if !self.favorite_ids.contains(&id) {
                        self.favorite_ids.push(id);
                    }
                }
                _ => retained.push(idx),
            }
        }
        self.favorites = retained;
    }

    /// Explicit consent action for Ajustes: enables personalized learning.
    pub fn enable_personalization_learning(&mut self) {
        self.personalization.set_learning(true);
    }

    /// Consent withdrawal / delete action for Ajustes: disables learning and
    /// drops every buffered account-scoped learning event.
    pub fn delete_personalization_data(&mut self) {
        self.personalization.set_learning(false);
    }

    /// Toggles a favorite by stable product id (falling back to position for
    /// local/offline products). Returns true when the product ends favorited.
    pub fn toggle_favorite(&mut self, idx: usize) -> bool {
        let stable_id = crate::catalog::remote_product(idx)
            .map(|(id, _)| id)
            .filter(|id| !id.is_empty());
        if let Some(id) = stable_id {
            let id_pos = self.favorite_ids.iter().position(|saved| saved == &id);
            let legacy_pos = self.favorites.iter().position(|&saved| {
                crate::catalog::remote_product(saved).is_some_and(|(saved_id, _)| saved_id == id)
            });
            if id_pos.is_some() || legacy_pos.is_some() {
                if let Some(pos) = id_pos {
                    self.favorite_ids.remove(pos);
                }
                if let Some(pos) = legacy_pos {
                    self.favorites.remove(pos);
                }
                false
            } else {
                self.favorite_ids.push(id);
                crate::cloud::record_personalization_feedback(
                    self,
                    idx,
                    crate::personalization::InteractionKind::Favorite,
                );
                true
            }
        } else if let Some(pos) = self.favorites.iter().position(|saved| *saved == idx) {
            self.favorites.remove(pos);
            false
        } else {
            self.favorites.push(idx);
            crate::cloud::record_personalization_feedback(
                self,
                idx,
                crate::personalization::InteractionKind::Favorite,
            );
            true
        }
    }

    /// Opens the product window and records the product in Recientes.
    pub fn open_product(&mut self, idx: usize) {
        if idx < catalog::products().len() {
            self.recent.retain(|seen| *seen != idx);
            self.recent.insert(0, idx);
            self.recent.truncate(8);
        }
        self.product_view = Some(ProductView::new(idx));
        crate::cloud::record_personalization_feedback(
            self,
            idx,
            crate::personalization::InteractionKind::View,
        );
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
        self.home_map_business = None;
        self.home_map_drag_start = None;
        self.theme_menu_open = false;
        self.accent_menu_open = false;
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
        merchant::clear_workspace(self);
        self.roster_query = TextEdit::default();
        self.disclosure = Default::default();
        explore::clear_browsing_session(self);
        self.role = role;
        self.selected = 0;
        self.left_tab = 0;
        self.business_view = None;
        self.home_catalog = false;
        self.home_map_center = None;
        self.home_map_zoom = crate::map_home::DEFAULT_ZOOM;
        self.home_map_drag_start = None;
        self.home_map_business = None;
        self.home_map_card_open = true;
        self.theme_menu_open = false;
        self.accent_menu_open = false;
        self.chat_collapsed = false;
        self.agency.role_view = agency_ops::FleetRole::Owner;
        agency_ops::close_all_modals(self);
        self.fleet.clear_secret();
        self.font_picker_open = false;
        self.font_query.replace_text("");
        self.settings_section = 0;
        self.settings_query.replace_text("");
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

    /// Switches the accent colour without restarting or masking the shell.
    pub fn set_accent(&mut self, accent: theme::AccentStyle) {
        self.accent = accent;
    }
}

/// Ctrl/Cmd+K toggles the command palette. Returns `true` when consumed.
pub fn palette_shortcut(s: &mut State, ev: &KeyEvent) -> bool {
    if ev.is_command('k') {
        s.command_open = !s.command_open;
        if !s.command_open {
            s.command_query.replace_text("");
        }
        return true;
    }
    false
}

pub fn on_key(s: &mut State, ev: &KeyEvent, _tx: &mut rune::Tx) -> bool {
    if s.auth.open {
        return false;
    }
    if s.swap_active() {
        s.finish_swap();
    }
    palette_shortcut(s, ev)
}
