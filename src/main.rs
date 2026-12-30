#![forbid(unsafe_code)]
// Keep the shipped Windows GUI executable free of a console window; debug/test
// builds retain the console for diagnostics.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod agency;
mod agency_ops;
mod auth;
mod auth_validate;
mod catalog;
mod catalog_cache;
mod catalog_paging;
mod cloud;
mod chat;
mod deals;
mod dev_env;
mod diagnostics;
mod explore;
mod fleet_node;
mod fonts;
mod home;
mod host_mode;
mod icons;
mod index;
mod landing;
mod location;
mod map_home;
mod map_cache;
mod map_tiles;
mod marketplace_ui;
mod merchant;
mod merchant_ui;
mod notifications;
mod onboarding;
mod palette;
mod persistence;
mod personalization;
mod photos;
mod roles;
mod rune_fx;
mod settings;
mod shell_identity;
mod shop;
mod state;
mod storefront;
mod theme;
mod toasts;
mod tracking;
mod transition;
mod ui;
mod updater;
mod view;

use std::time::Duration;

use rune::{AppSpec, KeyEvent, TextEdit, Titlebar};

pub use state::*;

use crate::photos::Photos;
use crate::shop::{CartItem, Flow, PlacedOrder, ProductView};

/// Isolated merchant fixture shared by headless snapshots and UI tests.
#[cfg(test)]
fn merchant_scene(s: &mut State, section: usize) -> usize {
    s.role = Role::Negocio;
    s.account = Some(auth::Session { email: "owner@example.test".into(), role: Role::Negocio });
    let draft = &mut s.merchant.business_draft;
    draft.name.replace_text("Mi negocio");
    draft.lat.replace_text("9.9907");
    draft.lng.replace_text("-83.0359");
    merchant::create_business(s);
    s.selected = section;
    merchant::owned_business_index(s).expect("scene owner")
}

/// Named snapshot states. Each entry mutates a fresh `State`.
/// These fixtures exist only for the test suite; release builds have no
/// built-in scenes, demo products, businesses or orders.
#[cfg(test)]
const SCENES: &[(&str, fn(&mut State))] = &[
    ("chat", |s| s.active_order = Some(ActiveOrder)),
    ("courier", |s| s.role = Role::CourierAdmin),
    ("courier-admin", |s| {
        s.role = Role::CourierAdmin;
    }),
    ("courier-invitations", |s| {
        s.role = Role::CourierAdmin;
        agency_ops::seed_scene_data(s);
        s.selected = 3;
    }),
    ("courier-incidents", |s| {
        s.role = Role::CourierAdmin;
        agency_ops::seed_scene_data(s);
        s.selected = 4;
    }),
    ("courier-reports", |s| {
        s.role = Role::CourierAdmin;
        agency_ops::seed_scene_data(s);
        s.selected = 5;
    }),
    ("courier-administration", |s| {
        s.role = Role::CourierAdmin;
        agency_ops::seed_scene_data(s);
        s.selected = 6;
    }),
    ("merchant", |s| { merchant_scene(s, 0); }),
    ("merchant-setup", |s| {
        s.role = Role::Negocio;
        s.account = Some(auth::Session {
            email: "negocio@lumon.cr".to_string(),
            role: Role::Negocio,
        });
    }),
    ("merchant-catalog", |s| {
        merchant_scene(s, 2);
    }),
    ("merchant-promos", |s| {
        let idx = merchant_scene(s, 3);
        merchant::open_new_promo(s, idx);
        if let Some(draft) = s.merchant.promo_draft.as_mut() {
            draft.code.replace_text("BARRIO10");
            draft.value.replace_text("10");
            draft.min_order.replace_text("5000");
        }
        merchant::save_promo(s);
    }),
    ("merchant-hours", |s| {
        let idx = merchant_scene(s, 5);
        merchant::ensure_hours(s, idx);
        merchant::toggle_day(s, idx, 0);
    }),
    ("merchant-locations", |s| {
        merchant_scene(s, 6);
    }),
    ("merchant-team", |s| {
        let idx = merchant_scene(s, 7);
        merchant::open_team_form(s);
        if let Some(draft) = s.merchant.team_draft.as_mut() {
            draft.name.replace_text("María Fernández");
            draft.role = merchant::TeamRole::Manager;
        }
        merchant::save_team_member(s, idx);
    }),
    ("merchant-analytics", |s| {
        merchant_scene(s, 8);
    }),
    ("location", |s| location::open_modal(s)),
    ("product", |s| s.product_view = Some(ProductView::new(42))),
    ("cart", |s| {
        s.cart = vec![
            CartItem {
                product_idx: 0,
                product_id: String::new(),
                qty: 2,
                choices: Vec::new(),
                unit_price: catalog::products()[0].price,
            },
            CartItem {
                product_idx: 42,
                product_id: String::new(),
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
            product_id: String::new(),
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
            product_id: String::new(),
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
            service_fee: 0,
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
            product_id: String::new(),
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
            service_fee: 0,
            total: product.price,
        };
        s.orders = vec![order.clone()];
        s.order_seq = 1;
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
    ("landing", |s| {
        s.landing = true;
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

#[cfg(not(test))]
const SCENES: &[(&str, fn(&mut State))] = &[];

/// Update-service hook: a signed manifest check can set `State::update_available`
/// before the first frame; the env flag keeps the prompt reproducible in dev.
fn update_available_on_launch() -> bool {
    crate::dev_env::var_os("LUMON_UPDATE_AVAILABLE").is_some_and(|value| !value.is_empty())
}

/// Debug-build-only visual overrides for design exploration screenshots.
/// `dev_env` is inert in release builds; nothing here is persisted.
fn apply_dev_visuals(s: &mut State) {
    if let Some(screen) = crate::dev_env::var("LUMON_DEV_SCREEN") {
        match screen.trim().to_ascii_lowercase().as_str() {
            "landing" => {
                s.landing = true;
                s.onboarding = false;
                s.auth.open = false;
            }
            "onboarding" => {
                s.landing = false;
                s.onboarding = true;
            }
            "home" | "app" => {
                s.landing = false;
                s.onboarding = false;
                s.auth.open = false;
                s.selected = 0;
                s.home_catalog = false;
            }
            "catalog" | "home-catalog" => {
                s.landing = false;
                s.onboarding = false;
                s.auth.open = false;
                s.selected = 0;
                s.home_catalog = true;
            }
            "settings" | "ajustes" => {
                s.landing = false;
                s.onboarding = false;
                s.auth.open = false;
                s.selected = 4;
            }
            "onboarding" => {
                s.landing = false;
                s.onboarding = true;
                s.auth.open = false;
                s.selected = 0;
            }
            "auth" | "signin" => {
                s.landing = false;
                s.onboarding = false;
                s.auth.open = true;
                s.auth.screen = crate::auth::Screen::SignIn;
            }
            "register" => {
                s.landing = false;
                s.onboarding = false;
                s.auth.open = true;
                s.auth.screen = crate::auth::Screen::Register;
            }
            "location-setup" | "location" => {
                s.landing = false;
                s.onboarding = false;
                s.auth.open = false;
                s.selected = 0;
                s.user_location = None;
                s.location_setup = true;
                s.location_setup_map_open = false;
                s.location_draft = crate::location::LocationDraft::default();
            }
            "location-setup-map" | "location-map" => {
                s.landing = false;
                s.onboarding = false;
                s.auth.open = false;
                s.selected = 0;
                s.user_location = None;
                s.location_setup = true;
                s.location_setup_map_open = true;
                s.location_draft = crate::location::LocationDraft::default();
            }
            other => {
                if let Ok(index) = other.parse::<usize>() {
                    s.landing = false;
                    s.onboarding = false;
                    s.auth.open = false;
                    s.selected = index;
                }
            }
        }
    }
    if let Some(section) = crate::dev_env::var("LUMON_DEV_SETTINGS_SECTION")
        && let Ok(index) = section.trim().parse::<usize>()
    {
        s.settings_section = index.min(12);
    }
    if let Some(theme) = crate::dev_env::var("LUMON_DEV_THEME") {
        match theme.trim().to_ascii_lowercase().as_str() {
            "mono" | "monocromo" | "carbon" | "carbón" => s.set_theme_style(theme::ThemeStyle::Mono),
            "color" | "crema" => s.set_theme_style(theme::ThemeStyle::Color),
            "emerald" | "esmeralda" | "matcha" | "oliva" => s.set_theme_style(theme::ThemeStyle::Emerald),
            "sunset" | "atardecer" | "terracota" => s.set_theme_style(theme::ThemeStyle::Sunset),
            "violet" | "violeta" | "cafe" | "café" => s.set_theme_style(theme::ThemeStyle::Violet),
            "cobalt" | "cobalto" | "azul" | "ultramar" | "blue" => s.set_theme_style(theme::ThemeStyle::Cobalt),
            "gray" | "grey" | "gris" | "neutral" | "neutro" | "blanco" | "negro" | "byn" => {
                s.set_theme_style(theme::ThemeStyle::Gray)
            }
            _ => {}
        }
    }
    if let Some(accent) = crate::dev_env::var("LUMON_DEV_ACCENT") {
        if let Some(accent) = theme::AccentStyle::from_key(&accent) {
            s.set_accent(accent);
        }
    }
    if let Some(appearance) = crate::dev_env::var("LUMON_DEV_APPEARANCE") {
        match appearance.trim().to_ascii_lowercase().as_str() {
            "dark" | "oscuro" => s.set_appearance(theme::Appearance::Dark),
            "light" | "claro" => s.set_appearance(theme::Appearance::Light),
            "system" | "sistema" => s.set_appearance(theme::Appearance::System),
            _ => {}
        }
    }
    let dev_flag = |name: &str| -> Option<bool> {
        crate::dev_env::var(name).map(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "on" | "si" | "sí"
            )
        })
    };
    if let Some(v) = dev_flag("LUMON_DEV_AURORA") {
        s.experimental_aurora = v;
    }
    if let Some(v) = dev_flag("LUMON_DEV_GLASS") {
        s.experimental_glass = v;
    }
    if let Some(v) = dev_flag("LUMON_DEV_METAL") {
        s.experimental_metal = v;
    }
    if let Some(v) = dev_flag("LUMON_DEV_WOW") {
        s.experimental_wow = v;
    }
    if let Some(v) = dev_flag("LUMON_DEV_HUD") {
        s.developer_hud = v;
    }
    if crate::dev_env::var("LUMON_DEV_REDUCE_MOTION").is_some() {
        s.reduce_motion = true;
    }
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

/// Ambient (unsteered) animations are paced at 60 fps while unfocused windows
/// drop to 15 Hz. Rune's steered pacing lifts the ambient cap immediately for
/// pointer, wheel, key and touch input and holds the display refresh rate while
/// scrolling, dragging or navigating — 120 Hz on 120 Hz displays, 60 Hz on 60 Hz
/// panels — so interaction follows the monitor while idle atmosphere stays
/// capped at 60 fps.
const AMBIENT_FPS: f32 = 60.0;
const UNFOCUSED_FPS: f32 = 15.0;

fn main() {
    if updater::early_lifecycle() == updater::Lifecycle::Exit {
        return;
    }
    if !rune::is_headless() && updater::bridge_if_needed() {
        return;
    }
    #[cfg(target_os = "windows")]
    rune::set_app_icon_resource(1);
    #[cfg(not(target_os = "windows"))]
    let _ = rune::set_app_icon(include_bytes!("../assets/icons/lumon-app-icon-512.png").to_vec());

    if !rune::is_headless() {
        shell_identity::register();
        rune::url_schemes(["pymeshub"]);
        // Debug builds may run a second preview instance alongside another
        // installed/dev copy; release builds keep the fixed single-instance id.
        let instance = dev_env::var("LUMON_INSTANCE_ID")
            .unwrap_or_else(|| "lumon-desktop".to_string());
        if !rune::single_instance(&instance) {
            return;
        }
    }

    // Explicit rendering policy: start on the CPU painter, hand over to a
    // hardware GPU in the background, and stay on CPU on GPU-less machines
    // (Rune's Auto avoids WARP-only handover). "Solo CPU" in Ajustes persists
    // `renderer=cpu` and selects CpuFirst::Only on the next launch. The
    // `RUNE_CPU_FIRST` env override still wins inside Rune for diagnostics.
    let cpu_first = if rune::is_headless() {
        rune::CpuFirst::Auto
    } else {
        match persistence::startup_renderer_mode() {
            persistence::RendererMode::Auto => rune::CpuFirst::Auto,
            persistence::RendererMode::CpuOnly => rune::CpuFirst::Only,
        }
    };

    let startup_font = if rune::is_headless() {
        fonts::DEFAULT_FONT_FAMILY.to_string()
    } else {
        persistence::startup_font_family()
    };
    let startup_family: &'static str =
        Box::leak(fonts::css_family(&startup_font).into_boxed_str());

    let app = rune::App::new(AppSpec::<State> {
        min_size: Some((960.0, 600.0)),
        scenes: SCENES,
        fonts: BUNDLED_FONTS,
        families: (startup_family, startup_family),
        setup: Some(|s, waker| {
            s.diagnostics.connect(waker.clone());
            s.photos = Some(Photos::load(waker));
            // Headless snapshots and scripted runs must start from a clean
            // state; interactive launches restore the saved preferences.
            if !std::env::args().any(|arg| arg == "--snap" || arg == "--script") {
                persistence::load_into(s);
            }
            // Interactive launches require an authenticated account; headless
            // snapshots/scripts keep deterministic scene state. Interactive runs
            // also connect to the LUMON API backend.
            if !rune::is_headless() {
                cloud::install_tls();
                s.cloud.enable();
                auth::load_into(s);
                s.landing = true;
                apply_dev_visuals(s);
                cloud::startup(s);
                fleet_node::startup(s);
                updater::confirm_launch();
                updater::startup(s);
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
            let landing = landing::advance_auto_entry(s, t, tx);
            let c = agency::advance(s, t, tx);
            let d = cloud::poll(s, tx);
            let f = fleet_node::poll(s, tx);
            cloud::ensure_map(s);
            let g = updater::poll(s, tx);
            let h = diagnostics::poll(s);
            if !rune::is_headless() {
                persistence::poll_autosave(s, tx);
            }
            a || b || landing || c || d || f || g || h
        }),
        on_key: Some(on_key),
        ..AppSpec::new("Lumon", (1280.0, 800.0), State::default, view::view)
    })
    .settle_ready(Duration::from_secs(5), |s| s.photos_ready())
    .rest_after(Duration::from_secs(60))
    .ambient_fps(AMBIENT_FPS)
    .unfocused_fps(UNFOCUSED_FPS)
    .on_frame_encoded(diagnostics::record_frame)
    .prewarm_shaders(rune_fx::shader_specs())
    .on_quit(|s, _| {
        if !rune::is_headless() {
            persistence::autosave(s);
        }
    })
    .on_rest(|s, _tx| {
        if let Some(photos) = s.photos.as_mut() {
            photos.trim_idle();
        }
        false
    })
    .on_memory_warning(|s, _tx| {
        if let Some(photos) = s.photos.as_mut() {
            photos.trim_all();
        }
        false
    })
    .titlebar(Titlebar::new(view::TITLEBAR_H))
    .cpu_first(cpu_first)
    .compositor(transition::HotSwapCompositor::new())
    .on_open_url(cloud::on_open_url);
    if rune::is_headless() {
        app.run();
    } else {
        let handle = app.handle();
        app.on_ready(move |_| {
            // Register the deep-link handler for this executable so the browser's
            // OAuth/passkey return reaches the running app on Windows.
            if updater::should_register_url_scheme() {
                let _ = handle.register_url_scheme("pymeshub");
            }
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
            rt.find("hot-swap-transition").is_none(),
            "normal navigation must not capture the whole window"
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
        assert!(rt.find("hot-swap-transition").is_some());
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
        assert!(dismiss_rt.find("hot-swap-transition").is_none());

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
        let cat_count = cats.len();
        assert!(cat_count > 1, "fixture must expose more than one category");
        assert!(cats.iter().all(|(_, count, _)| *count > 0));
        assert_eq!(cats.iter().map(|(_, c, _)| *c).sum::<usize>(), catalog::products().len());

        let mut rt = Runtime::new(catalog_state(), view::view, (1280.0, 800.0), env);
        rt.frame(0.0);
        assert_eq!(rt.state.category, 0);
        assert!(rt.find("cat-1").is_some());
        assert!(
            rt.find(&format!("cat-{}", cat_count + 1)).is_none(),
            "only the fixture's product categories exist"
        );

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
        let mut rt = Runtime::new(catalog_state(), view::view, (1280.0, 800.0), env);
        rt.frame(0.0);
        assert!(rt.find("panel-right").is_none(), "no chat without an active order");
        assert!(rt.find("composer").is_none());
        assert!(rt.find("panel-left").is_some());

        let busy = State {
            active_order: Some(ActiveOrder),
            ..catalog_state()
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
        // Without a signed-in cloud session the payment step explains why it cannot proceed.
        assert!(rt.state.flow.as_ref().unwrap().prepare_error.is_some());
        assert!(rt.state.orders.is_empty());

        // Simulate the API confirming the synced cart, a selected SINPE receipt, and the choice
        // so the Review step can be exercised without network access in this unit test.
        rt.update(|state, _tx| {
            let flow = state.flow.as_mut().unwrap();
            flow.prepared = Some(shop::PreparedCheckout {
                business_id: "biz_test".to_string(),
                business_name: catalog::products()[42].business.to_string(),
                location_id: Some("loc_test".to_string()),
                address_id: None,
                quote_id: None,
                total_minor: catalog::products()[42].price + 400,
                subtotal_minor: catalog::products()[42].price + 400,
                delivery_fee_minor: 0,
                sinpe_recipient: Some("Negocio".to_string()),
                sinpe_phone: Some("+50688888888".to_string()),
                sinpe_available: true,
                cash_locked: false,
                cash_required: 10,
                confirmed_sinpe: 0,
                wait_ms: 0,
                prepared_at_ms: 0,
                address_summary: None,
            });
            flow.preparing = false;
            flow.prepare_error = None;
            flow.receipt = Some(shop::ReceiptProof {
                file_name: "comprobante.png".to_string(),
                mime_type: "image/png".to_string(),
                base64: "AAAA".to_string(),
            });
        });
        rt.frame(1.0 / 60.0);
        rt.click("pay-next");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.flow.as_ref().unwrap().step, shop::Step::Review);
        press(&mut rt, "order-confirm");
        // Without the cloud session no local LM- order is invented: the user stays on Review
        // with an explanation and the cart intact.
        assert_eq!(rt.state.flow.as_ref().unwrap().step, shop::Step::Review);
        assert!(rt.state.flow.as_ref().unwrap().submit_error.is_some());
        assert!(rt.state.orders.is_empty());
        assert!(!rt.state.cart.is_empty());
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
        let mut rt = Runtime::new(catalog_state(), view::view, (1280.0, 800.0), env);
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

        // Courier admin has 8 sections: Panel, Couriers, Entregas,
        // Invitaciones, Incidentes, Reportes, Administración, Ajustes.
        assert!(rt.find("nav-3").is_some());
        assert!(rt.find("nav-7").is_some());
        assert!(rt.find("nav-8").is_none());
        press(&mut rt, "nav-7");
        assert_eq!(rt.state.selected, 7);
        assert!(rt.find("settings-scroll").is_some(), "Ajustes is slot 7");
        assert!(rt.find("settings-page").is_some());
        assert!(rt.find("profile-chip").is_none(), "settings has its own nav");
        press(&mut rt, "settings-back");
        assert_eq!(rt.state.selected, 0, "back returns to the app");

        let (x, y) = rt.find("profile-chip").expect("profile chip rendered");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.role, Role::Negocio);
        assert!(rt.find("business-0").is_none(), "no marketplace in Negocio");
        assert!(
            rt.find("merchant-sign-in").is_some(),
            "Negocio requires an owner"
        );
        // Negocio has 5 sections.
        assert!(rt.find("nav-4").is_some());
    }

    /// Catalog-mode state for tests that exercise the classic Home feed.
    fn catalog_state() -> State {
        State {
            home_catalog: true,
            ..State::default()
        }
    }

    fn press(rt: &mut Runtime<State>, key: &str) {
        // `click` resolves the visible point inside ancestor clips, so pills inside
        // the home scroll can be pressed even when only partly in view.
        rt.click(key);
    }

    fn open_settings_section(rt: &mut Runtime<State>, idx: usize) {
        rt.click(&format!("settings-nav-{idx}"));
        rt.frame(1.0 / 60.0);
    }

    fn scroll_home(rt: &mut Runtime<State>, dy: f32) {
        rt.set_wheel_glide(false);
        rt.wheel(640.0, 400.0, dy);
        for _ in 0..4 {
            rt.frame(1.0 / 60.0);
        }
    }

    #[test]
    fn app_pacing_targets_60_fps_ambient_and_15_hz_unfocused() {
        assert_eq!(super::AMBIENT_FPS, 60.0);
        assert_eq!(super::UNFOCUSED_FPS, 15.0);
        assert!(
            diagnostics::live_fps().is_none(),
            "no drawn-frame window exists in headless tests"
        );
    }

    #[test]
    fn horizontal_rails_scroll_by_wheel_drag_and_arrow_controls() {
        let mut rt = Runtime::new(catalog_state(), view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        rt.set_wheel_glide(false);
        assert!(rt.find("categories-nav-prev").is_some());
        assert!(rt.find("categories-nav-next").is_some());
        assert!(rt.find("business-grid-nav").is_some());
        let (before_x, _) = rt.find("cat-all").expect("first category rendered");
        press(&mut rt, "categories-nav-next");
        rt.frame(1.0 / 60.0);
        let after_x = rt.find("cat-all").map(|(x, _)| x);
        assert!(
            after_x.is_none_or(|x| x < before_x - 20.0),
            "next arrow advances rail: before={before_x} after={after_x:?}"
        );
        for _ in 0..3 {
            press(&mut rt, "categories-nav-prev");
            rt.frame(1.0 / 60.0);
        }
        let (back_x, _) = rt.find("cat-all").expect("prev arrow returns to start");
        assert!(
            (back_x - before_x).abs() < 24.0,
            "prev arrow returns near start: before={before_x} back={back_x}"
        );

        // Discrete mouse wheel over the rail scrolls horizontally and is not
        // swallowed by the outer vertical home scroller.
        let (cx, cy) = rt.find("categories").expect("categories rail");
        rt.wheel_event(rune::WheelEvent::new(0.0, -40.0).at(cx, cy));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let wheel_x = rt.find("cat-all").map(|(x, _)| x);
        assert!(
            wheel_x.is_none_or(|x| x < before_x - 5.0),
            "wheel scrolls rail horizontally: before={before_x} after={wheel_x:?}"
        );
        press(&mut rt, "categories-nav-prev");
        rt.frame(1.0 / 60.0);

        // Precise trackpad vertical swipe over the rail is translated to
        // horizontal scroll (dx == 0).
        let mut ev = rune::WheelEvent::new(0.0, -30.0).at(cx, cy);
        ev.precise = true;
        rt.wheel_event(ev);
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let track_x = rt.find("cat-all").map(|(x, _)| x);
        assert!(
            track_x.is_none_or(|x| x < before_x - 5.0),
            "trackpad vertical swipe translates to horizontal: before={before_x} after={track_x:?}"
        );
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
        let mut state = catalog_state();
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
                    product_id: String::new(),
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
            service_fee: 0,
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
        open_settings_section(&mut rt, 6);
        press(&mut rt, "settings-clear-session");
        assert!(rt.find("settings-reset-dialog").is_some());
        press(&mut rt, "settings-reset-cancel");
        assert!(!rt.state.favorites.is_empty());
        assert!(rt.state.disclosure.confirmation.is_none());
        press(&mut rt, "settings-clear-session");
        press(&mut rt, "settings-confirm-reset");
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
                ..catalog_state()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        open.frame(0.0);
        assert!(open.find("hero-photo").is_none(), "photo pane hidden with chat");
        assert!(open.find("hero-cta").is_some(), "CTA stays visible");
        assert!(open.find("hero-next").is_some(), "carousel arrows stay visible");

        let mut plain = Runtime::new(catalog_state(), view::view, (1280.0, 800.0), env_dark());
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
                font_family: "Inter".to_string(),
                user_location: Some(location::UserLocation {
                    label: "Casa".to_string(),
                    lat: 9.9912,
                    lng: -83.0341,
                }),
                sort: 1,
                explore_distance: 2,
                favorites: vec![4],
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        open_settings_section(&mut rt, 6);
        assert!(rt.find("settings-reset-prefs").is_some());
        press(&mut rt, "settings-reset-prefs");
        press(&mut rt, "settings-confirm-reset");
        assert_eq!(rt.state.theme_style, theme::ThemeStyle::Mono);
        assert_eq!(rt.state.appearance, theme::Appearance::System);
        assert!(!rt.state.reduce_motion);
        assert_eq!(rt.state.font_family, fonts::DEFAULT_FONT_FAMILY);
        assert!(rt.state.user_location.is_none());
        assert_eq!(rt.state.explore_distance, 0);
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
    fn settings_accent_picker_switches_persists_and_resets() {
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
        assert!(
            rt.find("accent-terracota").is_none(),
            "accent options live in the dropdown, not inline"
        );
        press(&mut rt, "settings-accent-dropdown");
        for key in [
            "accent-terracota",
            "accent-cobre",
            "accent-cayena",
            "accent-azafran",
            "accent-oliva",
            "accent-vino",
            "accent-cobalto",
            "accent-gris",
        ] {
            assert!(rt.find(key).is_some(), "{key} rendered in Ajustes");
        }
        press(&mut rt, "accent-cobre");
        assert_eq!(rt.state.accent, theme::AccentStyle::Cobre);
        press(&mut rt, "settings-accent-dropdown");
        press(&mut rt, "accent-cobalto");
        assert_eq!(rt.state.accent, theme::AccentStyle::Cobalt);
        rt.frame(1.0 / 60.0);
        let encoded = persistence::encode(&rt.state);
        assert!(encoded.contains("accent=cobalto"));
        let mut loaded = State::default();
        persistence::apply_text(&mut loaded, &encoded);
        assert_eq!(loaded.accent, theme::AccentStyle::Cobalt);
        press(&mut rt, "settings-accent-dropdown");
        press(&mut rt, "accent-gris");
        assert_eq!(rt.state.accent, theme::AccentStyle::Gray);
        assert_eq!(
            theme::AccentStyle::from_key("gray"),
            Some(theme::AccentStyle::Gray)
        );
        let mut invalid = State {
            accent: theme::AccentStyle::Oliva,
            ..State::default()
        };
        persistence::apply_text(&mut invalid, "accent=neon\n");
        assert_eq!(invalid.accent, theme::AccentStyle::Oliva);
        press(&mut rt, "settings-reset-theme");
        assert_eq!(rt.state.accent, theme::AccentStyle::Terracota);
    }

    #[test]
    fn palette_sets_named_accent() {
        let mut rt = Runtime::new(
            State {
                command_open: true,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.state.command_query.replace_text("usar acento cobre");
        rt.frame(0.0);
        assert!(rt.find("cmd-0").is_some(), "accent action rendered");
        press(&mut rt, "cmd-0");
        assert_eq!(rt.state.accent, theme::AccentStyle::Cobre);
        assert!(!rt.state.command_open);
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
        assert!(rt.find("settings-theme-dropdown").is_some());
        assert!(rt.find("theme-mono").is_none());
        assert!(rt.find("appearance-dark").is_some());
        assert_eq!(rt.state.theme_style, theme::ThemeStyle::Mono);
        assert_eq!(rt.state.appearance, theme::Appearance::System);

        press(&mut rt, "settings-theme-dropdown");
        press(&mut rt, "theme-color");
        assert_eq!(rt.state.theme_style, theme::ThemeStyle::Color);
        press(&mut rt, "appearance-dark");
        assert_eq!(rt.state.appearance, theme::Appearance::Dark);
        press(&mut rt, "settings-theme-dropdown");
        press(&mut rt, "theme-mono");
        assert_eq!(rt.state.theme_style, theme::ThemeStyle::Mono);
        press(&mut rt, "appearance-light");
        assert_eq!(rt.state.appearance, theme::Appearance::Light);
    }

    #[test]
    fn settings_font_picker_lists_applies_filters_and_resets() {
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
        assert!(rt.find("settings-font-row").is_some());
        assert!(rt.find("settings-font-open").is_some());
        assert_eq!(rt.state.font_family, fonts::DEFAULT_FONT_FAMILY);

        press(&mut rt, "settings-font-open");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("settings-font-dialog").is_some());
        assert!(rt.find("settings-font-search").is_some());
        assert!(rt.find("settings-font-variants").is_some());
        assert!(rt.find("settings-font-option-0").is_some());
        assert!(rt.find("settings-font-option-1").is_some());
        press(&mut rt, "settings-font-option-1");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.font_family, "OpenMono");
        assert!(!rt.state.font_picker_open);
        assert!(rt.find("settings-font-dialog").is_none());

        press(&mut rt, "settings-font-open");
        rt.frame(1.0 / 60.0);
        rt.update(|state, _| state.font_query.replace_text("fuente-que-no-existe"));
        rt.frame(1.0 / 60.0);
        assert!(rt.find("settings-font-empty").is_some());
        rt.update(|state, _| state.font_query.replace_text("Inter"));
        rt.frame(1.0 / 60.0);
        press(&mut rt, "settings-font-option-0");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.font_family, "Inter");

        press(&mut rt, "settings-font-open");
        rt.frame(1.0 / 60.0);
        press(&mut rt, "settings-font-default");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.font_family, fonts::DEFAULT_FONT_FAMILY);
        assert!(!rt.state.font_picker_open);
        assert!(rt.find("settings-font-dialog").is_none());
    }

    #[test]
    fn settings_page_has_inner_nav_sections_search_and_back() {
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
        assert!(rt.find("settings-page").is_some());
        assert!(rt.find("settings-nav").is_some());
        assert!(rt.find("settings-back").is_some());
        assert!(rt.find("settings-search").is_some());
        assert!(rt.find("settings-theme-card").is_some());
        assert!(rt.find("settings-map-card").is_none());
        for idx in 0..11 {
            assert!(
                rt.find(&format!("settings-nav-{idx}")).is_some(),
                "settings nav {idx}"
            );
        }

        press(&mut rt, "settings-nav-1");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.settings_section, 1);
        assert!(rt.find("settings-map-card").is_some());
        assert!(rt.find("settings-theme-card").is_none());

        press(&mut rt, "settings-nav-4");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("settings-security-card").is_some());

        rt.update(|state, _| state.settings_query.replace_text("passkeys"));
        rt.frame(1.0 / 60.0);
        assert!(rt.find("settings-security-card").is_some());
        assert!(rt.find("settings-nav-1").is_none());

        rt.update(|state, _| state.settings_query.replace_text("sqlcipher"));
        rt.frame(1.0 / 60.0);
        assert!(rt.find("settings-nav-10").is_some());
        assert!(rt.find("settings-protection-card").is_some());
        assert!(rt.find("settings-protection-row").is_some());

        rt.update(|state, _| state.settings_query.replace_text("zzzz-no-existe"));
        rt.frame(1.0 / 60.0);
        assert!(rt.find("settings-empty").is_some());
        assert!(rt.find("settings-nav-empty").is_some());

        rt.update(|state, _| state.settings_query.replace_text(""));
        rt.frame(1.0 / 60.0);
        press(&mut rt, "settings-nav-0");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("settings-theme-card").is_some());

        press(&mut rt, "settings-back");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.selected, 0);
        assert!(rt.find("settings-page").is_none());
        assert!(rt.find("nav-4").is_some(), "global sidebar returns");
    }

    #[test]
    fn settings_cifrado_section_shows_all_protection_options() {
        let mut rt = courier_runtime(7, false);
        rt.update(|state, _| state.settings_section = 10);
        rt.frame(1.0 / 60.0);
        assert!(rt.find("settings-nav-10").is_some());
        assert!(rt.find("settings-protection-card").is_some());
        assert!(rt.find("settings-protection-open").is_some());

        rt.update(|state, _| {
            state.fleet.config_error = Some("sin conexión".to_string());
            state.fleet.db_encrypted = Some(false);
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-security-card").is_some());
        assert!(rt.find("agency-security-enable").is_some());

        rt.update(|state, _| state.fleet.db_encrypted = Some(true));
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-security-badge").is_some());
        assert!(rt.find("agency-security-disable").is_some());

        rt.update(|state, _| {
            state.fleet.db_encrypted = None;
            state.agency.admin_security_key_missing = true;
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-security-key-missing").is_some());
        assert!(rt.find("agency-security-retry").is_some());
        assert!(rt.find("agency-security-fresh").is_some());

        rt.update(|state, _| {
            state.agency.admin_security_key_missing = false;
            state.agency.admin_security_error = Some("No se pudo proteger.".to_string());
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-security-error").is_some());
        assert!(rt.find("agency-security-retry").is_some());
    }

    #[test]
    fn settings_renderer_card_switches_auto_and_cpu_only() {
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
        open_settings_section(&mut rt, 2);
        assert!(rt.find("settings-renderer-card").is_some());
        assert!(rt.find("settings-renderer-status").is_some());
        assert!(rt.find("settings-render-auto").is_some());
        assert!(rt.find("settings-render-cpu").is_some());
        assert_eq!(rt.state.renderer_mode, persistence::RendererMode::Auto);

        press(&mut rt, "settings-render-cpu");
        assert_eq!(rt.state.renderer_mode, persistence::RendererMode::CpuOnly);
        press(&mut rt, "settings-render-auto");
        assert_eq!(rt.state.renderer_mode, persistence::RendererMode::Auto);

        assert_eq!(settings::renderer_status_label(None), "CPU (sin GPU)");
        let mut gpu = rune::AdapterInfo::new(
            rune::DeviceType::DiscreteGpu,
            rune::wgpu::Backend::Dx12,
        );
        gpu.name = "NVIDIA Test".into();
        assert_eq!(
            settings::renderer_status_label(Some(&gpu)),
            "GPU · NVIDIA Test"
        );
        let mut software = rune::AdapterInfo::new(rune::DeviceType::Cpu, rune::wgpu::Backend::Dx12);
        software.name = "Microsoft Basic Render Driver".into();
        assert!(
            settings::renderer_status_label(Some(&software)).starts_with("GPU software · ")
        );
    }

    #[test]
    fn settings_personalization_toggle_and_clear_controls_work() {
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
        open_settings_section(&mut rt, 9);
        assert!(rt.find("settings-personalization-card").is_some());
        assert!(!rt.state.personalization.learning_enabled);
        press(&mut rt, "settings-personalization-toggle");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.personalization.learning_enabled);
        let event = crate::personalization::InteractionEvent {
            account: "cliente@lumon.cr".into(),
            request_id: "req-1".into(),
            product_id: "product-1".into(),
            kind: crate::personalization::InteractionKind::View,
            occurred_at: 100,
        };
        assert!(rt.state.personalization.record(event, 100));
        press(&mut rt, "settings-personalization-clear");
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.personalization.learning_enabled);
        assert!(rt.state.personalization.events.is_empty());
    }

    #[test]
    fn settings_updates_card_renders_and_toggles_auto_check() {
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
        open_settings_section(&mut rt, 3);
        assert!(rt.find("settings-update-card").is_some());
        assert!(rt.find("settings-check-updates").is_some());
        assert!(rt.find("settings-auto-update").is_some());
        assert!(rt.state.updater.auto_check);
        press(&mut rt, "settings-auto-update");
        assert!(!rt.state.updater.auto_check);
        press(&mut rt, "settings-auto-update");
        assert!(rt.state.updater.auto_check);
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
        for (key, expected) in [
            ("theme-emerald", theme::ThemeStyle::Emerald),
            ("theme-sunset", theme::ThemeStyle::Sunset),
            ("theme-violet", theme::ThemeStyle::Violet),
            ("theme-cobalt", theme::ThemeStyle::Cobalt),
            ("theme-gray", theme::ThemeStyle::Gray),
        ] {
            press(&mut rt, "settings-theme-dropdown");
            assert!(rt.find(key).is_some(), "{key} option rendered");
            press(&mut rt, key);
            assert_eq!(rt.state.theme_style, expected);
        }
        press(&mut rt, "settings-theme-dropdown");
        assert!(rt.find("theme-mono").is_some());
        assert!(rt.find("theme-gray").is_some());
        assert_eq!(theme::ThemeStyle::Mono.next(), theme::ThemeStyle::Color);
        assert_eq!(theme::ThemeStyle::Color.next(), theme::ThemeStyle::Emerald);
        assert_eq!(theme::ThemeStyle::Emerald.next(), theme::ThemeStyle::Sunset);
        assert_eq!(theme::ThemeStyle::Sunset.next(), theme::ThemeStyle::Violet);
        assert_eq!(theme::ThemeStyle::Violet.next(), theme::ThemeStyle::Cobalt);
        assert_eq!(theme::ThemeStyle::Cobalt.next(), theme::ThemeStyle::Gray);
        assert_eq!(theme::ThemeStyle::Gray.next(), theme::ThemeStyle::Mono);

        let encoded = persistence::encode(&rt.state);
        assert!(encoded.contains("theme_style=gray"));
        let mut loaded = State::default();
        persistence::apply_text(&mut loaded, &encoded);
        assert_eq!(loaded.theme_style, theme::ThemeStyle::Gray);
        for (alias, expected) in [
            ("theme_style=emerald", theme::ThemeStyle::Emerald),
            ("theme_style=atardecer", theme::ThemeStyle::Sunset),
            ("theme_style=esmeralda", theme::ThemeStyle::Emerald),
            ("theme_style=color", theme::ThemeStyle::Color),
            ("theme_style=cobalto", theme::ThemeStyle::Cobalt),
            ("theme_style=ultramar", theme::ThemeStyle::Cobalt),
            ("theme_style=azul", theme::ThemeStyle::Cobalt),
            ("theme_style=gray", theme::ThemeStyle::Gray),
            ("theme_style=gris", theme::ThemeStyle::Gray),
            ("theme_style=neutral", theme::ThemeStyle::Gray),
            ("theme_style=blanco", theme::ThemeStyle::Gray),
            ("theme_style=negro", theme::ThemeStyle::Gray),
        ] {
            let mut state = State::default();
            persistence::apply_text(&mut state, alias);
            assert_eq!(state.theme_style, expected, "{alias}");
        }
    }

    #[test]
    fn negocio_requires_an_owner_even_with_old_business_preferences() {
        let mut state = State::default();
        persistence::apply_text(&mut state, "negocio_business=1\n");
        state.role = Role::Negocio;
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        for i in 0..9 {
            press(&mut rt, &format!("nav-{i}"));
            assert!(rt.find("merchant-sign-in").is_some());
            assert!(rt.find("biz-pick-0").is_none());
            assert!(rt.find("mcatalog-grid").is_none());
        }
        press(&mut rt, "merchant-sign-in-button");
        assert!(rt.find("auth-dialog").is_some());
    }

    #[test]
    fn merchant_isolation_uses_identity_even_when_business_names_match() {
        let mut state = State::default();
        let first = merchant_scene(&mut state, 2);
        merchant::open_new(&mut state, first);
        let draft = state.merchant.draft.as_mut().unwrap();
        draft.name.replace_text("Producto privado");
        draft.price.replace_text("100");
        merchant::save(&mut state);
        let id = state.merchant.products[0].id;
        merchant::open_edit(&mut state, id);
        state.account.as_mut().unwrap().email = "other@example.test".into();
        assert_eq!(merchant::owned_business_index(&state), None);
        let draft = &mut state.merchant.business_draft;
        draft.name.replace_text("Mi negocio");
        draft.lat.replace_text("9.9907");
        draft.lng.replace_text("-83.0359");
        merchant::create_business(&mut state);
        let second = merchant::owned_business_index(&state).unwrap();
        assert_ne!(first, second);
        assert!(!merchant::owns_product(&state, catalog::product_base()));
        merchant::save(&mut state);
        merchant::close_form(&mut state);
        merchant::open_edit(&mut state, id);
        merchant::open_new(&mut state, first);
        merchant::open_new(&mut state, 0);
        assert!(state.merchant.draft.is_none());
        merchant::toggle_available(&mut state, id);
        merchant::delete(&mut state, id);
        assert!(state.merchant.products[0].available);
        state.selected = 2;
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("merchant-local-product-1").is_none());
        assert!(rt.find("merchant-business-search").is_none());
        assert!(rt.find("mcatalog-empty").is_some());
        press(&mut rt, "merchant-add-product-page");
        assert_eq!(rt.state.merchant.draft.as_ref().unwrap().business_idx, second);
    }

    #[test]
    fn merchant_home_priorities_open_relevant_sections() {
        let mut state = State::default();
        merchant_scene(&mut state, 0);
        state.cloud.order_queues[0].items.push(cloud::CloudOrderData {
            reference: "orden-prueba".into(),
            status: "PENDING".into(),
            headline: "Pedido de prueba".into(),
            total: 1000,
            item_count: 1,
            fulfilment: "PICKUP".into(),
            payment: "CASH".into(),
        });
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("negocio-priorities").is_some());
        assert!(rt.find("negocio-priority-orders").is_some());
        assert!(rt.find("negocio-priority-catalog").is_some());
        press(&mut rt, "negocio-priority-orders");
        assert_eq!(rt.state.selected, 1);
        press(&mut rt, "nav-0");
        rt.update(|state, _| merchant::toggle_business_paused(state));
        rt.frame(1.0 / 60.0);
        assert!(rt.find("negocio-priority-paused").is_some());
        press(&mut rt, "negocio-priority-paused");
        assert_eq!(rt.state.selected, 6);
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
        let mut state = State::default();
        merchant_scene(&mut state, 2);
        let mut rt = Runtime::new(
            state,
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("merchant-catalog-scroll").is_some());
        assert!(rt.find("mcatalog-empty").is_some());
        assert!(rt.find("mcatalog-grid").is_none());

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
        assert_eq!(rt.state.merchant.products.len(), 1);
        press(&mut rt, "merchant-delete-confirm-1");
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
        assert_eq!(local_biz, catalog::business_base());
        assert_eq!(
            catalog::businesses().len(),
            catalog::business_base() + 1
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

        let local_idx = catalog::product_base();
        assert_eq!(catalog::products().len(), local_idx + 1);
        assert_eq!(catalog::products()[local_idx].name, "Pan artesanal");
        assert_eq!(
            catalog::products()[local_idx].business,
            "Panadería La Marina"
        );
        assert!(index::search_products("pan artesanal").contains(&local_idx));
        // A change to another published product must not retarget a favorite.
        let mut second = rt.state.merchant.products[0].clone();
        second.id += 1;
        second.name = "Otro producto".into();
        rt.state.merchant.products.push(second);
        merchant::sync_catalog(&mut rt.state);
        rt.state.favorites.push(local_idx + 1);
        let first_id = rt.state.local_product_ids[0];
        merchant::toggle_available(&mut rt.state, first_id);
        assert_eq!(rt.state.favorites, vec![local_idx]);
        merchant::toggle_available(&mut rt.state, first_id);
        assert_eq!(rt.state.favorites, vec![local_idx + 1]);
        let mut restored = State::default();
        persistence::apply_text(&mut restored, &persistence::encode(&rt.state));
        assert_eq!(restored.favorites, rt.state.favorites);
        merchant::sync_catalog(&mut rt.state);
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
        press(&mut rt, "auth-password-visibility");
        assert!(rt.state.auth.reveal[0]);
        press(&mut rt, "auth-go-register");
        assert_eq!(rt.state.auth.reveal, [false; 2]);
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
        let mut state = State::default();
        merchant_scene(&mut state, 0);
        let mut rt = Runtime::new(
            state,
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
        let idx = merchant_scene(&mut state, 0);
        merchant::ensure_hours(&mut state, idx);
        merchant::toggle_day(&mut state, idx, 0);
        merchant::open_hours_edit(&mut state, idx, 0);
        if let Some(draft) = state.merchant.hours_draft.as_mut() {
            draft.from.replace_text("08:30");
            draft.to.replace_text("20:00");
        }
        merchant::save_hours_edit(&mut state);
        assert_eq!(merchant::hours_for(&state, idx)[0].from, "08:30");

        merchant::open_new_promo(&mut state, idx);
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
        merchant::save_team_member(&mut state, idx);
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
        let idx = merchant_scene(&mut state, 0);
        merchant::open_new_category(&mut state, idx);
        if let Some(draft) = state.merchant.category_draft.as_mut() {
            draft.name.replace_text("Casados");
        }
        merchant::save_category(&mut state);
        assert_eq!(state.merchant.categories.len(), 1);

        merchant::open_new(&mut state, idx);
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
        let base = catalog::product_base();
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
            business_idx: catalog::business_base(),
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
        merchant::sync_catalog(&mut state);
        let biz_idx = catalog::business_base();
        let product_idx = catalog::product_base();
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
                map_layer: map_tiles::MapLayer::Standard,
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
        assert_eq!(
            rt.state.merchant.map_zoom,
            (zoom_before + 1).min(rt.state.map_layer.max_display_zoom())
        );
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
    fn courier_admin_without_node_has_no_manual_actions_or_metrics() {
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
        assert!(rt.find("agency-empty").is_some());
        assert!(rt.find("agency-node-enable").is_some(), "one-click activation on panel");
        assert!(rt.find("agency-kpis").is_none(), "no invented metrics");
        assert!(rt.find("agency-map").is_none(), "no fake map pins");
        assert!(rt.find("agency-load-sample").is_none());
        assert!(rt.find("agency-add-first").is_none());
        assert!(rt.find("agency-rename-open").is_some(), "owner can rename agency");

        press(&mut rt, "nav-1");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-roster-empty").is_some());
        assert!(rt.find("agency-add-courier").is_none());
        assert!(rt.find("agency-roster-add-empty").is_none());
        assert!(rt.find("agency-roster-sample-empty").is_none());

        press(&mut rt, "nav-3");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-invites-empty").is_some());
        assert!(rt.find("agency-invites-new").is_none(), "no local invites");
    }

    #[test]
    fn sort_pills_change_product_sort() {
        let mut rt = Runtime::new(catalog_state(), view::view, (1280.0, 800.0), env_dark());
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
        let mut rt = Runtime::new(catalog_state(), view::view, (1280.0, 800.0), env_dark());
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
    fn home_search_resets_the_catalog_page_and_refocuses_after_clear() {
        let state = State {
            active_order: Some(ActiveOrder),
            explore_limit: 48,
            ..catalog_state()
        };
        let mut rt = Runtime::new(state, view::view, (960.0, 600.0), env_dark());
        rt.frame(0.0);
        press(&mut rt, "home-search-input");
        rt.paste("nachos");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.explore_limit, 24);
        assert!(rt.find("hero-cta").is_none());
        press(&mut rt, "search-clear");
        assert!(rt.state.search.text.is_empty());
        assert!(rt.find("hero-cta").is_some());
        rt.paste("pollo");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.search.text.as_str(), "pollo");
    }

    #[test]
    fn home_filter_changes_restart_explore_without_losing_the_layout() {
        let state = State {
            selected: 1,
            ..catalog_state()
        };
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        press(&mut rt, "explore-view-list");
        press(&mut rt, "explore-more");
        press(&mut rt, "nav-0");
        assert_eq!(rt.state.explore_limit, 48);
        press(&mut rt, "cat-1");
        press(&mut rt, "products-see-all");
        assert_eq!(rt.state.selected, 1);
        assert_eq!(rt.state.category, 1);
        assert_eq!(rt.state.explore_limit, explore::PAGE_SIZE);
        assert!(rt.state.disclosure.explore_list);
        assert!(rt.find("explore-active-cat").is_some());
    }

    #[test]
    fn home_category_shortcuts_keep_matching_thumbnails_and_the_business() {
        let state = State {
            business_filter: Some(0),
            only_favorites: true,
            favorites: vec![1, 12, 18, 42],
            explore_price: 2,
            explore_limit: 48,
            ..catalog_state()
        };
        let matches = state.results.products(&state);
        let categories = index::categories();
        let shortcuts: Vec<_> = categories
            .iter()
            .enumerate()
            .filter_map(|(i, info)| matches.category(info).map(|sample| (i + 1, sample)))
            .collect();
        assert_eq!(matches.category_total(), 2);
        assert_eq!(shortcuts.len(), 2);
        for (_, sample) in &shortcuts {
            assert_eq!(sample.count, 1);
            assert!([12, 18].contains(&sample.first_idx));
        }
        let (category, sample) = shortcuts[0];
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        press(&mut rt, &format!("cat-{category}"));
        assert_eq!(rt.state.category, category);
        assert_eq!(rt.state.business_filter, Some(0));
        assert_eq!(rt.state.explore_limit, explore::PAGE_SIZE);
        let filtered = rt.state.results.products(&rt.state);
        assert_eq!(filtered.visible.len(), sample.count);
        assert_eq!(filtered.visible[0].0, sample.first_idx);
        press(&mut rt, "cat-all");
        assert_eq!(rt.state.business_filter, Some(0));
        assert_eq!(rt.state.results.products(&rt.state).visible.len(), 2);
    }

    #[test]
    fn home_shortcuts_reveal_the_requested_picker_even_when_hidden() {
        for chat in [false, true] {
            for businesses in [false, true] {
                let mut state = State {
                    active_order: chat.then_some(ActiveOrder),
                    explore_filters_open: false,
                    ..catalog_state()
                };
                state.disclosure.filters = [true; 5];
                state.disclosure.explore_list = true;
                state.explore_biz_query.replace_text("anterior");
                let mut rt = Runtime::new(state, view::view, (960.0, 600.0), env_dark());
                rt.frame(0.0);
                let (link, target) = if businesses {
                    ("businesses-see-all", "explore-biz-query")
                } else {
                    ("categories-see-all", "explore-cat-all")
                };
                rt.update(move |_, tx| tx.scroll_center_in_instant("home-scroll", link));
                rt.frame(1.0 / 60.0);
                press(&mut rt, link);
                rt.frame(1.0 / 60.0);
                assert_eq!(rt.state.selected, 1);
                assert!(rt.find(target).is_some(), "{target}, chat={chat}");
                assert_eq!(rt.find("explore-grid").is_none(), chat);
                assert_eq!(rt.state.explore_filters_open, !chat);
                assert!(rt.state.disclosure.explore_list);
                if businesses {
                    assert!(rt.state.explore_biz_query.text.is_empty());
                    rt.paste("panaderia");
                    rt.frame(1.0 / 60.0);
                    assert_eq!(rt.state.explore_biz_query.text.as_str(), "panaderia");
                    assert!(rt.find("explore-biz-3").is_some());
                }
                if chat {
                    press(&mut rt, "explore-filters-toggle");
                    assert!(rt.find("explore-grid").is_some());
                    assert!(!rt.state.explore_filters_open);
                }
            }
        }
    }

    #[test]
    fn home_filter_reset_remains_reachable_in_the_smallest_chat_layout() {
        let mut state = State {
            business_filter: Some(0),
            explore_price: 2,
            active_order: Some(ActiveOrder),
            ..catalog_state()
        };
        state.search.replace_text("producto");
        let mut rt = Runtime::new(state, view::view, (960.0, 600.0), env_dark());
        for &font in BUNDLED_FONTS {
            let _ = rt.add_static_font(font);
        }
        rt.set_font_families("OpenMono", "OpenMono");
        rt.frame(0.0);
        let [x, _, w, _] = rt.presented("home-scroll").unwrap().0;
        let [chip, _, width, _] = rt.presented("clear-business-filter").unwrap().0;
        let [reset, _, button, _] = rt.presented("home-clear-active").unwrap().0;
        assert!(chip >= x && chip + width <= reset);
        assert!(reset + button <= x + w + 1.0);
        press(&mut rt, "home-clear-active");
        assert!(rt.find("home-active-filters").is_none());
        assert!(rt.find("hero-cta").is_some());
        rt.paste("nachos");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.search.text.as_str(), "nachos");
    }

    #[test]
    fn home_and_explore_keep_the_same_products_and_distance_order() {
        let origin = &catalog::businesses()[3];
        let mut state = State {
            selected: 1,
            explore_price: 2,
            explore_distance: 1,
            sort: 3,
            user_location: Some(location::UserLocation {
                label: "Prueba".to_owned(),
                lat: origin.lat,
                lng: origin.lng,
            }),
            ..catalog_state()
        };
        state.search.replace_text("producto");
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        let matches = rt.state.results.products(&rt.state);
        assert_eq!(matches.visible[0].0, 15);
        assert!(rt.find("explore-product-15").is_some());
        press(&mut rt, "nav-0");
        assert!(rt.find("product-15").is_some());
        assert!(rt.find("product-9").is_none(), "below the selected price");
        assert!(rt.find("home-active-price").is_some());
        assert!(rt.find("home-active-distance").is_some());
        assert!(rt.find("home-active-sort").is_some());
        press(&mut rt, "products-see-all");
        assert!(std::rc::Rc::ptr_eq(&matches, &rt.state.results.products(&rt.state)));
        assert!(rt.find("explore-product-15").is_some());
        press(&mut rt, "nav-0");
        press(&mut rt, "home-active-price");
        assert_eq!(rt.state.explore_price, 0);
        assert_eq!((rt.state.explore_distance, rt.state.sort), (1, 3));
        assert_eq!(rt.state.results.products(&rt.state).visible[0].0, 9);
        assert!(rt.find("product-9").is_some());
    }

    #[test]
    fn blocked_search_recovers_the_query_in_both_views_with_chat() {
        for selected in [0, 1] {
            let mut state = State {
                selected,
                active_order: Some(ActiveOrder),
                explore_price: 3,
                explore_limit: 48,
                sort: 2,
                only_favorites: true,
                ..catalog_state()
            };
            state.disclosure.explore_list = true;
            state.search.replace_text("nachos");
            let mut rt = Runtime::new(state, view::view, (960.0, 600.0), env_dark());
            rt.frame(0.0);
            let (empty, clear, item) = if selected == 0 {
                ("products-empty", "clear-filters", "product-2")
            } else {
                ("explore-empty", "explore-clear", "explore-product-2")
            };
            assert!(rt.find(empty).is_some());
            assert!(rt.find(item).is_none());
            press(&mut rt, clear);
            assert!(rt.find(item).is_some());
            assert!(rt.find(empty).is_none());
            assert_eq!(rt.state.search.text.as_str(), "nachos");
            assert!(!explore::has_product_filters(&rt.state));
            assert_eq!(rt.state.sort, 2);
            assert!(rt.state.disclosure.explore_list);
            assert_eq!(rt.state.explore_limit, explore::PAGE_SIZE);
            assert!(rt.find("composer").is_some());
        }
    }

    #[test]
    fn unmatched_search_clears_only_text_and_returns_keyboard_focus() {
        let mut state = State {
            selected: 1,
            explore_price: 1,
            business_filter: Some(4),
            ..State::default()
        };
        state.search.replace_text("zzzinexistente");
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        press(&mut rt, "explore-clear");
        assert!(rt.state.search.text.is_empty());
        assert_eq!(rt.state.explore_price, 1);
        assert_eq!(rt.state.business_filter, Some(4));
        rt.paste("nachos");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.search.text.as_str(), "nachos");
        assert!(rt.find("explore-product-2").is_some());
    }

    #[test]
    fn profile_change_drops_transient_discovery_filters_and_text() {
        let mut state = State {
            category: 1,
            business_filter: Some(4),
            explore_price: 1,
            explore_distance: 2,
            only_favorites: true,
            explore_limit: 48,
            sort: 2,
            ..State::default()
        };
        state.search.replace_text("nachos");
        state.explore_biz_query.replace_text("negocio");
        state.command_query.replace_text("tacos");
        state.storefront_query.replace_text("pollo");
        palette::record_search(&mut state, "nachos");
        state.disclosure.explore_list = true;
        state.set_role(Role::Negocio);
        state.set_role(Role::Cliente);
        assert!(!explore::has_product_filters(&state));
        assert!(state.recent_searches.is_empty());
        assert!(state.search.text.is_empty());
        assert!(state.command_query.text.is_empty());
        assert!(state.storefront_query.text.is_empty());
        assert!(state.explore_biz_query.text.is_empty());
        assert_eq!(state.explore_limit, explore::PAGE_SIZE);
        assert_eq!(state.sort, 2);
        assert!(!state.disclosure.explore_list);
    }

    #[test]
    fn hero_opens_the_full_catalog_even_after_filtering_in_explore() {
        let state = State {
            category: 1,
            business_filter: Some(0),
            only_favorites: true,
            explore_price: 2,
            explore_distance: 1,
            explore_limit: 48,
            sort: 1,
            ..catalog_state()
        };
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        press(&mut rt, "hero-secondary");
        assert_eq!(rt.state.selected, 1);
        assert_eq!(rt.state.category, 0);
        assert_eq!(rt.state.business_filter, None);
        assert!(!rt.state.only_favorites);
        assert_eq!((rt.state.explore_price, rt.state.explore_distance), (0, 0));
        assert_eq!(rt.state.explore_limit, explore::PAGE_SIZE);
        assert_eq!(rt.state.sort, 1);
        assert!(rt.find("explore-grid").is_some());
    }

    #[test]
    fn explore_layout_switch_keeps_the_page_and_product_actions() {
        let state = State { selected: 1, ..State::default() };
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        press(&mut rt, "explore-more");
        press(&mut rt, "fav-0");
        assert!(rt.state.favorites.contains(&0));
        assert!(rt.state.product_view.is_none());
        press(&mut rt, "explore-view-list");
        assert!(rt.state.disclosure.explore_list);
        assert_eq!(rt.state.explore_limit, 48);
        assert!(rt.find("explore-product-0").is_some());
        assert!(rt.find("quick-add-0").is_none());
        press(&mut rt, "explore-view-grid");
        assert_eq!(rt.state.explore_limit, 48);
        press(&mut rt, "quick-add-0");
        assert_eq!(rt.state.cart.len(), 1);
        assert_eq!(rt.state.cart[0].product_idx, 0);
        assert!(rt.state.product_view.is_none());

        // A configurable item must open its picker without adding a line.
        press(&mut rt, "explore-search-input");
        rt.paste("producto con opciones");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.explore_limit, 24);
        press(&mut rt, "quick-add-42");
        assert_eq!(rt.state.product_view.as_ref().unwrap().idx, 42);
        assert_eq!(rt.state.cart.len(), 1);
    }

    #[test]
    fn catalog_scroll_mounts_distant_products_on_demand_with_chat_open() {
        for (store, list) in [(false, false), (false, true), (true, false)] {
            let mut state = State {
                selected: 1,
                active_order: Some(ActiveOrder),
                explore_limit: 48,
                ..State::default()
            };
            state.disclosure.explore_list = list;
            let (viewport, prefix, last) = if store {
                state.open_storefront(0);
                let last = *index::business_products(0).last().unwrap();
                ("storefront-scroll", "storefront-product", last)
            } else {
                ("explore-results-scroll", "explore-product", 47)
            };
            let first_key = format!("{prefix}-0");
            let last_key = format!("{prefix}-{last}");
            let mut rt = Runtime::new(state, view::view, (960.0, 600.0), env_dark());
            rt.frame(0.0);
            assert!(rt.find(&first_key).is_some());
            assert!(rt.find(&last_key).is_none(), "{last_key} mounted at startup");
            rt.update(move |_, tx| tx.scroll_to_bottom_instant(viewport));
            for _ in 0..3 {
                rt.frame(1.0 / 60.0);
            }
            assert!(rt.find(&last_key).is_some(), "missing {last_key}, list={list}");
            assert!(rt.find(&first_key).is_none(), "{first_key} still mounted");
            press(&mut rt, &last_key);
            assert_eq!(rt.state.product_view.as_ref().unwrap().idx, last);
        }
    }

    #[test]
    fn explore_filters_combine_and_reset_without_changing_layout() {
        let mut state = State { selected: 1, ..State::default() };
        state.search.replace_text("prueba");
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        press(&mut rt, "explore-view-list");
        press(&mut rt, "explore-cat-1");
        press(&mut rt, "explore-biz-0");
        assert_eq!(rt.state.search.text.as_str(), "prueba");
        assert_eq!(rt.state.category, 1);
        assert_eq!(rt.state.business_filter, Some(0));
        press(&mut rt, "explore-cat-all");
        press(&mut rt, "explore-cat-1");
        assert_eq!(rt.state.business_filter, Some(0));
        press(&mut rt, "explore-filters-toggle");
        press(&mut rt, "explore-clear-active");
        assert!(rt.state.search.text.is_empty());
        assert_eq!(rt.state.category, 0);
        assert_eq!(rt.state.business_filter, None);
        assert!(rt.state.disclosure.explore_list);
        assert!(rt.find("explore-active-filters").is_none());
        press(&mut rt, "explore-product-0");
        assert_eq!(rt.state.product_view.as_ref().unwrap().idx, 0);
    }

    #[test]
    fn explore_chat_keeps_search_and_clear_accessible_in_both_panes() {
        let state = State {
            selected: 1,
            active_order: Some(ActiveOrder),
            chat_collapsed: true,
            ..State::default()
        };
        let mut rt = Runtime::new(state, view::view, (960.0, 600.0), env_dark());
        rt.frame(0.0);
        press(&mut rt, "explore-search-input");
        rt.paste("sin-coincidencias-de-prueba");
        rt.frame(1.0 / 60.0);
        press(&mut rt, "chat-expand");
        assert!(!rt.state.chat_collapsed);
        assert_eq!(rt.state.search.text.as_str(), "sin-coincidencias-de-prueba");
        assert!(rt.find("explore-search-input").is_some());
        assert!(rt.find("explore-search-clear").is_some());
        assert!(rt.find("explore-empty").is_some());
        press(&mut rt, "explore-filters-toggle");
        assert!(rt.find("explore-layout").is_none());
        press(&mut rt, "explore-search-clear");
        assert!(rt.state.search.text.is_empty());
        press(&mut rt, "explore-fav-filter");
        press(&mut rt, "explore-filters-toggle");
        assert!(rt.find("explore-empty").is_some());
        press(&mut rt, "explore-clear");
        assert!(!rt.state.only_favorites);
        assert!(rt.find("explore-grid").is_some());
        assert!(rt.state.explore_filters_open);
        press(&mut rt, "chat-collapse");
        assert!(rt.find("explore-filters").is_some());
        assert!(rt.find("explore-grid").is_some());
    }

    #[test]
    fn discovery_geometry_fits_the_minimum_window_in_all_themes() {
        let mut rt = Runtime::new(catalog_state(), view::view, (960.0, 600.0), env_dark());
        for &font in BUNDLED_FONTS {
            let _ = rt.add_static_font(font);
        }
        rt.set_font_families("OpenMono", "OpenMono");
        rt.frame(0.0);
        let dot_x = |rt: &Runtime<State>| {
            ["hero-dot-0", "hero-dot-1", "hero-dot-2"].map(|key| rt.find(key).unwrap().0)
        };
        let initial = dot_x(&rt);
        assert!(initial.windows(2).all(|pair| pair[1] - pair[0] >= 27.0));
        press(&mut rt, "hero-dot-1");
        assert_eq!(rt.state.hero_slide, 1);
        assert_eq!(dot_x(&rt), initial);
        let [x, _, w, _] = rt.presented("hero-secondary").unwrap().0;
        assert!(x + w <= rt.presented("hero-featured").unwrap().0[0]);
        press(&mut rt, "hero-secondary");
        for style in [
            theme::ThemeStyle::Mono,
            theme::ThemeStyle::Color,
            theme::ThemeStyle::Emerald,
            theme::ThemeStyle::Sunset,
            theme::ThemeStyle::Violet,
        ] {
            for appearance in [theme::Appearance::Light, theme::Appearance::Dark] {
                rt.update(|state, _| {
                    state.set_theme_style(style);
                    state.set_appearance(appearance);
                });
                rt.frame(1.0 / 60.0);
                let [x, _, w, _] = rt.presented("explore-search").unwrap().0;
                assert!(w >= 180.0);
                assert!(x + w <= rt.presented("explore-filters-toggle").unwrap().0[0]);
                let [x, y, w, _] = rt.presented("explore-product-0").unwrap().0;
                let [next_x, next_y, ..] = rt.presented("explore-product-1").unwrap().0;
                assert!(w >= 210.0 && x + w <= next_x && (next_y - y).abs() < 1.0);
            }
        }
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
    fn onboarding_lists_all_five_themes_and_switches_live() {
        let mut state = State::default();
        apply_scene("onboarding", &mut state);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("onb-aurora").is_some(), "Rune aurora field in hero");
        assert!(rt.find("onb-brand-orb").is_some(), "liquid-metal brand orb");
        assert!(rt.find("onb-craft-chip").is_some(), "glass theme chip");
        assert!(rt.find("onb-right-wash").is_some(), "hero side colour wash");
        assert!(rt.find("onb-contours").is_some(), "Rune vector contours");
        for key in [
            "onb-mono",
            "onb-color",
            "onb-emerald",
            "onb-sunset",
            "onb-violet",
            "onb-cobalt",
        ] {
            assert!(rt.find(key).is_some(), "{key} rendered without a disclosure");
        }
        assert!(
            rt.find("onb-more-themes").is_none(),
            "all themes are visible at once"
        );
        press(&mut rt, "onb-violet");
        assert_eq!(rt.state.theme_style, theme::ThemeStyle::Violet);
        press(&mut rt, "onb-cobalt");
        assert_eq!(rt.state.theme_style, theme::ThemeStyle::Cobalt);
        press(&mut rt, "onb-emerald");
        assert_eq!(rt.state.theme_style, theme::ThemeStyle::Emerald);
        press(&mut rt, "onb-light");
        assert_eq!(rt.state.appearance, theme::Appearance::Light);
        press(&mut rt, "onb-system");
        assert_eq!(rt.state.appearance, theme::Appearance::System);
    }

    #[test]
    fn settings_theme_preview_renders_across_themes() {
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
        assert!(rt.find("settings-theme-dropdown").is_some());
        assert!(rt.find("settings-accent-dropdown").is_some());
        assert!(rt.find("theme-preview").is_some());
        assert!(rt.find("theme-preview-aurora").is_some());
        assert!(rt.find("theme-preview-content").is_some());
        for key in [
            "theme-mono",
            "theme-color",
            "theme-emerald",
            "theme-sunset",
            "theme-violet",
            "theme-cobalt",
            "theme-gray",
        ] {
            press(&mut rt, "settings-theme-dropdown");
            press(&mut rt, key);
            rt.frame(1.0 / 60.0);
            assert!(rt.find("theme-preview").is_some(), "preview stays mounted after {key}");
        }
        rt.update(|state, _| state.appearance = theme::Appearance::Light);
        rt.frame(1.0 / 60.0);
        assert!(rt.find("theme-preview-aurora").is_some());
    }

    #[test]
    fn palette_sets_named_theme_and_system_appearance() {
        let mut rt = Runtime::new(
            State {
                command_open: true,
                appearance: theme::Appearance::Dark,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.state.command_query.replace_text("usar tema cafe");
        rt.frame(0.0);
        assert!(rt.find("cmd-0").is_some(), "named theme action rendered");
        press(&mut rt, "cmd-0");
        assert_eq!(rt.state.theme_style, theme::ThemeStyle::Violet);
        assert!(!rt.state.command_open);

        let mut rt = Runtime::new(
            State {
                command_open: true,
                appearance: theme::Appearance::Dark,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.state.command_query.replace_text("usar apariencia sistema");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("cmd-0").is_some(), "system appearance action rendered");
        press(&mut rt, "cmd-0");
        assert_eq!(rt.state.appearance, theme::Appearance::System);
        assert!(!rt.state.command_open);
    }

    #[test]
    fn landing_renders_rune_fx_across_themes_and_appearances() {
        let mut state = State::default();
        apply_scene("landing", &mut state);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        for key in ["landing-aurora", "landing-orb", "landing-primary", "landing-secondary"] {
            assert!(rt.find(key).is_some(), "{key} present");
        }
        for style in [theme::ThemeStyle::Mono, theme::ThemeStyle::Color, theme::ThemeStyle::Violet] {
            for appearance in [theme::Appearance::Light, theme::Appearance::Dark] {
                rt.update(|state, _| {
                    state.set_theme_style(style);
                    state.set_appearance(appearance);
                });
                rt.frame(1.0 / 60.0);
                assert!(rt.find("landing-aurora").is_some());
                assert!(rt.find("landing-orb").is_some());
                assert!(rt.find("landing-wordmark").is_some());
            }
        }
    }

    #[test]
    fn experimental_layers_gallery_toggles_and_persists() {
        let mut rt = Runtime::new(
            State {
                selected: 4,
                settings_section: 11,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("app-aurora").is_some(), "ambient aurora behind shell");
        assert!(rt.find("settings-experimental-card").is_some());
        assert!(rt.find("settings-exp-gallery").is_some());
        for key in [
            "settings-exp-preview-aurora",
            "settings-exp-preview-glass",
            "settings-exp-preview-metal",
            "settings-exp-preview-wow",
        ] {
            assert!(rt.find(key).is_some(), "{key} preview tile");
        }
        assert!(rt.state.experimental_aurora);
        assert!(rt.state.experimental_glass);
        assert!(rt.state.experimental_metal);
        assert!(rt.state.experimental_wow, "cinematic intensity defaults on");

        press(&mut rt, "settings-exp-aurora");
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.experimental_aurora);
        assert!(
            rt.find("app-aurora").is_none(),
            "turning Aurora off removes the ambient shader"
        );

        press(&mut rt, "settings-exp-glass");
        press(&mut rt, "settings-exp-metal");
        press(&mut rt, "settings-exp-wow");
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.experimental_glass);
        assert!(!rt.state.experimental_metal);
        assert!(!rt.state.experimental_wow);

        press(&mut rt, "settings-exp-reset");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.experimental_aurora);
        assert!(rt.state.experimental_glass);
        assert!(rt.state.experimental_metal);
        assert!(rt.state.experimental_wow);
        assert!(rt.find("app-aurora").is_some());

        // Persistence round-trips every experimental flag plus the dev HUD.
        let saved = State {
            experimental_aurora: false,
            experimental_glass: false,
            experimental_metal: false,
            experimental_wow: false,
            developer_hud: true,
            ..State::default()
        };
        let encoded = persistence::encode(&saved);
        assert!(encoded.contains("experimental_aurora=false"));
        assert!(encoded.contains("experimental_wow=false"));
        assert!(encoded.contains("developer_hud=true"));
        let mut loaded = State::default();
        persistence::apply_text(&mut loaded, &encoded);
        assert!(!loaded.experimental_aurora);
        assert!(!loaded.experimental_glass);
        assert!(!loaded.experimental_metal);
        assert!(!loaded.experimental_wow);
        assert!(loaded.developer_hud);
    }

    #[test]
    fn developer_section_shows_diagnostics_tokens_and_hud() {
        let mut rt = Runtime::new(
            State {
                selected: 4,
                settings_section: 12,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("settings-developer-card").is_some());
        assert!(rt.find("settings-dev-tokens").is_some());
        assert!(rt.find("settings-dev-hud-row").is_some());
        assert!(rt.find("developer-hud").is_none());
        press(&mut rt, "settings-dev-hud");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.developer_hud);
        assert!(rt.find("developer-hud").is_some(), "developer HUD mounted");
    }

    #[test]
    fn auth_rail_shows_brand_orb_facts_and_glass_panel() {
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
        assert!(rt.find("auth-brand-orb").is_some());
        assert!(rt.find("auth-brand-facts").is_some());
        assert!(rt.find("auth-brand-aurora").is_some());
        assert!(rt.find("auth-header").is_some());
        assert!(rt.find("auth-dialog").is_some());
    }

    #[test]
    fn landing_shows_cover_and_routes_new_user_to_register() {
        let mut state = State::default();
        apply_scene("landing", &mut state);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("landing").is_some());
        assert!(rt.find("landing-wordmark").is_some());
        assert!(rt.find("landing-tagline").is_some());
        assert!(rt.find("landing-coconut").is_some());
        assert!(rt.find("landing-version").is_some());
        assert!(
            rt.find("auth-dialog").is_none(),
            "the landing replaces the immediate sign-in dialog"
        );

        // The opaque cover doesn't build or fetch the hidden marketplace.
        assert!(rt.find("nav-1").is_none());
        assert!(rt.find("home-scroll").is_none());
        assert_eq!(rt.state.selected, 0);
        assert!(rt.state.landing);

        press(&mut rt, "landing-primary");
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.landing);
        assert!(rt.state.auth.open);
        assert_eq!(rt.state.auth.screen, auth::Screen::Register);
        assert!(rt.find("auth-dialog").is_some());
        assert!(rt.find("auth-confirm").is_some());
    }

    #[test]
    fn landing_existing_account_opens_sign_in_and_saved_session_enters_app() {
        let mut state = State::default();
        apply_scene("landing", &mut state);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        press(&mut rt, "landing-secondary");
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.landing);
        assert!(rt.state.auth.open);
        assert_eq!(rt.state.auth.screen, auth::Screen::SignIn);
        assert!(rt.find("auth-dialog").is_some());

        let signed_in = State {
            landing: true,
            account: Some(auth::Session {
                email: "cliente@lumon.cr".to_string(),
                role: Role::Cliente,
            }),
            ..State::default()
        };
        let mut rt = Runtime::new(signed_in, view::view, (960.0, 600.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("landing-primary").is_some());
        assert!(rt.find("landing-coconut").is_some());
        press(&mut rt, "landing-primary");
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.landing);
        assert!(!rt.state.auth.open);
        assert!(rt.state.account.is_some());
    }

    #[test]
    fn landing_state_follows_first_launch_session_restore_and_sign_out() {
        let (store, dir) = test_auth_store("landing-auth");
        let mut state = State::default();
        auth::load_into_store(&mut state, &store);
        assert!(state.landing);
        assert!(state.auth.open);
        assert_eq!(state.auth.screen, auth::Screen::SignIn);

        fill_registration(&mut state, "landing@lumon.cr", "secreto12345");
        state.auth.role = Role::Cliente;
        auth::register_in(&mut state, &store);
        let code = state.auth.local_code.clone().expect("local verification code");
        state.auth.code.replace_text(&code);
        auth::verify_in(&mut state, &store);
        assert!(!state.landing, "signing in enters the app");
        assert!(!state.auth.open);

        let mut restored = State::default();
        auth::load_into_store(&mut restored, &store);
        assert!(
            restored.landing,
            "a saved session opens on the branded landing before auto-entering"
        );
        assert!(!restored.auth.open);
        assert!(restored.account.is_some());

        auth::sign_out_in(&mut state, &store);
        assert!(state.landing, "signing out returns to the landing cover");
        assert!(state.auth.open);
        assert_eq!(state.auth.screen, auth::Screen::SignIn);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn logged_in_landing_auto_enters_then_location_gate_opens_full_map_and_enters_app() {
        let mut rt = Runtime::new(
            State {
                landing: true,
                account: Some(auth::Session {
                    email: "cliente@lumon.cr".to_string(),
                    role: Role::Cliente,
                }),
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("landing").is_some());
        assert!(rt.find("location-setup").is_none());
        // The signed-in landing stays visible briefly, then auto-enters.
        rt.update(|state, _| {
            assert!(matches!(
                landing::step_auto_entry(state, 0.0),
                landing::AutoEntryStep::Wait(_)
            ));
            assert!(matches!(
                landing::step_auto_entry(state, 0.5),
                landing::AutoEntryStep::Wait(_)
            ));
            assert_eq!(
                landing::step_auto_entry(state, 1.2),
                landing::AutoEntryStep::Entered
            );
        });
        rt.frame(0.0);
        assert!(!rt.state.landing, "logged-in landing auto-enters the app");
        assert!(
            rt.state.location_setup,
            "no saved location -> clean location gate opens"
        );
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        // Stage one: only the centered address input (no map yet, no LUMON art).
        assert!(rt.find("location-setup").is_some());
        assert!(rt.find("location-setup-input-stage").is_some());
        assert!(rt.find("location-setup-input").is_some());
        assert!(rt.find("location-setup-search").is_some());
        assert!(rt.find("location-setup-open-map").is_some());
        assert!(rt.find("location-setup-fullmap").is_none());
        assert!(rt.find("landing-wordmark").is_none());
        assert!(rt.find("landing-coconut").is_none());

        // Empty Enter does not open the map; it shows an honest validation hint.
        rt.update(|state, _| crate::location::submit_setup_search(state));
        rt.frame(0.0);
        assert!(!rt.state.location_setup_map_open);
        assert!(rt.state.location_draft.error.is_some());

        // Typing an address and pressing Enter opens the full-window map stage
        // with the glossy floating input box.
        rt.update(|state, _| {
            state.location_draft.label.replace_text("Casa");
            state.location_draft.error = None;
            crate::location::open_setup_map(state);
        });
        rt.frame(0.0);
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.state.location_setup_map_open);
        assert!(rt.find("location-setup-fullmap").is_some());
        assert!(rt.find("location-setup-map-box").is_some());
        assert!(rt.find("location-setup-glass").is_some());
        assert!(rt.find("location-setup-map-input").is_some());
        assert!(rt.find("location-setup-map-hint").is_some());

        // A geocode result centers/pins the full map; it does not auto-enter
        // before the user confirms or picks a point.
        rt.update(|state, _| {
            state.location_draft.lat.replace_text("9.9912");
            state.location_draft.lng.replace_text("-83.0341");
            state.location_draft.label_auto = true;
            state.location_draft.resolved_label = Some("Casa".to_string());
            state.location_draft.map_center = Some((9.9912, -83.0341));
            assert!(!crate::location::autosave_setup_if_ready(state));
        });
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(rt.state.user_location, None);
        assert!(rt.find("location-setup-result").is_some());
        assert!(rt.find("location-setup-confirm").is_some());

        // Confirming the resolved address autosaves and transitions into the app.
        press(&mut rt, "location-setup-confirm");
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.location_setup);
        let saved = rt.state.user_location.as_ref().expect("location saved");
        assert_eq!(saved.label, "Casa");
        for _ in 0..40 {
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.find("location-setup").is_none());
        assert!(rt.find("home-map").is_some(), "the new map home is the main Cliente view");
        assert!(rt.find("home-scroll").is_none());
        assert_eq!(rt.state.home_map_center, None, "the map follows the saved location");
    }

    #[test]
    fn location_gate_map_click_autosaves_and_saved_location_skips_gate() {
        let mut rt = Runtime::new(
            State {
                account: Some(auth::Session {
                    email: "cliente@lumon.cr".to_string(),
                    role: Role::Cliente,
                }),
                location_setup: true,
                location_setup_map_open: true,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        let (mx, my) = rt
            .find("location-setup-fullmap")
            .expect("location setup full map rendered");
        rt.pointer_down(mx, my);
        rt.pointer_up(mx, my);
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        assert!(!rt.state.location_setup, "map pick autosaves and enters");
        let saved = rt.state.user_location.as_ref().expect("map location saved");
        assert!(crate::location::valid_coords(saved.lat, saved.lng));
        assert!(!saved.label.trim().is_empty());
        assert!(rt.find("location-setup").is_none());

        let with_location = State {
            landing: true,
            account: Some(auth::Session {
                email: "cliente@lumon.cr".to_string(),
                role: Role::Cliente,
            }),
            user_location: Some(crate::location::UserLocation {
                label: "Casa".to_string(),
                lat: 9.9912,
                lng: -83.0341,
            }),
            ..State::default()
        };
        let mut rt = Runtime::new(with_location, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        rt.update(|state, _| {
            let _ = landing::step_auto_entry(state, 0.0);
            assert_eq!(
                landing::step_auto_entry(state, 1.2),
                landing::AutoEntryStep::Entered
            );
        });
        rt.frame(0.0);
        assert!(!rt.state.landing);
        assert!(
            !rt.state.location_setup,
            "a saved location skips the location gate"
        );
    }

    #[test]
    fn location_gate_map_stage_focuses_floating_input_and_enter_confirms() {
        let mut rt = Runtime::new(
            State {
                account: Some(auth::Session {
                    email: "cliente@lumon.cr".to_string(),
                    role: Role::Cliente,
                }),
                location_setup: true,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        for _ in 0..20 {
            rt.frame(1.0 / 60.0);
        }
        // Opening the full map from stage one hands focus to the floating input.
        rt.click("location-setup-open-map");
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.state.location_setup_map_open);
        assert!(rt.find("location-setup-map-input").is_some());
        rt.update(|state, _| {
            state.location_draft.label.replace_text("Casa");
            state.location_draft.lat.replace_text("9.9912");
            state.location_draft.lng.replace_text("-83.0341");
            state.location_draft.label_auto = true;
            state.location_draft.resolved_label = Some("Casa".to_string());
        });
        for _ in 0..5 {
            rt.frame(1.0 / 60.0);
        }
        rt.key(rune::KeyEvent::from(rune::Key::Enter));
        rt.key_up(rune::KeyEvent::from(rune::Key::Enter));
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
        assert!(
            !rt.state.location_setup,
            "Enter in the focused floating input confirms and enters the app"
        );
        assert_eq!(
            rt.state.user_location.as_ref().map(|l| l.label.as_str()),
            Some("Casa")
        );
    }

    #[test]
    fn home_map_is_default_shows_products_inside_card_and_toggles_catalog() {
        let mut rt = Runtime::new(
            State {
                user_location: Some(crate::location::UserLocation {
                    label: "Centro".to_string(),
                    lat: 9.99,
                    lng: -83.03,
                }),
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        for _ in 0..8 {
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.find("home-map").is_some(), "map home is the default Inicio");
        assert!(rt.find("home-map-canvas").is_some());
        assert!(rt.find("home-map-card").is_some());
        assert!(rt.find("home-map-user-pin").is_some());
        assert!(rt.find("home-map-location").is_some());
        assert!(rt.find("home-map-businesses").is_some());
        assert!(rt.find("home-scroll").is_none());

        // The card can be minimized to a compact pill and reopened, keeping the
        // full map free while collapsed.
        rt.click("home-map-card-toggle");
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.home_map_card_open);
        assert!(rt.find("home-map-card").is_none());
        assert!(rt.find("home-map-businesses").is_none());
        assert!(rt.find("home-map-card-toggle").is_some());
        rt.click("home-map-card-toggle");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.home_map_card_open);
        assert!(rt.find("home-map-card").is_some());
        assert!(rt.find("home-map-businesses").is_some());
        // Every located fixture business is plotted and listed.
        for idx in 0..crate::catalog::businesses().len() {
            let b = &crate::catalog::businesses()[idx];
            if crate::location::valid_coords(b.lat, b.lng) {
                assert!(
                    rt.find(&format!("home-map-marker-{idx}")).is_some(),
                    "marker {idx} rendered"
                );
                assert!(
                    rt.find(&format!("home-map-business-{idx}")).is_some(),
                    "business row {idx} rendered"
                );
            }
        }

        // Clicking a business in the card shows its products inside the card.
        rt.click("home-map-business-0");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.home_map_business, Some(0));
        assert_eq!(
            rt.state.business_view, None,
            "map card keeps the map view instead of opening the storefront panel"
        );
        assert!(rt.find("home-map-detail").is_some());
        assert!(rt.find("home-map-products").is_some());
        assert!(rt.find("home-map-card-back").is_some());
        let first_product = crate::index::business_products(0)[0];
        assert!(
            rt.find(&format!("home-map-product-{first_product}")).is_some(),
            "products of the selected business render in the card"
        );
        rt.click("home-map-card-back");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.home_map_business, None);
        assert!(rt.find("home-map-businesses").is_some());

        // Product rows open the shared product window.
        rt.click("home-map-business-0");
        rt.frame(1.0 / 60.0);
        rt.click(&format!("home-map-product-{first_product}"));
        rt.frame(1.0 / 60.0);
        assert!(rt.state.product_view.is_some());
        rt.update(|state, _| state.product_view = None);
        rt.frame(1.0 / 60.0);

        // The catalog feed stays available through the Mapa / Catálogo toggle.
        rt.click("home-view-catalog");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.home_catalog);
        assert!(rt.find("home-scroll").is_some());
        assert!(rt.find("home-map").is_none());
        assert!(rt.find("home-view-map").is_some());
        rt.click("home-view-map");
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.home_catalog);
        assert!(rt.find("home-map").is_some());
        assert!(rt.find("home-scroll").is_none());
    }

    #[test]
    fn home_map_centers_on_persisted_saved_location_and_locate_recenters() {
        let state = State {
            user_location: Some(crate::location::UserLocation {
                label: "Tamarindo".to_string(),
                lat: 10.294974,
                lng: -85.831215,
            }),
            ..State::default()
        };
        assert_eq!(
            crate::map_home::view_center(&state),
            (10.294974, -85.831215),
            "map home follows the saved user area"
        );
        let encoded = persistence::encode(&state);
        let mut loaded = State::default();
        persistence::apply_text(&mut loaded, &encoded);
        assert_eq!(loaded.user_location, state.user_location);
        assert_eq!(
            crate::map_home::view_center(&loaded),
            (10.294974, -85.831215),
            "saved user area is restored after reload"
        );

        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        rt.click("home-map-zoom-in");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.home_map_zoom > crate::map_home::DEFAULT_ZOOM);
        rt.click("home-map-zoom-out");
        rt.frame(1.0 / 60.0);
        // A manual pan/zoom moves the session camera; locate follows the saved area again.
        rt.update(|state, _| {
            state.home_map_center = Some((9.99, -83.03));
            state.home_map_zoom = 12;
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(crate::map_home::view_center(&rt.state), (9.99, -83.03));
        rt.click("home-map-locate");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.home_map_center, None);
        assert_eq!(rt.state.home_map_zoom, crate::map_home::DEFAULT_ZOOM);
        assert_eq!(
            crate::map_home::view_center(&rt.state),
            (10.294974, -85.831215)
        );
        // When the saved area has no businesses in view, "Ver todos" fits the
        // located business bounds.
        assert!(rt.find("home-map-fit").is_some());
        rt.click("home-map-fit");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.home_map_center.is_some());
        assert_eq!(rt.state.home_map_zoom, crate::map_home::DEFAULT_ZOOM);
    }

    #[test]
    fn home_map_marker_opens_products_and_map_pans_and_zooms() {
        let state = State {
            user_location: Some(crate::location::UserLocation {
                label: "Centro".to_string(),
                lat: 9.99,
                lng: -83.03,
            }),
            ..State::default()
        };
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        for _ in 0..6 {
            rt.frame(1.0 / 60.0);
        }
        // Markers sit at exact coordinates; nearby markers can overlap at this
        // zoom, so click the topmost (last painted) fixture marker.
        let last_marker = crate::catalog::businesses().len() - 1;
        rt.click(&format!("home-map-marker-{last_marker}"));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.home_map_business, Some(last_marker));
        assert!(rt.find("home-map-detail").is_some());
        assert!(rt.find("home-map-products").is_some());

        let before = crate::map_home::view_zoom(&rt.state);
        rt.click("home-map-zoom-in");
        rt.frame(1.0 / 60.0);
        assert_eq!(crate::map_home::view_zoom(&rt.state), (before + 1).min(15));
        rt.click("home-map-zoom-out");
        rt.frame(1.0 / 60.0);
        assert_eq!(crate::map_home::view_zoom(&rt.state), before);

        // Dragging on the exposed map pans the session camera away from the saved point.
        let [x, y, w, h] = rt.presented("home-map-stage").expect("map stage").0;
        let px = x + w * 0.82;
        let py = y + h * 0.72;
        rt.pointer_down(px, py);
        rt.pointer_move(px - 90.0, py - 40.0);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(px - 90.0, py - 40.0);
        rt.frame(1.0 / 60.0);
        assert!(
            rt.state.home_map_center.is_some(),
            "drag stores the panned map camera"
        );
        let (lat, lng) = crate::map_home::view_center(&rt.state);
        assert!((lat - 9.99).abs() > 0.0001 || (lng + 83.03).abs() > 0.0001);
    }

    #[test]
    fn landing_bundles_the_coconut_world_asset() {
        let bytes = include_bytes!("../assets/photos/coconut.webp");
        assert!(bytes.len() > 100_000);
        assert_eq!(&bytes[..4], b"RIFF".as_slice());
        assert_eq!(&bytes[8..12], b"WEBP".as_slice());
    }

    #[test]
    fn bundled_fonts_have_valid_headers_and_licenses() {
        assert_eq!(BUNDLED_FONTS.len(), 6);
        for face in &BUNDLED_FONTS[..5] {
            assert!(face.len() > 1_000_000, "complete OpenMono face");
            assert_eq!(
                &face[..4],
                [0u8, 1, 0, 0].as_slice(),
                "TrueType sfnt header"
            );
        }
        let display = BUNDLED_FONTS[5];
        assert!(display.len() > 100_000);
        assert_eq!(
            &display[..4],
            [0u8, 1, 0, 0].as_slice(),
            "Space Grotesk TrueType header"
        );
        let license = include_str!("../assets/fonts/OFL.txt");
        assert!(license.contains("SIL Open Font License"));
        assert!(license.contains("Anomaly"));
        let display_license = include_str!("../assets/fonts/OFL-SpaceGrotesk.txt");
        assert!(display_license.contains("SIL Open Font License"));
        assert!(display_license.contains("Space Grotesk"));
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
        let mut rt = Runtime::new(catalog_state(), view::view, (1280.0, 800.0), env_dark());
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
        let mut rt = Runtime::new(catalog_state(), view::view, (1280.0, 800.0), env_dark());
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
                ..catalog_state()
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
        let mut rt = Runtime::new(catalog_state(), view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("business-0").is_some());
        assert!(rt.find("business-status-0").is_some());
        scroll_home(&mut rt, -700.0);
        press(&mut rt, "business-0");
        assert_eq!(rt.state.business_view, Some(0));
        assert!(rt.find("storefront-scroll").is_some());
        assert!(rt.find("storefront-status").is_some());
        assert!(rt.find("storefront-product-0").is_some());
        press(&mut rt, "storefront-back");
        assert!(rt.state.business_view.is_none());
        assert!(rt.find("home-scroll").is_some());
    }

    #[test]
    fn explore_business_rows_and_product_window_expose_availability() {
        let mut state = State::default();
        apply_scene("explore", &mut state);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("explore-biz-0").is_some());
        assert!(rt.find("explore-biz-status-0").is_some());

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
        assert!(rt.find("product-business").is_some());
    }

    #[test]
    fn chat_collapse_hides_panel_and_expand_restores_it() {
        let mut rt = Runtime::new(
            State {
                active_order: Some(ActiveOrder),
                ..catalog_state()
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
    fn narrow_explore_switches_between_results_and_filters_with_chat() {
        let mut state = State::default();
        apply_scene("chat", &mut state);
        state.go_to(1);
        let mut rt = Runtime::new(state, view::view, (960.0, 600.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("explore-grid").is_some());
        assert!(rt.find("explore-filters").is_none());
        press(&mut rt, "explore-filters-toggle");
        assert!(rt.find("explore-filters").is_some());
        press(&mut rt, "explore-filters-toggle");
        assert!(rt.find("explore-grid").is_some());
    }

    #[test]
    fn merchant_catalog_extends_on_scroll_and_finds_products_by_sku() {
        let mut state = State::default();
        apply_scene("merchant-catalog", &mut state);
        for id in 1..=25 {
            state.merchant.products.push(merchant::MerchantProduct {
                id,
                business_idx: catalog::business_base(),
                name: format!("Producto {id}"),
                description: String::new(),
                category: "Café".into(),
                price: 100,
                available: true,
                sku: format!("SKU-{id}"),
                track_stock: false,
                stock: 0,
                featured: false,
                image_url: String::new(),
            });
        }
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("merchant-local-product-25").is_none());
        rt.update(|_, tx| tx.scroll_to_instant("merchant-catalog-scroll", 0.0, 30_000.0));
        for _ in 0..4 { rt.frame(1.0 / 60.0); }
        assert_eq!(rt.state.disclosure.product_page, Some((String::new(), 1)));
        assert!(rt.find("merchant-local-product-25").is_some());
        assert!(rt.find("merchant-local-product-1").is_some(), "earlier rows are retained");
        rt.update(|_, tx| tx.scroll_to_instant("merchant-catalog-scroll", 0.0, 0.0));
        for _ in 0..3 { rt.frame(1.0 / 60.0); }
        press(&mut rt, "merchant-product-search");
        rt.paste("sku-25");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.disclosure.product_query.text.as_str(), "sku-25");
        assert!(rt.find("merchant-local-product-25").is_some());
        assert!(rt.find("merchant-next").is_none());
        press(&mut rt, "merchant-clear-query");
        assert!(rt.find("merchant-next").is_some());
    }

    #[test]
    fn merchant_disclosure_toggles_and_resets_between_profiles() {
        let mut state = State::default();
        apply_scene("merchant-catalog", &mut state);
        let mut rt = Runtime::new(state, view::view, (960.0, 600.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("merchant-categories").is_none());
        press(&mut rt, "merchant-toggle-categories");
        assert!(rt.find("merchant-categories").is_none());
        assert!(rt.state.disclosure.categories);
        rt.state.set_role(Role::Cliente);
        assert!(!rt.state.disclosure.categories);
    }

    #[test]
    fn explore_disclosures_keep_selection_and_cache_tracks_filters() {
        let mut state = State::default();
        apply_scene("explore", &mut state);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        press(&mut rt, "explore-cat-1");
        press(&mut rt, "explore-toggle-category");
        assert!(rt.find("explore-cat-1").is_none());
        assert!(rt.find("explore-active-filters").is_some());
        assert_eq!(rt.state.category, 1);
        press(&mut rt, "explore-toggle-category");
        assert!(rt.find("explore-cat-1").is_some());

        let mut s = State::default();
        let old = s.results.home(&s, || vec![1]);
        let same = s.results.home(&s, || panic!("unexpected cache miss"));
        assert!(std::rc::Rc::ptr_eq(&old, &same));
        s.search.replace_text("nachos");
        assert_eq!(*s.results.home(&s, || vec![2]), vec![2]);
    }

    #[test]
    fn server_search_cursor_exposes_load_more_on_explore_and_home() {
        catalog::set_live(
            vec![catalog::RemoteBusinessInput {
                id: "biz-cafe".into(),
                name: "Cafe Central".into(),
                city: "Costa Rica".into(),
                category: "Comercios".into(),
                prep_minutes: 15,
                rating: 4.5,
                rating_count: 10,
                address: "Costa Rica".into(),
                lat: 9.99,
                lng: -83.03,
                image_url: None,
                is_open: Some(true),
            }],
            vec![catalog::RemoteProductInput {
                id: "prod-cafe".into(),
                business_id: "biz-cafe".into(),
                name: "Cafe Negro".into(),
                description: "Cafe de altura".into(),
                price: 2500,
                business: "Cafe Central".into(),
                category: "Comercios".into(),
                sector: "Comercios".into(),
                options: Vec::new(),
                image_url: None,
            }],
        );
        let mut state = State {
            selected: 1,
            ..catalog_state()
        };
        state.search.replace_text("cafe");
        state.cloud.catalog_search_active = Some("cafe".into());
        state.cloud.catalog_search_cursor = Some("next-cursor".into());
        state.cloud.catalog_search_ids = vec!["prod-cafe".into()];
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(
            rt.find("explore-more").is_some(),
            "server next cursor must expose load-more even when the page fits"
        );
        press(&mut rt, "explore-more");
        assert_eq!(rt.state.explore_limit, 48);
        press(&mut rt, "nav-0");
        assert_eq!(rt.state.selected, 0);
        assert!(rt.find("home-search-footer").is_some());
        press(&mut rt, "home-search-more");
        assert_eq!(rt.state.explore_limit, 72);
        catalog::clear_live();
    }

    #[test]
    fn explore_extends_the_results_when_scrolled_without_a_click() {
        let mut state = State::default();
        apply_scene("explore", &mut state);
        let mut rt = Runtime::new(state, view::view, (960.0, 600.0), env_dark());
        for _ in 0..3 { rt.frame(1.0 / 60.0); }
        assert_eq!(rt.state.explore_limit, 24);
        rt.update(|_, tx| tx.scroll_to_instant("explore-results-scroll", 0.0, 30_000.0));
        for _ in 0..6 { rt.frame(1.0 / 60.0); }
        assert_eq!(rt.state.explore_limit, 48);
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
        state.disclosure.narrow_filters = true;
        state.explore_price = 3;
        state.explore_limit = 48;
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
        assert!(!rt.state.disclosure.narrow_filters);
        assert_eq!(rt.state.explore_limit, explore::PAGE_SIZE);
        assert_eq!(rt.state.explore_price, 0);
        assert!(rt.state.business_view.is_none());
    }

    #[test]
    fn home_search_results_skip_empty_business_notice() {
        let mut state = catalog_state();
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

    fn fill_registration(state: &mut State, email: &str, password: &str) {
        state.auth.screen = auth::Screen::Register;
        state.auth.first_name.replace_text("Ana");
        state.auth.middle_name.replace_text("");
        state.auth.last_name.replace_text("Rojas");
        state.auth.second_last_name.replace_text("Solís");
        state.auth.email.replace_text(email);
        state.auth.password.replace_text(password);
        state.auth.confirm.replace_text(password);
        state.auth.cedula.replace_text("1-0260-0953");
        state.auth.business_legal_name.replace_text("Panadería La Espiga S.A.");
        state.auth.business_tax_id.replace_text("3-101-123456");
        state.auth.business_phone.replace_text("8888 8888");
        state.auth.business_address.replace_text("Limón centro, 100 m norte");
        state.auth.agency_name.replace_text("Rápido Limón");
        state.auth.agency_tax_id.replace_text("3-101-654321");
        state.auth.agency_phone.replace_text("2222 2222");
        state.auth.agency_coverage.replace_text("Limón centro y Siquirres");
        state.auth.verification_accepted = true;
        state.auth.age_confirmed = true;
        state.auth.terms_accepted = true;
        state.auth.privacy_accepted = true;
    }

    #[test]
    fn auth_register_verify_session_and_sign_out() {
        let (store, dir) = test_auth_store("register");
        let mut state = State::default();
        fill_registration(&mut state, "  Cliente@Lumon.cr ", "secreto12345");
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
        assert!(!accounts.contains("secreto12345"), "password is never stored plain");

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
        state.explore_biz_query.replace_text("negocio");
        state.storefront_query.replace_text("pollo");
        state.explore_price = 3;
        auth::sign_out_in(&mut state, &store);
        assert!(state.explore_biz_query.text.is_empty());
        assert!(state.storefront_query.text.is_empty());
        assert!(!explore::has_product_filters(&state));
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
        fill_registration(&mut state, "negocio@lumon.cr", "secreto12345");
        state.auth.role = Role::Negocio;
        auth::register_in(&mut state, &store);
        assert_eq!(state.auth.screen, auth::Screen::Verify);

        // Attempt to sign in before verifying -> verify screen with fresh code.
        state.auth.password.replace_text("secreto12345");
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
        state.auth.password.replace_text("secreto12345");
        auth::sign_in_in(&mut state, &store);
        assert_eq!(state.role, Role::Negocio);

        // Second account: Courier admin.
        auth::sign_out_in(&mut state, &store);
        fill_registration(&mut state, "courier@lumon.cr", "secreto12345");
        state.auth.role = Role::CourierAdmin;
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
    fn auth_enter_uses_cloud_path_when_configured() {
        let mut state = State::default();
        state.cloud.enabled = true;
        state.cloud.base_url = "http://127.0.0.1:1".to_string();
        state.auth.screen = auth::Screen::SignIn;
        state.auth.email.replace_text("input@example.test");
        state.auth.password.replace_text("test-input-only");
        auth::submit_active(&mut state);
        assert!(state.cloud.busy, "Enter in the auth form must use cloud submit");
        assert!(state.auth.error.is_none(), "not the local-store error");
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
        assert!(rt.find("auth-cedula").is_some());
        assert!(rt.find("auth-privacy").is_some());
        assert!(rt.find("auth-second-last-name").is_some());
        rt.update(|_, tx| tx.scroll_to_instant("auth-form-scroll", 0.0, 520.0));
        rt.frame(0.0);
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
        fill_registration(&mut state, "no-es-correo", "secreto12345");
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
            Some("La contraseña debe tener al menos 12 caracteres.")
        );

        state.auth.password.replace_text("secreto12345");
        state.auth.confirm.replace_text("diferente1234");
        auth::register_in(&mut state, &store);
        assert_eq!(
            state.auth.error.as_deref(),
            Some("Las contraseñas no coinciden.")
        );

        state.auth.confirm.replace_text("secreto12345");
        auth::register_in(&mut state, &store);
        assert_eq!(state.auth.screen, auth::Screen::Verify);

        state.auth.screen = auth::Screen::Register;
        state.auth.password.replace_text("secreto12345");
        state.auth.confirm.replace_text("secreto12345");
        auth::register_in(&mut state, &store);
        assert_eq!(
            state.auth.error.as_deref(),
            Some("Ya existe una cuenta con ese correo.")
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn auth_business_profiles_require_contract_data_and_queue_verification() {
        let (store, dir) = test_auth_store("business-contract");
        let mut state = State::default();

        // Negocio: legal entity data plus verification consent are required.
        fill_registration(&mut state, "negocio@lumon.cr", "secreto12345");
        state.auth.role = Role::Negocio;
        state.auth.business_legal_name.replace_text("");
        auth::register_in(&mut state, &store);
        assert_eq!(state.auth.screen, auth::Screen::Register);
        assert_eq!(
            state.auth.error.as_deref(),
            Some("Ingresa la razón social de tu negocio (2–80 caracteres).")
        );
        state.auth.business_legal_name.replace_text("Panadería La Espiga S.A.");
        state.auth.verification_accepted = false;
        auth::register_in(&mut state, &store);
        assert_eq!(
            state.auth.error.as_deref(),
            Some("Debes autorizar la verificación de los datos de tu negocio.")
        );
        state.auth.verification_accepted = true;
        auth::register_in(&mut state, &store);
        assert_eq!(state.auth.screen, auth::Screen::Verify);
        let contracts =
            std::fs::read_to_string(dir.join("contract-requests.txt")).expect("contract requests");
        assert!(contracts.contains(
            "negocio@lumon.cr\tnegocio\tPanadería La Espiga S.A.\t3-101-123456\t8888 8888\tLimón centro, 100 m norte\tpendiente\t"
        ));
        let code = state.auth.local_code.clone().expect("code");
        state.auth.code.replace_text(&code);
        auth::verify_in(&mut state, &store);
        assert_eq!(state.role, Role::Negocio);
        auth::sign_out_in(&mut state, &store);

        // Courier admin: agency contract details.
        fill_registration(&mut state, "courier@lumon.cr", "secreto12345");
        state.auth.role = Role::CourierAdmin;
        state.auth.agency_name.replace_text("");
        auth::register_in(&mut state, &store);
        assert_eq!(
            state.auth.error.as_deref(),
            Some("Ingresa el nombre de tu agencia (2–80 caracteres).")
        );
        state.auth.agency_name.replace_text("Rápido Limón");
        state.auth.agency_phone.replace_text("123");
        auth::register_in(&mut state, &store);
        assert_eq!(
            state.auth.error.as_deref(),
            Some("Ingresa un teléfono de 8 dígitos (ej.: 8888 8888).")
        );
        state.auth.agency_phone.replace_text("2222 2222");
        state.auth.verification_accepted = false;
        auth::register_in(&mut state, &store);
        assert_eq!(
            state.auth.error.as_deref(),
            Some("Debes autorizar la verificación de los datos de tu agencia.")
        );
        state.auth.verification_accepted = true;
        auth::register_in(&mut state, &store);
        assert_eq!(state.auth.screen, auth::Screen::Verify);
        let contracts =
            std::fs::read_to_string(dir.join("contract-requests.txt")).expect("contract requests");
        assert!(contracts.contains(
            "courier@lumon.cr\tcourier\tRápido Limón\t3-101-654321\t2222 2222\tLimón centro y Siquirres\tpendiente\t"
        ));
        let code = state.auth.local_code.clone().expect("code");
        state.auth.code.replace_text(&code);
        auth::verify_in(&mut state, &store);
        assert_eq!(state.role, Role::CourierAdmin);

        // Cliente registration never needs or writes contract data.
        auth::sign_out_in(&mut state, &store);
        fill_registration(&mut state, "cliente@lumon.cr", "secreto12345");
        state.auth.role = Role::Cliente;
        state.auth.verification_accepted = false;
        state.auth.business_legal_name.replace_text("");
        auth::register_in(&mut state, &store);
        assert_eq!(state.auth.screen, auth::Screen::Verify);
        let contracts =
            std::fs::read_to_string(dir.join("contract-requests.txt")).expect("contract requests");
        assert!(!contracts.contains("cliente@lumon.cr"));

        // The cloud sign-up path applies the same gate before any network call.
        auth::sign_out_in(&mut state, &store);
        fill_registration(&mut state, "cloud-negocio@lumon.cr", "secreto12345");
        state.auth.role = Role::Negocio;
        state.auth.business_tax_id.replace_text("");
        state.cloud.enabled = true;
        state.cloud.base_url = "http://127.0.0.1:1".to_string();
        auth::submit_active(&mut state);
        assert!(
            !state.cloud.busy,
            "validation stops before spawning a request"
        );
        assert_eq!(
            state.auth.error.as_deref(),
            Some("Ingresa la cédula jurídica (ej.: 3-101-123456).")
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn auth_register_business_roles_reveal_contract_and_verification_fields() {
        let mut rt = Runtime::new(
            State {
                auth: auth::AuthState {
                    open: true,
                    screen: auth::Screen::Register,
                    ..auth::AuthState::default()
                },
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        assert!(rt.find("auth-business").is_none());
        assert!(rt.find("auth-go-signin").is_some());
        assert!(rt.find("auth-submit").is_some());

        press(&mut rt, "auth-role-negocio");
        rt.frame(0.0);
        assert!(rt.find("auth-business").is_some());
        for key in [
            "auth-business-name",
            "auth-business-tax-id",
            "auth-business-phone",
            "auth-business-address",
            "auth-verify",
        ] {
            assert!(rt.find(key).is_some(), "missing {key}");
        }
        assert!(rt.find("auth-agency-name").is_none());
        rt.update(|_, tx| tx.scroll_to_instant("auth-form-scroll", 0.0, 520.0));
        rt.frame(0.0);
        press(&mut rt, "auth-verify");
        rt.frame(0.0);
        assert!(rt.state.auth.verification_accepted);

        rt.update(|_, tx| tx.scroll_to_instant("auth-form-scroll", 0.0, 0.0));
        rt.frame(0.0);
        press(&mut rt, "auth-role-courier");
        rt.frame(0.0);
        assert!(
            !rt.state.auth.verification_accepted,
            "switching profile clears the business verification consent"
        );
        for key in [
            "auth-agency-name",
            "auth-agency-tax-id",
            "auth-agency-phone",
            "auth-agency-coverage",
            "auth-verify",
        ] {
            assert!(rt.find(key).is_some(), "missing {key}");
        }
        assert!(rt.find("auth-business-name").is_none());

        rt.update(|_, tx| tx.scroll_to_instant("auth-form-scroll", 0.0, 0.0));
        rt.frame(0.0);
        press(&mut rt, "auth-role-cliente");
        rt.frame(0.0);
        assert!(rt.find("auth-business").is_none());
    }

    #[test]
    fn auth_dialog_renders_in_every_theme_and_appearance() {
        for dark in [false, true] {
            for style in [
                crate::theme::ThemeStyle::Mono,
                crate::theme::ThemeStyle::Color,
                crate::theme::ThemeStyle::Emerald,
                crate::theme::ThemeStyle::Sunset,
                crate::theme::ThemeStyle::Violet,
            ] {
                let state = State {
                    theme_style: style,
                    auth: auth::AuthState {
                        open: true,
                        screen: auth::Screen::SignIn,
                        ..auth::AuthState::default()
                    },
                    ..State::default()
                };
                let mut rt =
                    Runtime::new(state, view::view, (1280.0, 800.0), Env::new(dark, 1.0));
                rt.frame(0.0);
                for key in [
                    "auth-dialog",
                    "auth-brand-rail",
                    "auth-panel",
                    "auth-form-scroll",
                    "auth-actions",
                    "auth-email",
                    "auth-password",
                    "auth-submit",
                    "auth-go-register",
                ] {
                    assert!(
                        rt.find(key).is_some(),
                        "{key} missing for {style:?} dark={dark}"
                    );
                }
            }
        }
    }

    fn node_test_metrics(now: i64) -> fleet_protocol::types::Metrics {
        fleet_protocol::types::Metrics {
            couriers_total: 1,
            couriers_active: 1,
            couriers_revoked: 0,
            invites_total: 1,
            invites_pending: 1,
            invites_consumed: 0,
            invites_revoked: 0,
            invites_expired: 0,
            active_shifts: 1,
            shifts_started: 1,
            shifts_ended: 0,
            active_minutes: 5,
            shift_duration_p50_ms: None,
            shift_duration_p95_ms: None,
            locations_current: 1,
            location_events_accepted: 2,
            incidents_total: 1,
            incidents_open: 1,
            incidents_by_severity: Default::default(),
            incidents_by_status: Default::default(),
            outbox_pending: 0,
            events_total: 2,
            revocation_cursor: String::new(),
            revocation_age_seconds: None,
            generated_at: now,
        }
    }

    fn node_test_courier(
        id: &str,
        now: i64,
        observed_at: i64,
    ) -> fleet_protocol::types::CourierSummary {
        fleet_protocol::types::CourierSummary {
            member: fleet_protocol::types::MemberSummary {
                id: id.to_string(),
                pairwise_sub: "pairwise-sub".into(),
                status: "active".into(),
                verification_epoch: 1,
                joined_at: now - 1000,
                revoked_at: None,
                profile: None,
            },
            devices: vec![fleet_protocol::types::DeviceSummary {
                id: "device-1".into(),
                member_id: id.to_string(),
                key_thumbprint: "thumb".into(),
                epoch: 1,
                created_at: now - 1000,
                revoked_at: None,
            }],
            active_shift: Some(fleet_protocol::types::Shift {
                id: "shift-1".into(),
                member_id: id.to_string(),
                device_id: "device-1".into(),
                status: "active".into(),
                started_at: now - 5000,
                ended_at: None,
                last_heartbeat_at: None,
                last_accepted_seq: 2,
            }),
            latest_location: Some(fleet_protocol::types::LatestLocation {
                member_id: id.to_string(),
                shift_id: "shift-1".into(),
                seq: 2,
                observed_at,
                received_at: observed_at + 100,
                lat: 9.9907,
                lng: -83.0359,
                accuracy_meters: 10.0,
            }),
            active_session_count: 1,
        }
    }

    fn node_test_state(
        status: fleet_node::FleetStatus,
        observed_at: Option<i64>,
        with_data: bool,
    ) -> State {
        let now = fleet_node::unix_ms();
        let config = fleet_node::FleetConfig::from_parts(
            Some("http://127.0.0.1:8788"),
            Some("fleet-test-admin-token"),
        )
        .unwrap()
        .unwrap();
        let mut fleet = fleet_node::FleetState::default();
        fleet.set_config(config);
        fleet.node_id = Some("node-demo".into());
        fleet.agency_id = Some("agency-demo".into());
        fleet.status = status.clone();
        fleet.live = matches!(status, fleet_node::FleetStatus::Online);
        if with_data {
            fleet.rest_loaded = true;
            fleet.snapshot_loaded = true;
            fleet.server_time_ms = Some(now);
            fleet.last_sync_ms = Some(now);
            fleet.couriers = vec![node_test_courier(
                "member-12345678",
                now,
                observed_at.unwrap_or(now - 1000),
            )];
            fleet.metrics = Some(node_test_metrics(now));
            fleet.incidents = vec![fleet_protocol::types::Incident {
                id: "incident-1234".into(),
                member_id: Some("member-12345678".into()),
                shift_id: None,
                severity: "high".into(),
                category: "road_safety".into(),
                description: "Cruce sin visibilidad".into(),
                status: "open".into(),
                created_at: now - 5000,
                updated_at: now - 5000,
                resolved_at: None,
                lat: None,
                lng: None,
                accuracy_meters: None,
                created_by: "admin".into(),
            }];
            fleet.invites = vec![fleet_protocol::types::InviteSummary {
                id: "invite-12345678".into(),
                status: "active".into(),
                created_at: now - 1000,
                expires_at: now + 600_000,
                consumed_at: None,
                consumed_by_member_id: None,
                revoked_at: None,
                created_by: "admin".into(),
                note: Some("Turno tarde".into()),
            }];
            fleet.audit = vec![fleet_protocol::types::AuditEvent {
                id: 1,
                actor_id: "admin".into(),
                action: "incident.created".into(),
                target_id: Some("incident-1234".into()),
                reason: Some("high:road_safety".into()),
                created_at: now - 4000,
            }];
        } else if matches!(status, fleet_node::FleetStatus::Error(_)) {
            fleet.rest_error = Some("Sin conexión con el Fleet Node.".to_string());
        }
        fleet.selected_member = with_data.then(|| "member-12345678".to_string());
        State {
            role: Role::CourierAdmin,
            fleet,
            ..State::default()
        }
    }

    fn courier_runtime(selected: usize, seeded: bool) -> Runtime<State> {
        let mut state = State {
            role: Role::CourierAdmin,
            selected,
            ..State::default()
        };
        if seeded {
            agency::load_sample(&mut state);
            agency_ops::seed_scene_data(&mut state);
        }
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        rt
    }

    #[test]
    fn courier_admin_new_sections_are_wired() {
        let mut rt = courier_runtime(0, false);
        assert!(rt.find("agency-scroll").is_some());
        press(&mut rt, "nav-1");
        assert!(rt.find("agency-roster-scroll").is_some());
        press(&mut rt, "nav-2");
        assert!(rt.find("courier-scroll").is_some());
        press(&mut rt, "nav-3");
        assert!(rt.find("agency-invites-scroll").is_some());
        press(&mut rt, "nav-4");
        assert!(rt.find("agency-incidents-scroll").is_some());
        press(&mut rt, "nav-5");
        assert!(rt.find("agency-reports-scroll").is_some());
        press(&mut rt, "nav-6");
        assert!(rt.find("agency-admin-scroll").is_some());
        press(&mut rt, "nav-7");
        assert!(rt.find("settings-scroll").is_some());
        assert!(rt.find("settings-page").is_some());
        assert!(rt.find("nav-8").is_none());
        press(&mut rt, "settings-back");
        assert!(rt.find("agency-scroll").is_some());
    }

    #[test]
    fn invites_require_fleet_node_and_phone_authentication() {
        let mut rt = courier_runtime(3, false);
        assert!(rt.find("agency-invites-empty").is_some());
        assert!(rt.find("agency-invites-new").is_none(), "no local invite create");
        assert!(rt.find("agency-invites-list").is_none());

        let mut state = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        agency_ops::open_invite(&mut state);
        assert!(state.agency.invite_modal.is_none(), "no pre-invite modal");
        assert!(!agency_ops::save_invite(&mut state));
        assert!(state.agency.invites.is_empty());

        // Analyst role preview denies invite management at the action layer.
        let mut denied = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        assert!(agency_ops::set_role_view(
            &mut denied,
            agency_ops::FleetRole::Analyst
        ));
        agency_ops::open_invite(&mut denied);
        assert!(denied.agency.invite_modal.is_none());
        assert!(!agency_ops::save_invite(&mut denied));
        assert!(denied.agency.invites.is_empty());
    }

    #[test]
    fn incident_triage_flow_requires_permission() {
        // Empty roster: no new-incident action, only the Couriers hand-off.
        let empty_rt = courier_runtime(4, false);
        assert!(empty_rt.find("agency-incidents-empty").is_some());
        assert!(empty_rt.find("agency-incidents-add-courier").is_some());
        assert!(empty_rt.find("agency-incidents-new").is_none());

        let mut state = State {
            role: Role::CourierAdmin,
            selected: 4,
            ..State::default()
        };
        agency::load_sample(&mut state);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("agency-incidents-empty").is_some());
        press(&mut rt, "agency-incidents-new");
        assert!(rt.find("agency-incident-form").is_some());
        press(&mut rt, "agency-incident-save");
        assert!(rt.find("agency-incident-error").is_some());
        assert!(rt.state.agency.incidents.is_empty());

        if let Some(agency_ops::IncidentModal::New(draft)) =
            rt.state.agency.incident_modal.as_mut()
        {
            draft.description.replace_text("Cruce sin visibilidad");
        }
        press(&mut rt, "agency-incident-severity-2");
        press(&mut rt, "agency-incident-category-0");
        press(&mut rt, "agency-incident-save");
        assert!(rt.state.agency.incident_modal.is_none());
        assert_eq!(rt.state.agency.incidents.len(), 1);
        let incident = &rt.state.agency.incidents[0];
        assert_eq!(incident.status, agency_ops::IncidentStatus::Open);
        assert_eq!(incident.severity, agency_ops::IncidentSeverity::High);
        assert_eq!(incident.category, agency_ops::IncidentCategory::RoadSafety);
        assert_eq!(incident.description, "Cruce sin visibilidad");
        assert!(rt.find("agency-incident-1").is_some());
        assert!(rt.find("agency-incident-row-severity-1").is_some());
        assert!(rt.find("agency-incident-row-status-1").is_some());

        let create = rt
            .state
            .agency
            .audit
            .iter()
            .find(|event| event.action == agency_ops::AuditAction::IncidentCreate)
            .expect("incident audit");
        assert_eq!(create.reason, "Seguridad vial");
        assert!(!create.reason.contains("Cruce"));

        press(&mut rt, "agency-incident-start-1");
        assert_eq!(
            rt.state.agency.incidents[0].status,
            agency_ops::IncidentStatus::Review
        );
        press(&mut rt, "agency-incident-resolve-1");
        assert!(rt.find("agency-incident-resolve-form").is_some());
        press(&mut rt, "agency-incident-resolve-save");
        assert!(rt.find("agency-incident-resolve-error").is_some());
        if let Some(agency_ops::IncidentModal::Resolve(draft)) =
            rt.state.agency.incident_modal.as_mut()
        {
            draft.note.replace_text("Se confirmó con el cliente.");
        }
        press(&mut rt, "agency-incident-resolve-save");
        assert!(rt.state.agency.incident_modal.is_none());
        let resolved = &rt.state.agency.incidents[0];
        assert_eq!(resolved.status, agency_ops::IncidentStatus::Resolved);
        assert!(resolved.resolved_at.is_some());
        assert_eq!(resolved.resolution, "Se confirmó con el cliente.");
        assert!(rt
            .state
            .agency
            .audit
            .iter()
            .any(|event| event.action == agency_ops::AuditAction::IncidentReview));
        assert!(rt
            .state
            .agency
            .audit
            .iter()
            .any(|event| event.action == agency_ops::AuditAction::IncidentResolve));

        // Dispatcher role preview cannot view or manage incidents.
        let mut dispatcher = State {
            role: Role::CourierAdmin,
            selected: 4,
            ..State::default()
        };
        agency::load_sample(&mut dispatcher);
        assert!(agency_ops::set_role_view(
            &mut dispatcher,
            agency_ops::FleetRole::Dispatcher
        ));
        agency_ops::open_new_incident(&mut dispatcher);
        assert!(dispatcher.agency.incident_modal.is_none());
        assert!(!agency_ops::save_incident(&mut dispatcher));
        let mut rt_dispatcher = Runtime::new(dispatcher, view::view, (1280.0, 800.0), env_dark());
        rt_dispatcher.frame(0.0);
        assert!(rt_dispatcher.find("agency-incidents-denied").is_some());
    }

    #[test]
    fn administration_security_card_states_and_confirm_flow() {
        let mut rt = courier_runtime(6, false);
        assert!(rt.find("agency-security-card").is_none());
        rt.update(|state, _| {
            state.fleet.config_error = Some("sin conexión".to_string());
            state.fleet.db_encrypted = Some(false);
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-security-card").is_some());
        assert!(rt.find("agency-security-enable").is_some());

        rt.update(|state, _| state.fleet.db_encrypted = Some(true));
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-security-badge").is_some());
        assert!(rt.find("agency-security-disable").is_some());

        rt.update(|state, _| {
            state.fleet.db_encrypted = None;
            state.agency.admin_security_key_missing = true;
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-security-key-missing").is_some());
        rt.update(|_, tx| tx.scroll_to_instant("agency-admin-scroll", 0.0, 420.0));
        rt.frame(1.0 / 60.0);
        press(&mut rt, "agency-security-fresh");
        rt.frame(1.0 / 60.0);
        assert!(matches!(
            rt.state
                .agency
                .confirm_modal
                .as_ref()
                .map(|draft| &draft.kind),
            Some(agency_ops::ConfirmKind::StartFreshAfterKeyLoss)
        ));
        assert!(rt.find("agency-confirm-form").is_some());
        press(&mut rt, "agency-confirm-cancel");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.agency.confirm_modal.is_none());

        rt.update(|state, _| {
            state.agency.admin_security_key_missing = false;
            state.agency.admin_security_error =
                Some("No se pudieron proteger los datos.".to_string());
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-security-error").is_some());
        assert!(rt.find("agency-security-retry").is_some());
    }

    #[test]
    fn admin_diagnostics_retention_and_role_preview() {
        let mut rt = courier_runtime(6, true);
        assert!(rt.find("agency-node-card").is_some());
        assert!(rt.find("agency-node-badge").is_some());
        assert!(rt.find("agency-role-matrix").is_none(), "advanced collapsed by default");
        assert!(rt.find("agency-retention-card").is_some());
        assert!(rt.find("agency-diagnostics-card").is_none());
        assert!(rt.find("agency-audit-card").is_some());
        rt.update(|state, _tx| {
            state.agency.admin_tech_open = true;
            state.agency.admin_cleanup_open = true;
            state.agency.admin_advanced_open = true;
            state.agency.admin_audit_open = true;
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-role-matrix").is_some());
        assert!(rt.find("agency-diagnostics-card").is_some());
        let before = rt.state.agency.diagnostics_last;
        assert!(before.is_some(), "scene seed ran diagnostics");
        rt.state.agency.diagnostics_last = None;
        assert!(rt.find("agency-node-enable").is_some(), "one-click activation");
        assert!(agency_ops::run_diagnostics(&mut rt.state));
        rt.frame(1.0 / 60.0);
        assert!(rt.state.agency.diagnostics_last.is_some());
        assert!(rt
            .state
            .agency
            .audit
            .iter()
            .any(|event| event.action == agency_ops::AuditAction::DiagnosticsRun));

        agency_ops::set_retention_days(&mut rt.state, Some(90), None);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.agency.retention.audit_days, 90);
        assert!(rt.find("agency-retention-audit-90").is_some());
        assert!(rt
            .state
            .agency
            .audit
            .iter()
            .any(|event| event.action == agency_ops::AuditAction::RetentionPolicy));

        // Admin settings are real toggles and persist the selected purge scope.
        rt.update(|_, tx| tx.scroll_to_instant("agency-admin-scroll", 0.0, 1180.0));
        rt.frame(1.0 / 60.0);
        assert!(rt.state.agency.retention_scope.audit);
        press(&mut rt, "agency-retention-scope-audit");
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.agency.retention_scope.audit);
        assert!(rt
            .state
            .agency
            .audit
            .iter()
            .any(|event| event.action == agency_ops::AuditAction::RetentionPolicy
                && event.reason.contains("desactivada")));
        press(&mut rt, "agency-retention-scope-audit");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.agency.retention_scope.audit);

        // Retention confirmation modal (rendered from a primed state).
        let mut confirm_state = State {
            role: Role::CourierAdmin,
            selected: 6,
            ..State::default()
        };
        agency::load_sample(&mut confirm_state);
        agency_ops::seed_scene_data(&mut confirm_state);
        agency_ops::set_retention_days(&mut confirm_state, Some(90), None);
        agency_ops::open_confirm_retention(&mut confirm_state);
        let mut confirm_rt = Runtime::new(confirm_state, view::view, (1280.0, 800.0), env_dark());
        confirm_rt.frame(0.0);
        assert!(confirm_rt.find("agency-confirm-form").is_some());
        press(&mut confirm_rt, "agency-confirm-save");
        assert!(confirm_rt.find("agency-confirm-error").is_some());
        if let Some(draft) = confirm_rt.state.agency.confirm_modal.as_mut() {
            draft.reason.replace_text("Limpieza trimestral");
        }
        press(&mut confirm_rt, "agency-confirm-save");
        assert!(confirm_rt.state.agency.confirm_modal.is_none());
        assert!(confirm_rt.state.agency.retention.last_applied_at.is_some());
        assert!(confirm_rt
            .state
            .agency
            .audit
            .iter()
            .any(|event| event.action == agency_ops::AuditAction::RetentionApply));

        // Role preview: Analyst sees aggregates only, no map/audit/roster.
        let mut preview_state = State {
            role: Role::CourierAdmin,
            selected: 6,
            ..State::default()
        };
        agency::load_sample(&mut preview_state);
        agency_ops::seed_scene_data(&mut preview_state);
        agency_ops::set_role_view(&mut preview_state, agency_ops::FleetRole::Analyst);
        let mut preview = Runtime::new(preview_state, view::view, (1280.0, 800.0), env_dark());
        preview.frame(0.0);
        assert_eq!(preview.state.agency.role_view, agency_ops::FleetRole::Analyst);
        assert!(preview.find("agency-role-exit").is_some());
        assert!(preview.find("agency-audit-denied").is_some());
        assert!(preview.find("agency-retention-denied").is_some());
        assert!(preview.find("agency-node-check").is_none());
        assert!(preview.find("agency-node-enable").is_none());

        press(&mut preview, "nav-0");
        assert!(preview.find("agency-empty").is_some(), "no-service state");
        assert!(preview.find("agency-map").is_none());
        assert!(preview.find("agency-detail-section").is_none());
        press(&mut preview, "nav-1");
        assert!(preview.find("agency-roster-empty").is_some());
        press(&mut preview, "nav-6");
        preview.update(|_, tx| tx.scroll_to_instant("agency-admin-scroll", 0.0, 0.0));
        preview.frame(1.0 / 60.0);
        press(&mut preview, "agency-role-exit");
        assert_eq!(preview.state.agency.role_view, agency_ops::FleetRole::Owner);
        preview.update(|state, _tx| state.agency.admin_advanced_open = true);
        preview.frame(1.0 / 60.0);
        assert!(preview.find("agency-role-owner").is_some());
        press(&mut preview, "nav-0");
        assert!(preview.find("agency-empty").is_some());
        assert!(preview.find("agency-map").is_none());
        assert!(preview.find("agency-detail-section").is_none());
    }

    #[test]
    fn report_export_audits_and_copies_safe_csv() {
        let mut state = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        agency::load_sample(&mut state);
        agency_ops::seed_scene_data(&mut state);
        let fleet_csv = agency_ops::report_csv(&state, agency_ops::ReportKind::Fleet);
        let header = fleet_csv.lines().next().expect("header");
        assert!(header.contains("\"courier_id\""));
        assert!(!header.contains("lat"));
        assert!(!header.contains("lng"));
        assert_eq!(fleet_csv.lines().count(), 5);

        let exported = agency_ops::export_report(&mut state, agency_ops::ReportKind::Fleet)
            .expect("owner can export");
        assert_eq!(exported, fleet_csv);
        let event = state
            .agency
            .audit
            .iter()
            .rev()
            .find(|event| event.action == agency_ops::AuditAction::ReportExport)
            .expect("export audit");
        assert!(event.target.contains("Reporte de flota"));
        assert!(event.target.contains("4 filas"));
        assert!(event.reason.is_empty());
        assert!(!event.target.contains("courier_id"));

        // Analyst may export the fleet report only.
        let mut analyst = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        agency::load_sample(&mut analyst);
        agency_ops::set_role_view(&mut analyst, agency_ops::FleetRole::Analyst);
        assert!(agency_ops::export_report(&mut analyst, agency_ops::ReportKind::Fleet).is_some());
        assert!(agency_ops::export_report(&mut analyst, agency_ops::ReportKind::Incidents).is_none());
        assert!(agency_ops::export_report(&mut analyst, agency_ops::ReportKind::Audit).is_none());
        // Auditor may export audit only; Safety incident only.
        let mut auditor = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        agency_ops::set_role_view(&mut auditor, agency_ops::FleetRole::Auditor);
        assert!(agency_ops::export_report(&mut auditor, agency_ops::ReportKind::Audit).is_some());
        assert!(agency_ops::export_report(&mut auditor, agency_ops::ReportKind::Fleet).is_none());
        let mut safety = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        agency_ops::set_role_view(&mut safety, agency_ops::FleetRole::Safety);
        assert!(
            agency_ops::export_report(&mut safety, agency_ops::ReportKind::Incidents).is_some()
        );
        assert!(agency_ops::export_report(&mut safety, agency_ops::ReportKind::Fleet).is_none());

        // Clipboard path: reports panel copies and toasts; audit records export.
        let mut rt = courier_runtime(5, true);
        assert!(rt.find("agency-report-fleet").is_some());
        assert!(rt.find("agency-report-fleet-copy").is_some());
        assert!(rt.find("agency-report-incidents-copy").is_some());
        assert!(rt.find("agency-report-audit-copy").is_some());
        press(&mut rt, "agency-report-fleet-copy");
        assert!(rt.find("toast-0").is_some());
        assert!(rt
            .state
            .agency
            .audit
            .iter()
            .any(|event| event.action == agency_ops::AuditAction::ReportExport));
    }

    #[test]
    fn fleet_ops_persist_and_legacy_defaults() {
        let mut state = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        agency::load_sample(&mut state);
        agency_ops::seed_scene_data(&mut state);
        let now = agency_ops::unix_now();
        state.agency.invites.push(agency_ops::Invite {
            id: 1,
            label: "Turno".to_string(),
            created_at: now,
            expires_at: now + agency_ops::INVITE_TTL_SECS,
            revoked_at: None,
        });
        state.agency.next_invite_id = 2;
        agency_ops::set_retention_days(&mut state, Some(90), Some(30));
        let encoded = persistence::encode(&state);
        for key in [
            "agency_invite=",
            "agency_invite_seq=",
            "agency_incident=",
            "agency_incident_seq=",
            "agency_audit=",
            "agency_audit_seq=",
            "agency_retention=",
            "agency_retention_scope=",
            "agency_diagnostics=",
        ] {
            assert!(encoded.contains(key), "missing {key}");
        }
        assert!(!encoded.contains("role_view"));
        assert!(!encoded.contains("incident_filter"));

        let mut loaded = State::default();
        persistence::apply_text(&mut loaded, &encoded);
        assert_eq!(loaded.agency.invites, state.agency.invites);
        assert_eq!(loaded.agency.incidents, state.agency.incidents);
        assert_eq!(loaded.agency.audit, state.agency.audit);
        assert_eq!(loaded.agency.retention, state.agency.retention);
        assert_eq!(loaded.agency.retention_scope, state.agency.retention_scope);
        assert_eq!(loaded.agency.diagnostics_last, state.agency.diagnostics_last);
        assert_eq!(loaded.agency.next_invite_id, state.agency.next_invite_id);
        assert_eq!(loaded.agency.next_incident_id, state.agency.next_incident_id);
        assert_eq!(loaded.agency.next_audit_id, state.agency.next_audit_id);
        assert_eq!(loaded.agency.role_view, agency_ops::FleetRole::Owner);

        // role_view is session-only even when set before encoding.
        let mut preview = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        agency::load_sample(&mut preview);
        agency_ops::set_role_view(&mut preview, agency_ops::FleetRole::Auditor);
        let preview_encoded = persistence::encode(&preview);
        assert!(!preview_encoded.contains("role_view"));
        let mut preview_loaded = State::default();
        persistence::apply_text(&mut preview_loaded, &preview_encoded);
        assert_eq!(preview_loaded.agency.role_view, agency_ops::FleetRole::Owner);

        // Old prefs without the new keys load with defaults.
        let mut legacy = State::default();
        persistence::apply_text(&mut legacy, "theme_style=mono\nzone=1\n");
        assert!(legacy.agency.invites.is_empty());
        assert!(legacy.agency.incidents.is_empty());
        assert!(legacy.agency.audit.is_empty());
        assert_eq!(legacy.agency.next_invite_id, 1);
        assert_eq!(legacy.agency.next_incident_id, 1);
        assert_eq!(legacy.agency.next_audit_id, 1);
        assert!(legacy.agency.retention.is_default());
        assert!(legacy.agency.diagnostics_last.is_none());
        assert_eq!(legacy.agency.role_view, agency_ops::FleetRole::Owner);

        // Malformed and over-cap lines: keep newest, ignore bad records.
        let mut capped = String::new();
        for id in 1..=70 {
            capped.push_str(&format!("agency_invite={id}|41|1000|1600|0\n"));
        }
        capped.push_str("agency_invite=999|41|bad|1600|0\n");
        capped.push_str("agency_incident=1|1|warp|other|41|open|1|0|\n");
        capped.push_str("agency_audit=1|1|61|root|invite.create|41|\n");
        capped.push_str("agency_retention=2|999|0|5\n");
        capped.push_str("agency_diagnostics=1234\n");
        let mut capped_state = State::default();
        persistence::apply_text(&mut capped_state, &capped);
        assert_eq!(capped_state.agency.invites.len(), agency_ops::MAX_INVITES);
        assert_eq!(capped_state.agency.invites.first().map(|i| i.id), Some(7));
        assert_eq!(capped_state.agency.invites.last().map(|i| i.id), Some(70));
        assert_eq!(capped_state.agency.next_invite_id, 71);
        assert!(capped_state.agency.incidents.is_empty());
        assert!(capped_state.agency.audit.is_empty());
        assert_eq!(capped_state.agency.retention.audit_days, 7);
        assert_eq!(capped_state.agency.retention.incident_days, 365);
        assert!(capped_state.agency.retention.last_applied_at.is_none());
        assert_eq!(capped_state.agency.retention.last_removed, 5);
        assert_eq!(capped_state.agency.diagnostics_last, Some(1234));

        // Sequence bumps past the highest id regardless of line order.
        let mut ordered = State::default();
        persistence::apply_text(
            &mut ordered,
            "agency_invite_seq=2\nagency_invite=5|41|1000|1600|0\n",
        );
        assert_eq!(ordered.agency.next_invite_id, 6);

        // New-owner rebinding starts a fresh agency; legacy ownerless adoption
        // preserves roster and new records while closing modals and filters.
        let mut rebound = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        agency::load_sample(&mut rebound);
        agency_ops::seed_scene_data(&mut rebound);
        rebound.agency.owner = Some("ana@lumon.cr".to_string());
        agency_ops::set_role_view(&mut rebound, agency_ops::FleetRole::Analyst);
        agency::bind_owner(&mut rebound, "otro@lumon.cr");
        assert_eq!(rebound.agency.owner.as_deref(), Some("otro@lumon.cr"));
        assert!(rebound.agency.invites.is_empty());
        assert!(rebound.agency.incidents.is_empty());
        assert!(rebound.agency.audit.is_empty());
        assert!(rebound.agency.retention.is_default());
        assert!(rebound.agency.diagnostics_last.is_none());
        assert_eq!(rebound.agency.role_view, agency_ops::FleetRole::Owner);
        assert!(rebound.agency.confirm_modal.is_none());

        let mut legacy_owner = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        agency::load_sample(&mut legacy_owner);
        agency_ops::seed_scene_data(&mut legacy_owner);
        let invites_before = legacy_owner.agency.invites.len();
        let incidents_before = legacy_owner.agency.incidents.len();
        agency_ops::set_role_view(&mut legacy_owner, agency_ops::FleetRole::Safety);
        legacy_owner.agency.incident_filter = agency_ops::IncidentFilter::Open;
        legacy_owner.agency.invite_modal = Some(agency_ops::InviteDraft::default());
        let audit_before = legacy_owner.agency.audit.len();
        agency::bind_owner(&mut legacy_owner, "nuevo@lumon.cr");
        assert_eq!(legacy_owner.agency.owner.as_deref(), Some("nuevo@lumon.cr"));
        assert_eq!(legacy_owner.agency.invites.len(), invites_before);
        assert_eq!(legacy_owner.agency.incidents.len(), incidents_before);
        assert_eq!(legacy_owner.agency.audit.len(), audit_before);
        assert!(legacy_owner.agency.invite_modal.is_none());
        assert!(legacy_owner.agency.incident_modal.is_none());
        assert!(legacy_owner.agency.confirm_modal.is_none());
        assert_eq!(legacy_owner.agency.role_view, agency_ops::FleetRole::Owner);
        assert_eq!(legacy_owner.agency.incident_filter, agency_ops::IncidentFilter::All);
    }

    #[test]
    fn sign_out_and_session_clear_close_fleet_modals() {
        let (store, dir) = test_auth_store("fleet_modals");
        let mut state = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        agency::load_sample(&mut state);
        agency_ops::seed_scene_data(&mut state);
        agency_ops::set_role_view(&mut state, agency_ops::FleetRole::Auditor);
        state.agency.invite_modal = Some(agency_ops::InviteDraft::default());
        state.agency.incident_modal = Some(agency_ops::IncidentModal::New(Default::default()));
        state.agency.confirm_modal = Some(agency_ops::ConfirmDraft {
            kind: agency_ops::ConfirmKind::ApplyRetention,
            reason: Default::default(),
            error: None,
        });
        auth::sign_out_in(&mut state, &store);
        assert!(state.agency.invite_modal.is_none());
        assert!(state.agency.incident_modal.is_none());
        assert!(state.agency.confirm_modal.is_none());
        assert_eq!(state.agency.role_view, agency_ops::FleetRole::Owner);
        let _ = std::fs::remove_dir_all(dir);

        // Session clear closes the new modals and settings recognizes the new
        // session/prefs state through its dirty flags.
        let mut rt = Runtime::new(
            State {
                selected: 4,
                agency: agency::AgencyState {
                    invite_modal: Some(agency_ops::InviteDraft::default()),
                    incident_modal: Some(agency_ops::IncidentModal::New(Default::default())),
                    confirm_modal: Some(agency_ops::ConfirmDraft {
                        kind: agency_ops::ConfirmKind::ApplyRetention,
                        reason: Default::default(),
                        error: None,
                    }),
                    ..Default::default()
                },
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        open_settings_section(&mut rt, 6);
        press(&mut rt, "settings-clear-session");
        press(&mut rt, "settings-confirm-reset");
        assert!(rt.state.agency.invite_modal.is_none());
        assert!(rt.state.agency.incident_modal.is_none());
        assert!(rt.state.agency.confirm_modal.is_none());

        let mut prefs_rt = Runtime::new(
            State {
                selected: 4,
                agency: agency::AgencyState {
                    invites: vec![agency_ops::Invite {
                        id: 1,
                        label: "Local".to_string(),
                        created_at: 1000,
                        expires_at: 1600,
                        revoked_at: None,
                    }],
                    next_invite_id: 2,
                    retention: agency_ops::RetentionPolicy {
                        audit_days: 90,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        prefs_rt.frame(0.0);
        open_settings_section(&mut prefs_rt, 6);
        press(&mut prefs_rt, "settings-reset-prefs");
        press(&mut prefs_rt, "settings-confirm-reset");
        assert!(prefs_rt.state.agency.invites.is_empty());
        assert_eq!(prefs_rt.state.agency.next_invite_id, 1);
        assert!(prefs_rt.state.agency.retention.is_default());
    }

    #[test]
    fn fleet_scenes_render() {
        for (scene, scroll_key) in [
            ("courier-invitations", "agency-invites-scroll"),
            ("courier-incidents", "agency-incidents-scroll"),
            ("courier-reports", "agency-reports-scroll"),
            ("courier-administration", "agency-admin-scroll"),
        ] {
            let mut state = State::default();
            apply_scene(scene, &mut state);
            let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
            rt.frame(0.0);
            assert!(rt.find(scroll_key).is_some(), "{scene} scroll");
            match scene {
                "courier-invitations" => {
                    assert!(rt.find("agency-invites-empty").is_some());
                    assert!(rt.find("agency-invites-new").is_none());
                    assert!(rt.find("agency-invites-list").is_none());
                }
                "courier-incidents" => {
                    assert!(rt.find("agency-incidents-empty").is_some());
                    assert!(rt.find("agency-incidents-add-courier").is_some());
                    assert!(rt.find("agency-incident-filter-0").is_some());
                }
                "courier-reports" => {
                    assert!(rt.find("agency-report-fleet").is_some());
                    assert!(rt.find("agency-report-fleet-copy").is_some());
                    assert!(rt.find("agency-report-incidents").is_some());
                    assert!(rt.find("agency-report-audit").is_some());
                }
                "courier-administration" => {
                    assert!(rt.find("agency-node-card").is_some());
                    assert!(rt.find("agency-node-badge").is_some());
                    assert!(rt.find("agency-retention-card").is_some());
                    assert!(rt.find("agency-audit-card").is_some());
                    assert!(rt.find("admin-tech-open").is_some());
                    assert!(rt.find("admin-advanced-open").is_some());
                }
                _ => {}
            }
        }
    }

    #[test]
    fn node_dashboard_roster_admin_and_reports_use_node_data() {
        let mut state = node_test_state(fleet_node::FleetStatus::Online, None, true);
        state.selected = 0;
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("agency-scroll").is_some());
        assert!(rt.find("agency-map").is_some());
        assert!(rt.find("agency-node-pin-0").is_some(), "fresh node GPS pin");
        assert!(rt.find("agency-node-detail").is_some());
        assert!(rt.find("agency-kpi-locations").is_some());

        press(&mut rt, "nav-1");
        assert!(rt.find("agency-node-roster-list").is_some());
        assert!(rt.find("agency-node-courier-0").is_some());

        press(&mut rt, "nav-4");
        assert!(rt.find("agency-incidents-list").is_some());
        assert!(rt.find("agency-incident-0").is_some());
        assert!(rt.find("agency-incident-resolve-0").is_some());

        press(&mut rt, "nav-5");
        assert!(rt.find("agency-report-fleet").is_some());
        assert!(rt.find("agency-report-fleet-copy").is_some());

        press(&mut rt, "nav-6");
        assert!(rt.find("agency-node-card").is_some());
        assert!(rt.find("agency-node-badge").is_some());
        assert!(rt.find("agency-node-status").is_some());
        assert!(rt.find("agency-audit-card").is_some());
        assert!(rt.find("agency-audit-list").is_none());
        rt.update(|state, _tx| {
            state.agency.admin_tech_open = true;
            state.agency.admin_audit_open = true;
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-audit-list").is_some());
        assert!(rt.find("agency-node-row-service").is_some());
    }

    #[test]
    fn node_priority_panel_shows_connection_availability_and_open_incidents() {
        let mut state = node_test_state(fleet_node::FleetStatus::Online, None, true);
        state.selected = 0;
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("agency-priority").is_some());
        assert!(rt.find("agency-priority-connection").is_some());
        assert!(rt.find("agency-priority-availability").is_some());
        assert!(rt.find("agency-priority-incidents").is_some());
        press(&mut rt, "agency-priority-availability");
        assert_eq!(rt.state.selected, 1);
        press(&mut rt, "nav-0");
        press(&mut rt, "agency-priority-incidents");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.selected, 4);
        assert!(rt.find("agency-incidents-list").is_some());
    }

    #[test]
    fn node_roster_is_virtualized_searchable_and_syncs_map_selection() {
        let now = fleet_node::unix_ms();
        let mut state = node_test_state(fleet_node::FleetStatus::Online, None, true);
        state.fleet.couriers = (0..120)
            .map(|i| node_test_courier(&format!("member-{i:05}"), now, now - 1000))
            .collect();
        state.fleet.selected_member = None;
        state.selected = 1;
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("agency-node-roster-list").is_some());
        assert!(rt.find("agency-node-roster-viewport").is_some());
        assert!(rt.find("agency-node-roster-rows").is_some());
        assert!(rt.find("agency-node-courier-0").is_some());
        assert!(
            rt.find("agency-node-courier-119").is_none(),
            "far roster rows stay virtualized out of the mount window"
        );
        rt.update(|_, tx| {
            tx.scroll_to_instant("agency-node-roster-viewport", 0.0, 30_000.0)
        });
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
        assert!(
            rt.find("agency-node-courier-119").is_some(),
            "scrolling the virtual viewport mounts the last courier"
        );

        press(&mut rt, "agency-roster-search-input");
        rt.paste("00117");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.roster_query.text, "00117");
        assert!(rt.find("agency-node-courier-0").is_some());
        press(&mut rt, "agency-node-courier-0");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.selected, 0, "selection returns to the live map");
        assert_eq!(
            rt.state.fleet.selected_member.as_deref(),
            Some("member-00117")
        );
        assert!(rt.find("agency-map").is_some());
        assert!(rt.find("agency-node-detail").is_some());

        rt.update(|state, _| {
            state.selected = 1;
            state.roster_query.replace_text("no-existe-xyz");
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-roster-filter-empty").is_some());
        assert!(rt.find("agency-node-courier-0").is_none());
    }

    #[test]
    fn agency_map_zoom_switches_to_manual_and_center_restores_auto_fit() {
        let mut state = node_test_state(fleet_node::FleetStatus::Online, None, true);
        state.selected = 0;
        let auto = crate::agency::map_view(&state);
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("agency-map-zoom-in").is_some());
        assert!(rt.find("agency-map-zoom-out").is_some());
        assert!(rt.find("agency-map-center").is_some());

        press(&mut rt, "agency-map-zoom-in");
        assert!(rt.state.agency.map_center.is_some(), "manual center");
        assert_eq!(
            rt.state.agency.map_zoom,
            Some((auto.2 + 1).min(15)),
            "manual zoom caps at street level"
        );
        assert_ne!(crate::agency::map_view(&rt.state), auto);

        press(&mut rt, "agency-map-center");
        assert!(rt.state.agency.map_center.is_none());
        assert!(rt.state.agency.map_zoom.is_none());
        assert_eq!(crate::agency::map_view(&rt.state), auto);

        // Dragging pans live and keeps the manual center after release.
        let (mx, my) = rt.find("agency-map").expect("map");
        let drag_x = mx + 120.0;
        let drag_y = my + 40.0;
        let before_drag = crate::agency::map_view(&rt.state);
        rt.pointer_down(drag_x, drag_y);
        rt.pointer_move(drag_x + 60.0, drag_y + 20.0);
        rt.frame(1.0 / 60.0);
        let dragged = crate::agency::map_view(&rt.state);
        assert_ne!(dragged, before_drag, "map pans while dragging");
        assert!(rt.state.agency.map_center.is_some());
        rt.pointer_up(drag_x + 60.0, drag_y + 20.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(crate::agency::map_view(&rt.state), dragged);

        // Plain wheel zooms the focused map.
        let zoom_before = dragged.2;
        rt.wheel_event(rune::WheelEvent::new(0.0, -40.0).at(drag_x, drag_y));
        rt.frame(1.0 / 60.0);
        assert_eq!(
            rt.state.agency.map_zoom,
            Some((zoom_before + 1).min(15))
        );
        rt.wheel_event(rune::WheelEvent::new(0.0, 40.0).at(drag_x, drag_y));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.agency.map_zoom, Some(zoom_before));
    }

    #[test]
    fn administration_audit_uses_virtual_rows() {
        let mut state = node_test_state(fleet_node::FleetStatus::Online, None, true);
        state.selected = 6;
        let now = fleet_node::unix_ms();
        state.fleet.audit = (1..=300i64)
            .map(|id| fleet_protocol::types::AuditEvent {
                id,
                actor_id: "admin".into(),
                action: "incident.updated".into(),
                target_id: Some(format!("incident-{id}")),
                reason: Some(format!("reason {id}")),
                created_at: now.saturating_sub(id * 1_000),
            })
            .collect();
        state.agency.admin_audit_open = true;
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("agency-audit-list").is_some());
        assert!(rt.find("agency-audit-viewport").is_some());
        assert!(rt.find("agency-audit-300").is_some());
        assert!(
            rt.find("agency-audit-1").is_none(),
            "far-off audit rows stay unmounted"
        );
        rt.update(|_, tx| tx.scroll_to_instant("agency-audit-viewport", 0.0, 40_000.0));
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
        assert!(
            rt.find("agency-audit-1").is_some(),
            "scrolling mounts the oldest row"
        );
    }

    #[test]
    fn node_panel_picker_selects_courier_and_keeps_detail_in_sync() {
        let mut state = node_test_state(fleet_node::FleetStatus::Online, None, true);
        state.selected = 0;
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("agency-node-picker-0").is_some());
        assert!(rt.find("agency-node-detail").is_some());
        rt.update(|state, _tx| state.fleet.selected_member = None);
        rt.frame(1.0 / 60.0);
        // Effective selection still drives the detail card and picker.
        assert!(rt.find("agency-node-detail").is_some());
        press(&mut rt, "agency-node-picker-0");
        assert_eq!(
            rt.state.fleet.selected_member.as_deref(),
            Some("member-12345678")
        );
    }

    #[test]
    fn node_incident_consult_opens_premium_detail_modal() {
        let mut state = node_test_state(fleet_node::FleetStatus::Online, None, true);
        state.selected = 4;
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("agency-incident-view-0").is_some());
        press(&mut rt, "agency-incident-view-0");
        assert!(rt.find("agency-incident-detail").is_some());
        assert!(rt.find("agency-incident-detail-description").is_some());
        assert!(rt.find("agency-incident-detail-timeline").is_some());
        assert!(rt.find("agency-incident-detail-ack").is_some());
        assert!(rt.find("agency-incident-detail-close").is_some());
        press(&mut rt, "agency-incident-detail-close");
        assert!(rt.find("agency-incident-detail").is_none());
        assert!(rt.state.agency.incident_detail.is_none());
    }

    #[test]
    fn node_roster_remove_opens_confirmation_and_revoked_rows_hide() {
        let mut state = node_test_state(fleet_node::FleetStatus::Online, None, true);
        state.selected = 1;
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("agency-node-remove-0").is_some());
        press(&mut rt, "agency-node-remove-0");
        assert!(rt.find("agency-confirm-form").is_some());
        assert!(matches!(
            rt.state.agency.confirm_modal.as_ref().map(|draft| &draft.kind),
            Some(crate::agency_ops::ConfirmKind::RemoveNodeCourier(id))
                if id == "member-12345678"
        ));

        // A revoked courier disappears from the active roster (the node keeps
        // the audit record and count).
        rt.update(|state, _tx| {
            state.fleet.couriers[0].member.status = "revoked".into();
            state.agency.confirm_modal = None;
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-node-courier-0").is_none());
    }

    #[test]
    fn revoked_courier_delete_opens_confirmation_from_roster_and_panel_detail() {
        let mut state = node_test_state(fleet_node::FleetStatus::Online, None, true);
        state.fleet.couriers[0].member.status = "revoked".into();
        state.selected = 1;
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("agency-node-courier-0").is_none());
        assert!(rt.find("agency-node-revoked-card-0").is_some());
        press(&mut rt, "agency-node-delete-revoked-0");
        assert!(rt.find("agency-confirm-form").is_some());
        assert!(matches!(
            rt.state.agency.confirm_modal.as_ref().map(|draft| &draft.kind),
            Some(crate::agency_ops::ConfirmKind::DeleteNodeCourier(id))
                if id == "member-12345678"
        ));

        // Panel: selecting the revoked chip reveals the permanent delete action
        // in the selected-courier detail.
        rt.update(|state, _tx| {
            state.agency.confirm_modal = None;
            state.selected = 0;
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-node-picker-0").is_some());
        assert!(rt.find("agency-node-detail-delete").is_some());
        press(&mut rt, "agency-node-detail-delete");
        assert!(matches!(
            rt.state.agency.confirm_modal.as_ref().map(|draft| &draft.kind),
            Some(crate::agency_ops::ConfirmKind::DeleteNodeCourier(id))
                if id == "member-12345678"
        ));
    }

    #[test]
    fn agency_map_never_falls_back_to_another_raster_while_panning() {
        let mut state = node_test_state(fleet_node::FleetStatus::Online, None, true);
        state.selected = 0;
        state.cloud.enabled = true;
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(
            rt.find("agency-map-img").is_none(),
            "interactive tile map must not flash the bundled raster"
        );
        assert!(rt.find("agency-node-pin-0").is_some());

        let (mx, my) = rt.find("agency-map").expect("map");
        rt.wheel_event(rune::WheelEvent::new(0.0, -40.0).at(mx, my));
        rt.frame(1.0 / 60.0);
        assert!(rt.find("agency-map-img").is_none());
        assert!(rt.find("agency-node-pin-0").is_some());
    }

    #[test]
    fn settings_map_card_configures_layer_detail_follow_and_sync() {
        let mut state = State {
            role: Role::CourierAdmin,
            selected: 7,
            ..State::default()
        };
        state.left_tab = 7;
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        open_settings_section(&mut rt, 1);
        assert!(rt.find("settings-map-card").is_some());

        press(&mut rt, "settings-map-layer-streets");
        assert_eq!(rt.state.map_layer, map_tiles::MapLayer::Streets);
        press(&mut rt, "settings-map-layer-minimal");
        assert_eq!(rt.state.map_layer, map_tiles::MapLayer::Minimal);
        press(&mut rt, "settings-map-layer-dark");
        assert_eq!(rt.state.map_layer, map_tiles::MapLayer::Dark);
        assert!(rt.find("settings-map-detail-wide").is_none());
        rt.update(|state, _tx| state.map_advanced_open = true);
        rt.frame(1.0 / 60.0);
        press(&mut rt, "settings-map-detail-wide");
        assert_eq!(rt.state.map_detail, map_tiles::MapDetail::Wide);
        press(&mut rt, "settings-map-detail-neighborhood");
        assert_eq!(rt.state.map_detail, map_tiles::MapDetail::Neighborhood);

        press(&mut rt, "settings-map-follow-manual");
        assert!(!rt.state.map_auto_fit);
        assert!(rt.state.agency.map_center.is_some());
        press(&mut rt, "settings-map-follow-live");
        assert!(rt.state.map_auto_fit);
        assert!(rt.state.agency.map_center.is_none());

        press(&mut rt, "settings-map-sync-20");
        assert_eq!(rt.state.map_sync_secs, 20);
        press(&mut rt, "settings-map-sync-manual");
        assert_eq!(rt.state.map_sync_secs, 0);
    }

    #[test]
    fn node_status_states_render_connecting_error_and_stale_markers() {
        // Connecting with no data yet.
        let mut connecting = node_test_state(fleet_node::FleetStatus::Connecting, None, false);
        connecting.selected = 0;
        let mut rt = Runtime::new(connecting, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("agency-node-loading").is_some());
        assert!(rt.find("agency-map").is_none());

        // Reconnecting with stale GPS: data stays visible but no pin is drawn
        // as a current position.
        let now = fleet_node::unix_ms();
        let stale = node_test_state(
            fleet_node::FleetStatus::Reconnecting,
            Some(now - fleet_node::STALE_AFTER_MS - 30_000),
            true,
        );
        let mut stale_rt = Runtime::new(stale, view::view, (1280.0, 800.0), env_dark());
        stale_rt.frame(0.0);
        assert!(stale_rt.find("agency-map").is_some());
        assert!(
            stale_rt.find("agency-node-pin-0").is_none(),
            "stale GPS is never drawn as current"
        );
        assert!(stale_rt.find("agency-node-detail").is_some());
        assert!(stale_rt.find("agency-node-legend").is_some());

        // Error with no data.
        let error = node_test_state(
            fleet_node::FleetStatus::Error("Sin conexión".to_string()),
            None,
            false,
        );
        let mut error_rt = Runtime::new(error, view::view, (1280.0, 800.0), env_dark());
        error_rt.frame(0.0);
        assert!(error_rt.find("agency-node-error").is_some());
    }

    #[test]
    fn node_invite_qr_copy_and_one_time_warning_render_in_memory() {
        let now = fleet_node::unix_ms();
        let join_url = "pymeshub://fleet/join?node=node-demo&token=tok_ABC-123";
        let qr = fleet_protocol::qr::generate_qr(join_url).unwrap();
        let mut state = node_test_state(fleet_node::FleetStatus::Online, None, true);
        state.selected = 3;
        state.fleet.created_invite = Some(fleet_node::CreatedInvite {
            id: "invite-12345678".into(),
            token: "tok_ABC-123".into(),
            join_url: join_url.into(),
            expires_at: now + 600_000,
            created_at: now,
            note: Some("Turno tarde".into()),
            qr_size: qr.size,
            qr_modules: qr.modules,
        });
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("agency-invite-qr").is_some(), "real QR grid");
        assert!(rt.find("agency-invite-code").is_some(), "visible pairing code");
        assert!(rt.find("agency-invite-copy-link").is_some());
        assert!(rt.find("agency-invite-copy-token").is_some());
        assert!(rt.find("agency-invite-one-time-warning").is_some());
        assert!(rt.find("agency-invite-dismiss").is_some());

        press(&mut rt, "agency-invite-copy-token");
        assert!(rt.find("toast-0").is_some());
        press(&mut rt, "agency-invite-dismiss");
        assert!(rt.state.fleet.created_invite.is_none());
        assert!(rt.find("agency-invite-qr").is_none());

        // The token/config secret never survives into prefs.
        let encoded = persistence::encode(&rt.state);
        assert!(!encoded.contains("tok_ABC-123"));
        assert!(!encoded.contains("fleet-test-admin-token"));
    }

    #[test]
    fn node_offline_blocks_actions_and_never_falls_back_to_local() {
        assert_eq!(State::default().fleet.status, fleet_node::FleetStatus::Disabled);
        assert_eq!(
            State::default().fleet.status.detail_label(),
            "Solo datos locales"
        );

        for (selected, key) in [
            (0, "agency-node-error"),
            (1, "agency-node-roster-error"),
            (3, "agency-node-invites-error"),
            (4, "agency-node-incidents-error"),
        ] {
            let mut state = node_test_state(
                fleet_node::FleetStatus::Error("Sin conexión".to_string()),
                None,
                false,
            );
            state.selected = selected;
            let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
            rt.frame(0.0);
            assert!(rt.find(key).is_some(), "offline state key {key}");
            assert!(rt.find("agency-map").is_none());
        }
        let mut admin = node_test_state(
            fleet_node::FleetStatus::Error("Sin conexión".to_string()),
            None,
            false,
        );
        admin.selected = 6;
        let mut admin_rt = Runtime::new(admin, view::view, (1280.0, 800.0), env_dark());
        admin_rt.frame(0.0);
        assert!(admin_rt.find("agency-node-error-detail").is_some());

        // Offline mutations fail honestly and never create local records.
        let mut state = node_test_state(
            fleet_node::FleetStatus::Error("Sin conexión".to_string()),
            None,
            false,
        );
        agency_ops::open_invite(&mut state);
        if let Some(draft) = state.agency.invite_modal.as_mut() {
            draft.label.replace_text("Turno tarde");
        }
        assert!(!agency_ops::save_invite(&mut state));
        assert!(state.agency.invites.is_empty());
        assert!(matches!(
            &state.agency.invite_modal,
            Some(agency_ops::InviteDraft { error: Some(error), .. }) if error.contains("Sin conexión")
        ));
        agency_ops::close_invite(&mut state);

        agency_ops::open_new_incident(&mut state);
        assert!(state.agency.incident_modal.is_some());
        if let Some(agency_ops::IncidentModal::New(draft)) = state.agency.incident_modal.as_mut() {
            draft.description.replace_text("Cruce sin visibilidad");
        }
        assert!(!agency_ops::save_incident(&mut state));
        assert!(state.agency.incidents.is_empty());
    }

    #[test]
    fn idle_invite_expiry_redraw_is_bounded_and_does_not_force_courier_refresh() {
        let mut state = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        agency::load_sample(&mut state);
        let mut tx = rune::Tx::default();
        assert!(agency::advance(&mut state, 0.0, &mut tx));
        let refresh_count = state.agency.refresh_count;
        let real = agency_ops::unix_now();
        state.agency.now_epoch = real.saturating_sub(10);
        state.agency.invites.push(agency_ops::Invite {
            id: 1,
            label: "Vence pronto".to_string(),
            created_at: real.saturating_sub(20),
            expires_at: real.saturating_sub(5),
            revoked_at: None,
        });
        assert!(
            agency::advance(&mut state, 1.0, &mut tx),
            "idle expiry must request a redraw even when the 5-minute refresh is not due"
        );
        assert_eq!(state.agency.refresh_count, refresh_count);
        assert!(
            !agency::advance(&mut state, 1.0, &mut tx),
            "expiry redraw is recorded once and stays bounded"
        );
    }

    #[test]
    fn role_view_resets_on_profile_switch_and_settings_session_clear() {
        let mut state = State {
            role: Role::CourierAdmin,
            ..State::default()
        };
        agency::load_sample(&mut state);
        assert!(agency_ops::set_role_view(
            &mut state,
            agency_ops::FleetRole::Auditor
        ));
        state.set_role(Role::Negocio);
        assert_eq!(state.agency.role_view, agency_ops::FleetRole::Owner);
        state.set_role(Role::CourierAdmin);
        assert!(agency_ops::set_role_view(
            &mut state,
            agency_ops::FleetRole::Analyst
        ));
        state.cycle_profile();
        assert_eq!(state.role, Role::Negocio);
        assert_eq!(state.agency.role_view, agency_ops::FleetRole::Owner);

        let preview = State {
            role: Role::CourierAdmin,
            selected: 7,
            agency: agency::AgencyState {
                role_view: agency_ops::FleetRole::Auditor,
                ..Default::default()
            },
            ..State::default()
        };
        let mut rt = Runtime::new(preview, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        open_settings_section(&mut rt, 6);
        assert!(rt.find("settings-clear-session").is_some());
        press(&mut rt, "settings-clear-session");
        press(&mut rt, "settings-confirm-reset");
        assert_eq!(rt.state.agency.role_view, agency_ops::FleetRole::Owner);
    }

    #[test]
    fn courier_admin_can_set_user_location_with_input() {
        let mut rt = Runtime::new(
            State {
                role: Role::CourierAdmin,
                selected: 7,
                ..State::default()
            },
            view::view,
            (1280.0, 800.0),
            env_dark(),
        );
        rt.frame(0.0);
        open_settings_section(&mut rt, 1);
        assert!(rt.find("settings-user-location").is_some());
        press(&mut rt, "user-location-change");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("location-dialog").is_some(), "modal mounted for Courier admin");
        assert!(rt.find("location-label").is_some());
        assert!(rt.find("location-lat").is_some());
        assert!(rt.find("location-lng").is_some());
        assert!(rt.find("location-geocode").is_some());
        assert!(rt.find("location-use-device").is_some());
        assert!(rt.find("zone-pills").is_none(), "no hardcoded zone pills");

        press(&mut rt, "location-apply");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("location-error").is_some(), "input required");
        assert!(rt.state.user_location.is_none());

        rt.state
            .location_draft
            .label
            .replace_text("Oficina central");
        rt.state.location_draft.lat.replace_text("9.9912");
        rt.state.location_draft.lng.replace_text("-83.0341");
        rt.frame(1.0 / 60.0);
        press(&mut rt, "location-apply");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("location-dialog").is_none());
        let loc = rt.state.user_location.as_ref().expect("location saved");
        assert_eq!(loc.label, "Oficina central");
        assert!(rt.find("user-location-label").is_some());
    }

    #[test]
    fn location_modal_map_supports_mouse_pan_zoom_and_pick() {
        let mut state = State::default();
        location::open_modal(&mut state);
        state.location_draft.lat.replace_text("9.9912");
        state.location_draft.lng.replace_text("-83.0341");
        let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
        rt.frame(0.0);
        assert!(rt.find("location-dialog").is_some());
        assert!(rt.find("location-map-zoom-in").is_some());
        assert!(rt.find("location-map-zoom-out").is_some());
        let (mx, my) = rt.find("osm-map").expect("map rendered");

        // Zoom controls work for Cliente, not only Negocio.
        let z0 = location::location_view_zoom(&rt.state);
        let max_z = rt.state.map_layer.max_display_zoom();
        press(&mut rt, "location-map-zoom-in");
        rt.frame(0.0);
        assert_eq!(
            location::location_view_zoom(&rt.state),
            (z0 + 1).min(max_z)
        );
        press(&mut rt, "location-map-zoom-out");
        rt.frame(0.0);
        assert_eq!(location::location_view_zoom(&rt.state), z0);

        // Plain mouse wheel zooms the location map without Ctrl.
        rt.wheel_event(rune::WheelEvent::new(0.0, -40.0).at(mx, my));
        rt.frame(1.0 / 60.0);
        assert_eq!(
            location::location_view_zoom(&rt.state),
            (z0 + 1).min(max_z)
        );
        rt.wheel_event(rune::WheelEvent::new(0.0, 40.0).at(mx, my));
        rt.frame(1.0 / 60.0);
        assert_eq!(location::location_view_zoom(&rt.state), z0);

        // Clicking the map picks coordinates and labels an empty place name.
        rt.pointer_down(mx + 40.0, my + 12.0);
        rt.pointer_up(mx + 40.0, my + 12.0);
        for _ in 0..2 {
            rt.frame(1.0 / 60.0);
        }
        let picked_lat: f32 = rt
            .state
            .location_draft
            .lat
            .text
            .parse()
            .expect("lat picked");
        let picked_lng: f32 = rt
            .state
            .location_draft
            .lng
            .text
            .parse()
            .expect("lng picked");
        assert!(location::valid_coords(picked_lat, picked_lng));
        assert!(
            (picked_lat - 9.9912).abs() > 1e-5 || (picked_lng + 83.0341).abs() > 1e-5,
            "click moved the picked point"
        );
        assert_eq!(rt.state.location_draft.label.text, "Ubicación en el mapa");
        let picked = (picked_lat, picked_lng);
        assert!(rt.state.location_draft.map_center.is_some());

        // Dragging pans the viewport live without overwriting the picked point.
        let before_pan = rt.state.location_draft.map_center;
        rt.pointer_down(mx, my);
        rt.pointer_move(mx + 60.0, my + 12.0);
        rt.frame(1.0 / 60.0);
        let live_center = rt
            .state
            .location_draft
            .map_center
            .expect("panned center");
        assert_ne!(
            Some(live_center),
            before_pan,
            "map pans live while dragging"
        );
        rt.pointer_up(mx + 60.0, my + 12.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(
            rt.state.location_draft.map_center,
            Some(live_center),
            "releasing keeps the panned center"
        );
        let lat_after: f32 = rt.state.location_draft.lat.text.parse().unwrap();
        let lng_after: f32 = rt.state.location_draft.lng.text.parse().unwrap();
        assert_eq!(
            (lat_after, lng_after),
            picked,
            "dragging does not overwrite the picked point"
        );

        press(&mut rt, "location-apply");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("location-dialog").is_none());
        let saved = rt.state.user_location.expect("saved location");
        assert_eq!((saved.lat, saved.lng), picked);
    }

    #[test]
    fn shell_hosted_window_controls_emit_actions_on_landing_gate_and_app() {
        use std::sync::{Arc, Mutex};
        let actions = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&actions);
        crate::host_mode::set_window_action_requester(move |action| {
            sink.lock().unwrap().push(action);
        });
        crate::host_mode::set_shell_hosted_for_test(true);
        for (label, landing, gate, controls_x) in [
            ("landing", true, false, [1168.0, 1210.0, 1252.0]),
            ("gate", false, true, [1168.0, 1210.0, 1252.0]),
            ("app", false, false, [1164.0, 1206.0, 1248.0]),
        ] {
            let mut state = State::default();
            state.landing = landing;
            state.location_setup = gate;
            state.auth.open = false;
            let mut rt = Runtime::new(state, view::view, (1280.0, 800.0), env_dark());
            rt.frame(0.0);
            let y = if label == "app" { 20.0 } else { 22.0 };
            let before = actions.lock().unwrap().len();
            for x in controls_x {
                rt.pointer_down(x, y);
                rt.pointer_up(x, y);
                rt.frame(1.0 / 60.0);
            }
            let after = actions.lock().unwrap().len();
            assert_eq!(after - before, 3, "controls should respond on {label}");
        }
        crate::host_mode::set_shell_hosted_for_test(false);
        let recorded = actions.lock().unwrap().clone();
        assert_eq!(recorded.len(), 9, "actions={recorded:?}");
    }
}
