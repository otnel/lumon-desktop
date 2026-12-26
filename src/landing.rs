//! Full-window landing cover for the desktop app.
//!
//! Shows the LUMON wordmark, a one-line neighborhood promise and two stacked
//! actions over an Ultramar field scattered with LUMON beacons and citrus
//! slices. The bundled coconut world sits in the bottom-right corner. It is
//! the branded entry shown on launch and after sign-out; its buttons route to
//! the existing register / sign-in screens or straight into a saved session.

use rune::{
    Color, El, Family, Icon, LoopSpec, SurfaceFit, TextStyle, col, el, icon, row, text,
};

use crate::State;
use crate::auth::Screen;
use crate::icons::BEACON;
use crate::view::interactive;

const ULTRA: &str = "#244fdf";
const ULTRA_LIGHT: &str = "#4d79ff";
const INK: &str = "#0c1a39";
const INK_DEEP: &str = "#07112b";
const CREAM: &str = "#fffbe6";
const WHITE: &str = "#fffdf5";

fn c(value: &str) -> Color {
    rune::hex(value).expect("valid landing colour")
}

/// Citrus slice doodle for the floating field; original LUMON geometry.
const CITRUS_ICON: Icon = Icon::svg(
    "lumon-citrus",
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="8.6"/><path d="M12 3.4v17.2M3.4 12h17.2M5.9 5.9l12.2 12.2M18.1 5.9 5.9 18.1"/><circle cx="12" cy="12" r="1.15" fill="currentColor" stroke="none"/></svg>"#,
);

/// (x fraction, y fraction, size pt, start rotation rad, alpha, spin period s, delay s)
const BEACONS: &[(f32, f32, f32, f32, f32, f64, f64)] = &[
    (0.055, 0.105, 34.0, 0.25, 0.80, 44.0, 0.0),
    (0.155, 0.235, 22.0, -0.35, 0.56, 52.0, 4.0),
    (0.275, 0.085, 18.0, 0.45, 0.62, 48.0, 8.0),
    (0.405, 0.165, 17.0, -0.20, 0.46, 58.0, 2.0),
    (0.545, 0.095, 25.0, 0.30, 0.60, 46.0, 5.0),
    (0.700, 0.165, 17.0, -0.45, 0.50, 54.0, 9.0),
    (0.840, 0.100, 29.0, 0.40, 0.74, 42.0, 3.0),
    (0.925, 0.255, 21.0, -0.30, 0.60, 56.0, 7.0),
    (0.050, 0.380, 19.0, 0.20, 0.50, 50.0, 1.0),
    (0.105, 0.605, 27.0, -0.40, 0.62, 46.0, 6.0),
    (0.225, 0.750, 17.0, 0.30, 0.46, 60.0, 4.0),
    (0.360, 0.885, 23.0, -0.20, 0.56, 52.0, 2.0),
    (0.780, 0.820, 21.0, 0.50, 0.58, 48.0, 8.0),
    (0.905, 0.655, 33.0, -0.30, 0.72, 44.0, 0.0),
    (0.655, 0.905, 17.0, 0.25, 0.44, 56.0, 5.0),
    (0.465, 0.785, 15.0, -0.40, 0.34, 64.0, 10.0),
];

const CITRUS: &[(f32, f32, f32, f32, f32, f64, f64)] = &[
    (0.110, 0.155, 27.0, 0.15, 0.74, 52.0, 1.0),
    (0.245, 0.320, 19.0, -0.25, 0.52, 44.0, 6.0),
    (0.470, 0.090, 16.0, 0.35, 0.48, 60.0, 3.0),
    (0.635, 0.235, 22.0, -0.20, 0.54, 50.0, 8.0),
    (0.865, 0.185, 18.0, 0.30, 0.55, 46.0, 4.0),
    (0.955, 0.410, 26.0, -0.15, 0.64, 54.0, 2.0),
    (0.165, 0.520, 16.0, 0.40, 0.44, 58.0, 9.0),
    (0.295, 0.640, 22.0, -0.30, 0.44, 48.0, 5.0),
    (0.760, 0.690, 18.0, 0.20, 0.46, 62.0, 7.0),
    (0.500, 0.915, 24.0, -0.35, 0.48, 50.0, 0.0),
];

const DOTS: &[(f32, f32, f32, f32, f64, f64)] = &[
    (0.035, 0.230, 7.0, 0.55, 5.5, 1.0),
    (0.190, 0.080, 5.0, 0.60, 0.0, 0.0),
    (0.330, 0.195, 9.0, 0.35, 6.8, 4.0),
    (0.510, 0.150, 5.0, 0.58, 0.0, 0.0),
    (0.610, 0.060, 8.0, 0.42, 4.8, 2.0),
    (0.775, 0.060, 5.0, 0.62, 0.0, 0.0),
    (0.880, 0.330, 8.0, 0.45, 7.2, 5.0),
    (0.135, 0.315, 5.0, 0.50, 0.0, 0.0),
    (0.030, 0.505, 8.0, 0.40, 6.2, 3.0),
    (0.085, 0.735, 5.0, 0.48, 0.0, 0.0),
    (0.200, 0.870, 7.0, 0.52, 5.0, 6.0),
    (0.320, 0.810, 5.0, 0.40, 0.0, 0.0),
    (0.690, 0.800, 7.0, 0.42, 4.6, 7.0),
    (0.855, 0.545, 6.0, 0.55, 0.0, 0.0),
    (0.945, 0.565, 9.0, 0.34, 6.4, 1.0),
    (0.585, 0.865, 5.0, 0.48, 0.0, 0.0),
    (0.420, 0.690, 6.0, 0.42, 0.0, 0.0),
    (0.730, 0.275, 9.0, 0.30, 5.8, 3.0),
];

/// (x fraction, y fraction, size pt, alpha)
const RINGS: &[(f32, f32, f32, f32)] = &[
    (0.080, 0.300, 20.0, 0.48),
    (0.215, 0.120, 14.0, 0.42),
    (0.355, 0.280, 17.0, 0.36),
    (0.575, 0.180, 26.0, 0.38),
    (0.715, 0.095, 15.0, 0.46),
    (0.965, 0.170, 22.0, 0.42),
    (0.120, 0.870, 18.0, 0.40),
    (0.275, 0.905, 13.0, 0.36),
    (0.690, 0.690, 24.0, 0.34),
    (0.845, 0.900, 16.0, 0.40),
];

fn field() -> El {
    let mut field = el()
        .key("landing-field")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full();
    for (index, &(x, y, size, alpha)) in RINGS.iter().enumerate() {
        field = field.child(
            el().key(format!("landing-ring-{index}"))
                .inert()
                .absolute_frac(x, y)
                .size(size, size)
                .radius(size * 0.5)
                .border(2.0, c(CREAM).alpha(alpha)),
        );
    }
    for (index, &(x, y, size, alpha, period, delay)) in DOTS.iter().enumerate() {
        let mut dot = el()
            .key(format!("landing-dot-{index}"))
            .inert()
            .absolute_frac(x, y)
            .size(size, size)
            .radius(size * 0.5)
            .fill(c(CREAM).alpha(alpha));
        if period > 0.0 {
            dot = dot.looping(LoopSpec::opacity(period, delay, alpha * 0.45, alpha));
        }
        field = field.child(dot);
    }
    for (index, &(x, y, size, angle, alpha, period, delay)) in BEACONS.iter().enumerate() {
        field = field.child(
            icon(&BEACON, size)
                .key(format!("landing-beacon-{index}"))
                .inert()
                .absolute_frac(x, y)
                .color(c(CREAM).alpha(alpha))
                .rotate(angle)
                .looping(LoopSpec {
                    delay,
                    ..LoopSpec::rotation(period)
                }),
        );
    }
    for (index, &(x, y, size, angle, alpha, period, delay)) in CITRUS.iter().enumerate() {
        field = field.child(
            icon(&CITRUS_ICON, size)
                .key(format!("landing-citrus-{index}"))
                .inert()
                .absolute_frac(x, y)
                .color(c(CREAM).alpha(alpha))
                .rotate(angle)
                .looping(LoopSpec {
                    delay,
                    ..LoopSpec::rotation(period)
                }),
        );
    }
    field
}

fn pill_button(
    key: &'static str,
    label: &'static str,
    primary: bool,
    on_press: fn(&mut State),
) -> El {
    let fill = if primary { c(INK) } else { c("#1638b4") };
    let hover = if primary { c("#162d63") } else { c("#102b9c") };
    let press = if primary { c(INK_DEEP) } else { c("#0c2180") };
    let border = if primary {
        c("#07112b")
    } else {
        c(CREAM).alpha(0.24)
    };
    interactive(
        row()
            .key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .press_on_return()
            .default_button()
            .focus_ring(2.0, 3.0, c(CREAM))
            .no_window_drag()
            .w_full()
            .h(58.0)
            .radius(29.0)
            .center_y()
            .justify_center()
            .fill(fill)
            .border(1.0, border)
            .border_layout()
            .hover_fill(hover)
            .hover_border(hover)
            .press_fill(press)
            .press_border(press)
            .on_press(on_press)
            .child(
                text(label)
                    .font(TextStyle::new(16.5, 600.0).lh(22.0).tracking(-0.15))
                    .color(c(WHITE)),
            ),
    )
}

fn reset_auth_feedback(state: &mut State) {
    state.auth.error = None;
    state.auth.notice = None;
    state.auth.local_code = None;
    state.auth.pending_email = None;
    state.auth.reveal = [false; 2];
    state.auth.password.replace_text("");
    state.auth.confirm.replace_text("");
    state.auth.code.replace_text("");
}

fn open_auth(state: &mut State, screen: Screen) {
    state.landing = false;
    state.auth.open = true;
    state.auth.screen = screen;
    reset_auth_feedback(state);
}

fn start_register(state: &mut State) {
    state.auth.email.replace_text("");
    state.auth.first_name.replace_text("");
    state.auth.middle_name.replace_text("");
    state.auth.last_name.replace_text("");
    state.auth.second_last_name.replace_text("");
    state.auth.cedula.replace_text("");
    state.auth.terms_accepted = false;
    state.auth.age_confirmed = false;
    state.auth.privacy_accepted = false;
    state.auth.role = crate::Role::Cliente;
    open_auth(state, Screen::Register);
}

fn start_sign_in(state: &mut State) {
    open_auth(state, Screen::SignIn);
}

fn enter_app(state: &mut State) {
    state.landing = false;
    state.auth.open = false;
}

fn switch_account(state: &mut State) {
    crate::auth::sign_out(state);
    state.landing = false;
    state.auth.open = true;
    state.auth.screen = Screen::SignIn;
    state.auth.notice = None;
    state.auth.error = None;
    state.auth.local_code = None;
}

/// Full-window branded landing cover, mounted above the shell and titlebar.
pub fn overlay(s: &State, window_w: f32, window_h: f32, trailing_inset: f32) -> El {
    let signed_in = s.account.is_some();
    let button_w = (window_w * 0.36).clamp(346.0, 440.0);
    let wordmark_pt = (window_w * 0.15).clamp(110.0, 232.0);

    let glow = el()
        .key("landing-glow")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .radial_gradient(
            [0.5, 0.43],
            window_w * 0.58,
            [
                (0.0, c(ULTRA_LIGHT).alpha(0.58)),
                (0.42, c("#3a65f6").alpha(0.26)),
                (1.0, c(ULTRA).alpha(0.0)),
            ],
        );

    let art_size = (window_w * 0.33)
        .min(window_h * 0.56)
        .clamp(280.0, 500.0);
    let art_left = window_w - art_size + art_size * 0.10;
    let art_top = window_h - art_size + art_size * 0.16;

    let halo = el()
        .key("landing-world-halo")
        .inert()
        .absolute(art_left - art_size * 0.08, art_top - art_size * 0.08)
        .size(art_size * 1.08, art_size * 1.08)
        .radius(art_size * 0.54)
        .radial_gradient(
            [0.5, 0.5],
            art_size * 0.54,
            [
                (0.0, c(CREAM).alpha(0.22)),
                (0.55, c(CREAM).alpha(0.07)),
                (1.0, c(CREAM).alpha(0.0)),
            ],
        );

    let mut art = el()
        .key("landing-coconut")
        .inert()
        .absolute(art_left, art_top)
        .size(art_size, art_size)
        .rotate(0.055)
        .looping(LoopSpec::scale(9.0, 0.0, 1.0, 1.012));
    if let Some(photos) = s.photos.as_ref() {
        art = art.pixels_fit(photos.landing().pixels(), SurfaceFit::Fit);
    }

    let wordmark = text("LUMON")
        .key("landing-wordmark")
        .font(
            TextStyle::new(wordmark_pt, 700.0)
                .family(Family::Named("Space Grotesk"))
                .lh(wordmark_pt * 0.86)
                .tracking(-wordmark_pt * 0.045),
        )
        .color(c(WHITE))
        .text_shadow(
            0.0,
            wordmark_pt * 0.05,
            (wordmark_pt * 0.16).min(32.0),
            c("#07143f").alpha(0.50),
        )
        .text_shadow(
            0.0,
            wordmark_pt * 0.058,
            (wordmark_pt * 0.022).max(1.0),
            c("#081747").alpha(0.55),
        );

    let tagline = text("Tu barrio es un mundo.")
        .key("landing-tagline")
        .font(
            TextStyle::new((window_w * 0.0165).clamp(17.0, 23.0), 500.0)
                .lh(30.0)
                .tracking(-0.15),
        )
        .color(c(CREAM).alpha(0.95));

    let (primary_label, secondary_label, primary_action, secondary_action): (
        &'static str,
        &'static str,
        fn(&mut State),
        fn(&mut State),
    ) = if signed_in {
        (
            "Entrar a LUMON",
            "Usar otra cuenta",
            enter_app,
            switch_account,
        )
    } else {
        (
            "Soy nuevo en LUMON",
            "Ya tengo cuenta",
            start_register,
            start_sign_in,
        )
    };

    let actions = col()
        .key("landing-actions")
        .w(button_w)
        .gap(12.0)
        .child(pill_button(
            "landing-primary",
            primary_label,
            true,
            primary_action,
        ))
        .child(pill_button(
            "landing-secondary",
            secondary_label,
            false,
            secondary_action,
        ));

    let caption = text(format!(
        "v{} · Hecho para Limón y el mundo",
        crate::updater::current_version()
    ))
    .key("landing-version")
    .font(TextStyle::new(13.0, 500.0).lh(18.0).tracking(0.05))
    .color(c(CREAM).alpha(0.76));

    let stack = col()
        .key("landing-stack")
        .center()
        .child(wordmark)
        .child(row().pt((wordmark_pt * 0.17).clamp(18.0, 30.0)).child(tagline))
        .child(row().pt((window_h * 0.07).clamp(36.0, 64.0)).child(actions))
        .child(row().pt(24.0).child(caption));

    let content = col()
        .key("landing-content")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .pb((window_h * 0.055).clamp(24.0, 48.0))
        .child(stack);

    let drag = row()
        .key("landing-drag")
        .absolute(0.0, 0.0)
        .w_full()
        .h(40.0)
        .pr(trailing_inset.max(12.0))
        .window_drag();

    el()
        .key("landing")
        .role("dialog")
        .label("Bienvenido a LUMON")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(c(ULTRA))
        .clip_rounded(0.0)
        .modal_trap()
        .child(glow)
        .child(field())
        .child(halo)
        .child(art)
        .child(content)
        .child(drag)
}
