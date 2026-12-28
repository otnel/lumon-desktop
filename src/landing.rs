//! Full-window landing cover for the desktop app.
//!
//! Shows the LUMON wordmark, a one-line neighborhood promise and two stacked
//! actions over an Ultramar field scattered with LUMON beacons and citrus
//! slices. The bundled coconut world sits in the bottom-right corner and is
//! split into three internal parallax layers (town behind, coconut body, and
//! the delivery scooter in front). It is the branded entry shown on launch and
//! after sign-out; its buttons route to the existing register / sign-in
//! screens or straight into a saved session.

use rune::tok::motion;
use rune::{
    BackdropBlur, Beat, Color, Curve, Easing, El, Family, Icon, Live, LoopSpec, Sequence,
    SurfaceFit, TextStyle, col, el, icon, row, text,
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

/// One-shot entrance for the wordmark.
const INTRO_WORDMARK: &[Beat] = &[
    Beat::new(0.0)
        .opacity(0.0)
        .translate(0.0, 26.0)
        .scale(0.955),
    Beat::new(0.72)
        .opacity(1.0)
        .translate(0.0, 0.0)
        .scale(1.0)
        .easing(Easing::EASE_OUT),
];

/// One-shot entrance for the tagline and version caption.
const INTRO_TEXT: &[Beat] = &[
    Beat::new(0.0).opacity(0.0).translate(0.0, 12.0),
    Beat::new(0.48)
        .opacity(1.0)
        .translate(0.0, 0.0)
        .easing(Easing::EASE_OUT),
];

/// One-shot entrance for each action wrapper.
const INTRO_ACTION: &[Beat] = &[
    Beat::new(0.0)
        .opacity(0.0)
        .translate(0.0, 14.0)
        .scale(0.975),
    Beat::new(0.52)
        .opacity(1.0)
        .translate(0.0, 0.0)
        .scale(1.0)
        .easing(Easing::EASE_OUT),
];

/// One-shot entrance for the coconut world; the wrapper carries the travel so
/// the inner live tilt and floating loop stay independent.
const INTRO_WORLD: &[Beat] = &[
    Beat::new(0.0)
        .opacity(0.0)
        .translate(0.0, 28.0)
        .scale(0.9)
        .rotate(-0.045),
    Beat::new(0.86)
        .opacity(1.0)
        .translate(0.0, 0.0)
        .scale(1.0)
        .rotate(0.0)
        .easing(Easing::EASE_OUT),
];

/// One-shot entrance for the ambient field layers.
const INTRO_FIELD: &[Beat] = &[
    Beat::new(0.0).opacity(0.0).scale(1.045),
    Beat::new(0.9)
        .opacity(1.0)
        .scale(1.0)
        .easing(Easing::EASE_OUT),
];

/// Calm idle bob for the scooter rider layer (held at rest by Reduce Motion).
const SCOOTER_IDLE: &[Beat] = &[
    Beat::new(0.0).translate(0.0, 0.0),
    Beat::new(2.4)
        .translate(0.0, -1.3)
        .easing(Easing::EASE_IN_OUT),
    Beat::new(4.8)
        .translate(0.0, 0.0)
        .easing(Easing::EASE_IN_OUT),
];

/// Pointer-reactive values shared by the landing scene.
///
/// They are `Live` bindings consumed directly by Rune, so pointer motion
/// moves layers without rebuilding the view or relaying out the page.
pub struct LandingMotion {
    pub far: Live<[f32; 2]>,
    pub mid: Live<[f32; 2]>,
    pub glow: Live<[f32; 2]>,
    pub world: Live<[f32; 2]>,
    pub town: Live<[f32; 2]>,
    pub base: Live<[f32; 2]>,
    pub scooter: Live<[f32; 2]>,
    pub tilt_x: Live<f32>,
    pub tilt_y: Live<f32>,
}

impl Default for LandingMotion {
    fn default() -> Self {
        Self {
            far: Live::new([0.0, 0.0]),
            mid: Live::new([0.0, 0.0]),
            glow: Live::new([0.0, 0.0]),
            world: Live::new([0.0, 0.0]),
            town: Live::new([0.0, 0.0]),
            base: Live::new([0.0, 0.0]),
            scooter: Live::new([0.0, 0.0]),
            tilt_x: Live::new(0.0),
            tilt_y: Live::new(0.0),
        }
    }
}

impl LandingMotion {
    /// Publish normalized pointer coordinates (`-1..=1` in each axis).
    pub fn track(&self, nx: f32, ny: f32) {
        let nx = nx.clamp(-1.0, 1.0);
        let ny = ny.clamp(-1.0, 1.0);
        self.far.set([-nx * 6.0, -ny * 3.5]);
        self.mid.set([-nx * 12.0, -ny * 7.0]);
        self.glow.set([nx * 22.0, ny * 14.0]);
        self.world.set([nx * 6.0, ny * 4.5]);
        self.town.set([-nx * 4.0, -ny * 2.5]);
        self.base.set([nx * 1.5, ny * 1.0]);
        self.scooter.set([nx * 5.0, ny * 2.5]);
        self.tilt_x.set(-ny * 0.045);
        self.tilt_y.set(nx * 0.065);
    }

    pub fn reset(&self) {
        self.track(0.0, 0.0);
    }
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

/// Far field: rings and twinkling dots; drifts least with the pointer.
fn field_far(m: &LandingMotion) -> El {
    let mut layer = el()
        .key("landing-field-far")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .live_offset(m.far.smooth(motion::SMOOTH))
        .sequence(Sequence::new(INTRO_FIELD));
    for (index, &(x, y, size, alpha)) in RINGS.iter().enumerate() {
        layer = layer.child(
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
        layer = layer.child(dot);
    }
    layer
}

/// Mid field: beacons and citrus slices; moves more than the far field.
fn field_mid(m: &LandingMotion) -> El {
    let mut layer = el()
        .key("landing-field-mid")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .live_offset(m.mid.smooth(motion::SMOOTH))
        .sequence(Sequence::new(INTRO_FIELD).delay(0.08));
    for (index, &(x, y, size, angle, alpha, period, delay)) in BEACONS.iter().enumerate() {
        layer = layer.child(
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
        layer = layer.child(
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
    layer
}

fn intro_wrap(key: &'static str, delay: f64, child: El) -> El {
    el().key(key)
        .w_full()
        .sequence(Sequence::new(INTRO_ACTION).delay(delay))
        .child(child)
}

fn pill_button(
    key: &'static str,
    label: &'static str,
    primary: bool,
    glass: bool,
    on_press: fn(&mut State),
) -> El {
    let (fill, hover, press, border, hover_border, press_border) = if primary {
        if glass {
            (
                c(INK).alpha(0.82),
                c("#122a5e").alpha(0.93),
                c(INK_DEEP).alpha(0.97),
                c(CREAM).alpha(0.20),
                c(CREAM).alpha(0.34),
                c(CREAM).alpha(0.14),
            )
        } else {
            (
                c(INK).alpha(0.94),
                c("#162d63"),
                c(INK_DEEP),
                c("#07112b"),
                c(CREAM).alpha(0.24),
                c(INK_DEEP),
            )
        }
    } else if glass {
        (
            c("#2852e6").alpha(0.44),
            c("#3765ff").alpha(0.56),
            c("#1d3fbf").alpha(0.7),
            c(CREAM).alpha(0.28),
            c(CREAM).alpha(0.44),
            c(CREAM).alpha(0.18),
        )
    } else {
        (
            c("#1638b4"),
            c("#102b9c"),
            c("#0c2180"),
            c(CREAM).alpha(0.24),
            c(CREAM).alpha(0.34),
            c("#0c2180"),
        )
    };

    let mut button = row()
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
        .hover_border(hover_border)
        .press_fill(press)
        .press_border(press_border)
        .on_press(on_press)
        .child(
            text(label)
                .font(TextStyle::new(16.5, 600.0).lh(22.0).tracking(-0.15))
                .color(c(WHITE)),
        );
    if glass {
        button = button
            .backdrop_blur(BackdropBlur::new(18.0).saturate(1.5).contrast(1.03))
            .linear_gradient(
                0.0,
                [
                    (0.0, c(WHITE).alpha(0.18)),
                    (0.28, c(WHITE).alpha(0.02)),
                    (1.0, c(INK_DEEP).alpha(0.14)),
                ],
            );
    }
    interactive(button)
        .hover_motion(
            Curve::tween(0.16, Easing::EASE_OUT),
            Curve::tween(0.13, Easing::EASE_OUT),
        )
        .hover_scale(1.018)
        .press_scale(0.974)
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
pub fn overlay(
    s: &State,
    window_w: f32,
    window_h: f32,
    trailing_inset: f32,
    reduced_motion: bool,
    glass: bool,
) -> El {
    let signed_in = s.account.is_some();
    let button_w = (window_w * 0.36).clamp(346.0, 440.0);
    let wordmark_pt = (window_w * 0.15).clamp(110.0, 232.0);
    let motion_state = &s.landing_motion;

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
        )
        .looping(LoopSpec::opacity(16.0, 0.0, 0.88, 1.0));

    let warm_glow = el()
        .key("landing-glow-warm")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .radial_gradient(
            [0.78, 0.68],
            window_w * 0.44,
            [
                (0.0, c(CREAM).alpha(0.18)),
                (0.5, c("#9fc8ff").alpha(0.08)),
                (1.0, c(ULTRA).alpha(0.0)),
            ],
        )
        .looping(LoopSpec::opacity(21.0, 1.5, 0.82, 1.0));

    let mut atmosphere = el()
        .key("landing-atmosphere")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .sequence(Sequence::new(INTRO_FIELD))
        .child(glow)
        .child(warm_glow);
    if !reduced_motion {
        atmosphere = atmosphere.live_offset(motion_state.glow.smooth(motion::SMOOTH));
    }

    let art_size = (window_w * 0.33).min(window_h * 0.56).clamp(280.0, 500.0);
    let art_left = window_w - art_size + art_size * 0.10;
    let art_top = window_h - art_size + art_size * 0.16;

    let halo = el()
        .key("landing-world-halo")
        .inert()
        .absolute(-art_size * 0.08, -art_size * 0.08)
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

    let mut coconut = el()
        .key("landing-coconut")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .perspective(900.0)
        .rotate(0.055)
        .looping(LoopSpec::scale(9.0, 0.0, 1.0, 1.012));
    if !reduced_motion {
        coconut = coconut
            .live_offset(motion_state.world.smooth(motion::SMOOTH))
            .live_rotate_x(motion_state.tilt_x.smooth(motion::SMOOTH))
            .live_rotate_y(motion_state.tilt_y.smooth(motion::SMOOTH));
    }
    if let Some(photos) = s.photos.as_ref() {
        let mut town = el()
            .key("landing-coconut-town")
            .inert()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .pixels_fit(photos.landing_town().pixels(), SurfaceFit::Fit);
        let mut base = el()
            .key("landing-coconut-base")
            .inert()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .pixels_fit(photos.landing_base().pixels(), SurfaceFit::Fit);
        let mut scooter = el()
            .key("landing-coconut-scooter")
            .inert()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .pixels_fit(photos.landing_scooter().pixels(), SurfaceFit::Fit);
        if !reduced_motion {
            town = town.live_offset(motion_state.town.smooth(motion::SMOOTH));
            base = base.live_offset(motion_state.base.smooth(motion::SMOOTH));
            scooter = scooter.live_offset(motion_state.scooter.smooth(motion::SMOOTH));
        }
        let rider = el()
            .key("landing-scooter-rider")
            .inert()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .looping(LoopSpec::sequence(Sequence::new(SCOOTER_IDLE).repeating()))
            .child(scooter);
        coconut = coconut.child(town).child(base).child(rider);
    }

    let world = el()
        .key("landing-world")
        .inert()
        .absolute(art_left, art_top)
        .size(art_size, art_size)
        .sequence(Sequence::new(INTRO_WORLD).delay(0.10))
        .child(halo)
        .child(coconut);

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
        )
        .sequence(Sequence::new(INTRO_WORDMARK));

    let tagline = text("Tu barrio es un mundo.")
        .key("landing-tagline")
        .font(
            TextStyle::new((window_w * 0.0165).clamp(17.0, 23.0), 500.0)
                .lh(30.0)
                .tracking(-0.15),
        )
        .color(c(CREAM).alpha(0.95))
        .sequence(Sequence::new(INTRO_TEXT).delay(0.16));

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
        .child(intro_wrap(
            "landing-primary-wrap",
            0.26,
            pill_button(
                "landing-primary",
                primary_label,
                true,
                glass,
                primary_action,
            ),
        ))
        .child(intro_wrap(
            "landing-secondary-wrap",
            0.33,
            pill_button(
                "landing-secondary",
                secondary_label,
                false,
                glass,
                secondary_action,
            ),
        ));

    let caption = text(format!(
        "v{} · Hecho para Limón y el mundo",
        crate::updater::current_version()
    ))
    .key("landing-version")
    .font(TextStyle::new(13.0, 500.0).lh(18.0).tracking(0.05))
    .color(c(CREAM).alpha(0.76))
    .sequence(Sequence::new(INTRO_TEXT).delay(0.44));

    let stack = col()
        .key("landing-stack")
        .center()
        .child(wordmark)
        .child(
            row()
                .pt((wordmark_pt * 0.17).clamp(18.0, 30.0))
                .child(tagline),
        )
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

    let mut root = el()
        .key("landing")
        .role("dialog")
        .label("Bienvenido a LUMON")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(c(ULTRA))
        .clip_rounded(0.0)
        .modal_trap()
        .child(atmosphere)
        .child(field_far(motion_state))
        .child(field_mid(motion_state))
        .child(world)
        .child(content)
        .child(drag);
    if !reduced_motion {
        root = root
            .on_pointer_move_local(
                |state: &mut State, p: rune::PointerEvent, tx: &mut rune::Tx| {
                    let nx = ((p.x / p.w.max(1.0)) * 2.0 - 1.0).clamp(-1.0, 1.0);
                    let ny = ((p.y / p.h.max(1.0)) * 2.0 - 1.0).clamp(-1.0, 1.0);
                    state.landing_motion.track(nx, ny);
                    tx.live_only();
                },
            )
            .on_hover_change(|state: &mut State, inside: bool, tx: &mut rune::Tx| {
                if !inside {
                    state.landing_motion.reset();
                    tx.live_only();
                }
            });
    }
    root
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rune::{Env, Runtime, Waker};

    use super::*;
    use crate::photos::Photos;

    fn landing_state(reduce_motion: bool) -> State {
        let waker: Waker = Arc::new(|| {});
        State {
            landing: true,
            reduce_motion,
            photos: Some(Photos::load(waker)),
            ..State::default()
        }
    }

    #[test]
    fn landing_exposes_the_three_internal_art_layers() {
        let mut rt = Runtime::new(
            landing_state(false),
            crate::view::view,
            (1280.0, 800.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        assert!(rt.find("landing").is_some());
        assert!(rt.find("landing-world").is_some());
        assert!(rt.find("landing-coconut").is_some());
        assert!(rt.find("landing-coconut-town").is_some());
        assert!(rt.find("landing-coconut-base").is_some());
        assert!(rt.find("landing-coconut-scooter").is_some());
        assert!(rt.find("landing-field-far").is_some());
        assert!(rt.find("landing-field-mid").is_some());
        assert!(rt.find("landing-primary").is_some());
        assert!(rt.find("landing-secondary").is_some());
    }

    #[test]
    fn pointer_updates_the_live_parallax_layers_and_leaving_resets_them() {
        let mut rt = Runtime::new(
            landing_state(false),
            crate::view::view,
            (1280.0, 800.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.pointer_move(1180.0, 700.0);
        rt.frame(1.0 / 60.0);

        let motion = &rt.state.landing_motion;
        let world = motion.world.get();
        let far = motion.far.get();
        let town = motion.town.get();
        let base = motion.base.get();
        let scooter = motion.scooter.get();
        assert!(world[0] > 3.0 && world[1] > 2.0, "world {world:?}");
        assert!(far[0] < -3.0 && far[1] < -2.0, "far {far:?}");
        assert!(town[0] < -2.0, "town {town:?}");
        assert!(base[0] > 0.5, "base {base:?}");
        assert!(scooter[0] > 2.5, "scooter {scooter:?}");
        assert!(motion.tilt_x.get() < -0.01 && motion.tilt_y.get() > 0.01);

        rt.pointer_leave();
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.landing_motion.world.get(), [0.0, 0.0]);
        assert_eq!(rt.state.landing_motion.scooter.get(), [0.0, 0.0]);
        assert_eq!(rt.state.landing_motion.tilt_y.get(), 0.0);
    }

    #[test]
    fn reduced_motion_keeps_pointer_parallax_at_rest() {
        let mut rt = Runtime::new(
            landing_state(true),
            crate::view::view,
            (1280.0, 800.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.pointer_move(1180.0, 700.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.landing_motion.world.get(), [0.0, 0.0]);
        assert_eq!(rt.state.landing_motion.far.get(), [0.0, 0.0]);
        assert!(rt.find("landing-coconut-town").is_some());
    }
}
