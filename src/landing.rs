//! Full-window landing cover for the desktop app.
//!
//! Shows the LUMON wordmark, a one-line neighborhood promise and two stacked
//! actions over an Ultramar field scattered with LUMON beacons and citrus
//! slices. The bundled coconut world sits in the bottom-right corner and is
//! split into three internal parallax layers (town behind, coconut body, and
//! the delivery scooter in front). It is the branded entry shown on launch and
//! after sign-out; its buttons route to the existing register / sign-in
//! screens or straight into a saved session.

use std::time::Duration;

use rune::tok::motion;
use rune::{
    Beat, Curve, Easing, El, Icon, LineCap, Live, LoopSpec, Path, Sequence, Shape,
    SurfaceFit, TextStyle, Transition, canvas, col, el, icon, row, text,
};

use crate::State;
use crate::auth::Screen;
use crate::icons::BEACON;
use crate::rune_fx::{self, AuroraSpec};
use crate::theme::{ThemeStyle, Tokens};
use crate::view::interactive;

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
    /// Normalized `-1..=1` pointer for the aurora shader's live uniform.
    pub pointer: Live<[f32; 2]>,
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
            pointer: Live::new([0.0, 0.0]),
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
        self.pointer.set([nx, ny]);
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
fn field_far(m: &LandingMotion, t: &Tokens) -> El {
    let mut layer = el()
        .key("landing-field-far")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .sequence(Sequence::new(INTRO_FIELD));
    for (index, &(x, y, size, alpha)) in RINGS.iter().enumerate() {
        layer = layer.child(
            el().key(format!("landing-ring-{index}"))
                .inert()
                .absolute_frac(x, y)
                .size(size, size)
                .radius(size * 0.5)
                .border(2.0, t.text.alpha(alpha))
                .live_offset(m.far.smooth(motion::SMOOTH)),
        );
    }
    for (index, &(x, y, size, alpha, period, delay)) in DOTS.iter().enumerate() {
        let mut dot = el()
            .key(format!("landing-dot-{index}"))
            .inert()
            .absolute_frac(x, y)
            .size(size, size)
            .radius(size * 0.5)
            .fill(t.accent_text.alpha(alpha))
            .live_offset(m.far.smooth(motion::SMOOTH));
        if period > 0.0 {
            dot = dot.looping(LoopSpec::opacity(period, delay, alpha * 0.45, alpha));
        }
        layer = layer.child(dot);
    }
    layer
}

/// Mid field: beacons and citrus slices; moves more than the far field.
fn field_mid(m: &LandingMotion, t: &Tokens) -> El {
    let mut layer = el()
        .key("landing-field-mid")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .sequence(Sequence::new(INTRO_FIELD).delay(0.08));
    for (index, &(x, y, size, angle, alpha, period, delay)) in BEACONS.iter().enumerate() {
        layer = layer.child(
            icon(&BEACON, size)
                .key(format!("landing-beacon-{index}"))
                .inert()
                .absolute_frac(x, y)
                .color(t.text.alpha(alpha))
                .rotate(angle)
                .live_offset(m.mid.smooth(motion::SMOOTH))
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
                .color(t.accent_text.alpha(alpha))
                .rotate(angle)
                .live_offset(m.mid.smooth(motion::SMOOTH))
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
    t: &Tokens,
    on_press: fn(&mut State),
) -> El {
    let (fill, hover, press, border, hover_border, press_border, fg) = if primary {
        (
            t.accent,
            t.accent_hover,
            t.accent_press,
            t.accent_border,
            t.accent_indicator,
            t.accent_border,
            t.on_accent,
        )
    } else if glass {
        (
            t.panel.alpha(0.78),
            t.control_strong.alpha(0.94),
            t.press,
            t.control_border,
            t.accent_border,
            t.control_border,
            t.text,
        )
    } else {
        (
            t.panel,
            t.control_strong,
            t.control,
            t.control_border,
            t.accent_border,
            t.control_border,
            t.text,
        )
    };

    let mut button = row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .default_button()
        .focus_ring(2.0, 3.0, t.focus)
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
                .color(fg),
        );
    if !primary && glass {
        button = button
                .linear_gradient(
                0.0,
                [
                    (0.0, t.text.alpha(0.10)),
                    (0.30, t.text.alpha(0.0)),
                    (1.0, t.canvas.alpha(0.16)),
                ],
            );
    }
    button = button
        .continuous_corners()
        .shadow(10.0, 22.0, crate::theme::shadow(t));
    if primary {
        button = rune_fx::plastic(button);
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
    state.landing_enter_at = None;
    state.location_setup = false;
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
    state.landing_enter_at = None;
    // First entry with a signed-in account but no saved location goes through
    // the clean location gate before the app becomes usable.
    if state.account.is_some() && state.user_location.is_none() {
        state.location_setup = true;
        state.location_setup_map_open = false;
        state.location_draft = crate::location::LocationDraft::default();
    } else {
        state.location_setup = false;
        state.location_setup_map_open = false;
    }
}

/// Seconds the signed-in landing stays visible before its automatic entrance
/// transition into the app (or the location gate when no location is saved).
pub const LANDING_AUTO_ENTER_SECS: f64 = 1.15;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AutoEntryStep {
    Idle,
    Wait(f64),
    Entered,
}

/// Pure step for the signed-in landing auto-entry: schedules the deadline on
/// first call, waits while it is pending and enters the app (landing exit +
/// optional location gate) when due. Testable without a live GPU clock.
pub fn step_auto_entry(state: &mut State, now: f64) -> AutoEntryStep {
    let eligible = state.landing
        && !state.auth.open
        && !state.onboarding
        && state.account.is_some();
    if !eligible {
        state.landing_enter_at = None;
        return AutoEntryStep::Idle;
    }
    match state.landing_enter_at {
        None => {
            let at = now + LANDING_AUTO_ENTER_SECS;
            state.landing_enter_at = Some(at);
            AutoEntryStep::Wait(LANDING_AUTO_ENTER_SECS)
        }
        Some(at) if now + 0.0005 >= at => {
            state.landing_enter_at = None;
            enter_app(state);
            AutoEntryStep::Entered
        }
        Some(at) => AutoEntryStep::Wait((at - now).max(0.001)),
    }
}

/// Poll driver for the signed-in landing auto-entry. Returns true when the
/// view needs rebuilding (the landing started its exit transition).
pub fn advance_auto_entry(state: &mut State, now: f64, tx: &mut rune::Tx) -> bool {
    match step_auto_entry(state, now) {
        AutoEntryStep::Idle => false,
        AutoEntryStep::Wait(secs) => {
            tx.wake_after(Duration::from_secs_f64(secs));
            false
        }
        AutoEntryStep::Entered => true,
    }
}

fn switch_account(state: &mut State) {
    crate::auth::sign_out(state);
    state.landing = false;
    state.landing_enter_at = None;
    state.location_setup = false;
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
    t: &Tokens,
    style: ThemeStyle,
    dark: bool,
) -> El {
    let signed_in = s.account.is_some();
    let button_w = (window_w * 0.36).clamp(346.0, 440.0);
    let wordmark_pt = (window_w * 0.15).clamp(110.0, 232.0);
    let motion_state = &s.landing_motion;
    let glass = glass && s.experimental_glass;
    let boost = if s.experimental_wow { 1.30 } else { 1.0 };
    let glow_hue = rune_fx::aurora_hue(t, style);
    let warm_hue = if matches!(style, ThemeStyle::Mono | ThemeStyle::Gray) {
        t.text_secondary
    } else {
        t.accent_text
    };

    let aurora = if s.experimental_aurora {
        rune_fx::aurora_live(
            AuroraSpec::new(
                [
                    t.canvas,
                    t.hero_from,
                    glow_hue,
                    t.panel_alt,
                ],
                (if dark { 0.60 } else { 0.48 }) * boost,
                !reduced_motion,
            )
            .speed(if s.experimental_wow { 0.30 } else { 0.22 })
            .seed(if dark { 1.0 } else { 2.4 }),
            &motion_state.pointer,
        )
        .key("landing-aurora")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .sequence(Sequence::new(INTRO_FIELD))
    } else {
        el().key("landing-aurora")
            .inert()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .fill(t.canvas)
            .linear_gradient(
                1.57,
                [(0.0, t.canvas), (0.55, t.hero_from), (1.0, t.canvas)],
            )
            .sequence(Sequence::new(INTRO_FIELD))
    };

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
                (0.0, glow_hue.alpha(if dark { 0.26 } else { 0.14 })),
                (0.42, glow_hue.alpha(if dark { 0.11 } else { 0.06 })),
                (1.0, glow_hue.alpha(0.0)),
            ],
        );
    let glow = if reduced_motion {
        glow
    } else {
        glow.looping(LoopSpec::opacity(16.0, 0.0, 0.88, 1.0))
    };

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
                (0.0, warm_hue.alpha(if dark { 0.14 } else { 0.10 })),
                (0.5, warm_hue.alpha(if dark { 0.05 } else { 0.04 })),
                (1.0, warm_hue.alpha(0.0)),
            ],
        );
    let warm_glow = if reduced_motion {
        warm_glow
    } else {
        warm_glow.looping(LoopSpec::opacity(21.0, 1.5, 0.82, 1.0))
    };

    let atmosphere = el()
        .key("landing-atmosphere")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .sequence(Sequence::new(INTRO_FIELD))
        .child(aurora)
        .child(glow)
        .child(warm_glow);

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
                (0.0, glow_hue.alpha(if dark { 0.22 } else { 0.12 })),
                (0.55, glow_hue.alpha(if dark { 0.07 } else { 0.04 })),
                (1.0, glow_hue.alpha(0.0)),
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
    if let Some(photos) = s.photos.as_ref() {
        let town = el()
            .key("landing-coconut-town")
            .inert()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .pixels_fit(photos.landing_town().pixels(), SurfaceFit::Fit);
        let base = el()
            .key("landing-coconut-base")
            .inert()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .pixels_fit(photos.landing_base().pixels(), SurfaceFit::Fit);
        let scooter = el()
            .key("landing-coconut-scooter")
            .inert()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .pixels_fit(photos.landing_scooter().pixels(), SurfaceFit::Fit);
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

    let mut world = el()
        .key("landing-world")
        .inert()
        .absolute(art_left, art_top)
        .size(art_size, art_size)
        .sequence(Sequence::new(INTRO_WORLD).delay(0.10));
    if !reduced_motion {
        // One composed live layer for the whole coconut world: pointer motion
        // pans and tilts the art together without nested live transforms.
        world = world
            .live_offset(motion_state.world.smooth(motion::SMOOTH))
            .live_rotate_x(motion_state.tilt_x.smooth(motion::SMOOTH))
            .live_rotate_y(motion_state.tilt_y.smooth(motion::SMOOTH));
    }
    let world = world
        .child(halo)
        .child(coconut);

    let orb_size = if window_w >= 1100.0 {
        if s.experimental_wow { 58.0 } else { 48.0 }
    } else {
        42.0
    };
    let orb = if s.experimental_metal {
        rune_fx::brand_orb(orb_size, t, style, !reduced_motion)
    } else {
        el().size(orb_size, orb_size)
            .center()
            .child(icon(&BEACON, orb_size * 0.72).color(t.text))
    }
    .key("landing-orb")
    .sequence(Sequence::new(INTRO_TEXT));
    let wordmark = text("LUMON")
        .key("landing-wordmark")
        .font(
            TextStyle::new(wordmark_pt, 700.0)
                .lh(wordmark_pt * 0.86)
                .tracking(-wordmark_pt * 0.045),
        )
        .color(t.text)
        .sequence(Sequence::new(INTRO_WORDMARK));
    let wordmark = if s.experimental_wow {
        rune_fx::holo_text(
            wordmark,
            t,
            false,
            if s.experimental_wow { 0.85 } else { 0.0 },
        )
    } else {
        wordmark
    };

    let tagline = text("Tu barrio es un mundo.")
        .key("landing-tagline")
        .font(
            TextStyle::new((window_w * 0.0165).clamp(17.0, 23.0), 500.0)
                .lh(30.0)
                .tracking(-0.15),
        )
        .color(if dark && matches!(style, ThemeStyle::Mono | ThemeStyle::Gray) {
            t.text
        } else {
            t.text_secondary
        })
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

    let primary_pill = pill_button(
        "landing-primary",
        primary_label,
        true,
        glass,
        t,
        primary_action,
    );
    let primary_pill = if s.experimental_metal {
        rune_fx::metal_frame(primary_pill, 29.0, true, t, false)
    } else {
        primary_pill
    };

    let actions = col()
        .key("landing-actions")
        .w(button_w)
        .gap(12.0)
        .child(intro_wrap(
            "landing-primary-wrap",
            0.26,
            primary_pill,
        ))
        .child(intro_wrap(
            "landing-secondary-wrap",
            0.33,
            pill_button(
                "landing-secondary",
                secondary_label,
                false,
                glass,
                t,
                secondary_action,
            ),
        ));

    let caption = text(format!(
        "v{} · Hecho para Limón y el mundo",
        crate::updater::current_version()
    ))
    .key("landing-version")
    .font(TextStyle::new(13.0, 500.0).lh(18.0).tracking(0.05))
    .color(if dark && matches!(style, ThemeStyle::Mono | ThemeStyle::Gray) {
        t.text
    } else {
        t.text_secondary
    })
    .sequence(Sequence::new(INTRO_TEXT).delay(0.44));

    // Thin orbital arcs frame the flat Beacon mark; the ring turns slowly
    // unless Reduce Motion holds it at rest.
    let ring = canvas(
        Shape::new()
            .stroke_path(
                &Path::arc([46.0, 46.0], 38.0, 0.25, 2.55),
                1.2,
                LineCap::Round,
                t.accent_text.alpha(0.36),
            )
            .stroke_path(
                &Path::arc([46.0, 46.0], 43.0, 3.4, 5.1),
                1.0,
                LineCap::Round,
                t.accent_text.alpha(0.24),
            )
            .stroke_path(
                &Path::arc([46.0, 46.0], 34.0, 4.1, 5.9),
                0.9,
                LineCap::Round,
                t.accent.alpha(0.45),
            ),
    )
    .key("landing-orbit-ring")
    .inert()
    .size(92.0, 92.0);
    let ring = if reduced_motion {
        ring
    } else {
        ring.looping(LoopSpec::rotation(24.0))
    };
    let orbit = el()
        .key("landing-orbit")
        .inert()
        .size(118.0, 118.0)
        .center()
        .sequence(Sequence::new(INTRO_TEXT))
        .child(ring)
        .child(orb);

    let stack = col()
        .key("landing-stack")
        .center()
        .child(orbit)
        .child(
            row()
                .pt((wordmark_pt * 0.08).clamp(8.0, 16.0))
                .child(wordmark),
        )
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
        .fill(t.canvas)
        .clip_rounded(0.0)
        .modal_trap()
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.30, Easing::EASE_OUT),
            Curve::tween(0.30, Easing::EASE_OUT),
        )
        .child(atmosphere)
        .child(field_far(motion_state, t))
        .child(field_mid(motion_state, t))
        .child(world)
        .child(content)
        .child(drag);
    if crate::host_mode::is_shell_hosted() {
        // Window controls must live inside the modal trap; Rune blocks
        // pointer input to siblings outside a full-window modal.
        root = root.child(
            row()
                .key("landing-window-controls")
                .pin(None, Some(8.0), Some(8.0), None)
                .child(crate::view::window_controls_colored(t, t.text)),
        );
    }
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
