//! LUMON versioned Rune runtime hosted by `lumon-shell`.
//!
//! The real desktop application modules live under `src/` and are shared with
//! the standalone `lumon-desktop` binary. This crate root compiles the same
//! module tree into a windowless runtime: Rune's `HeadlessStepper` renders the
//! app offscreen on the GPU, a frame sink sends RGBA8 frames to the shell over
//! stdout, and input/resize/snapshot/restore/quit arrive over stdin.

#![forbid(unsafe_code)]
// Keep the spawned runtime console-free in release; debug builds retain logs.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../../../src/agency.rs"]
mod agency;
#[path = "../../../src/agency_ops.rs"]
mod agency_ops;
#[path = "../../../src/auth.rs"]
mod auth;
#[path = "../../../src/auth_validate.rs"]
mod auth_validate;
#[path = "../../../src/catalog.rs"]
mod catalog;
#[path = "../../../src/catalog_cache.rs"]
mod catalog_cache;
#[path = "../../../src/catalog_paging.rs"]
mod catalog_paging;
#[path = "../../../src/chat.rs"]
mod chat;
#[path = "../../../src/cloud.rs"]
mod cloud;
#[path = "../../../src/deals.rs"]
mod deals;
#[path = "../../../src/dev_env.rs"]
mod dev_env;
#[path = "../../../src/diagnostics.rs"]
mod diagnostics;
#[path = "../../../src/explore.rs"]
mod explore;
#[path = "../../../src/fleet_node/mod.rs"]
mod fleet_node;
#[path = "../../../src/fonts.rs"]
mod fonts;
#[path = "../../../src/home.rs"]
mod home;
#[path = "../../../src/host_mode.rs"]
mod host_mode;
#[path = "../../../src/icons.rs"]
mod icons;
#[path = "../../../src/index.rs"]
mod index;
#[path = "../../../src/landing.rs"]
mod landing;
#[path = "../../../src/location.rs"]
mod location;
#[path = "../../../src/map_cache.rs"]
mod map_cache;
#[path = "../../../src/map_home.rs"]
mod map_home;
#[path = "../../../src/map_tiles.rs"]
mod map_tiles;
#[path = "../../../src/marketplace_ui.rs"]
mod marketplace_ui;
#[path = "../../../src/merchant.rs"]
mod merchant;
#[path = "../../../src/merchant_ui.rs"]
mod merchant_ui;
#[path = "../../../src/notifications.rs"]
mod notifications;
#[path = "../../../src/onboarding.rs"]
mod onboarding;
#[path = "../../../src/palette.rs"]
mod palette;
#[path = "../../../src/persistence.rs"]
mod persistence;
#[path = "../../../src/personalization.rs"]
mod personalization;
#[path = "../../../src/photos.rs"]
mod photos;
#[path = "../../../src/roles.rs"]
mod roles;
#[path = "../../../src/rune_fx.rs"]
mod rune_fx;
#[path = "../../../src/settings.rs"]
mod settings;
#[path = "../../../src/shop.rs"]
mod shop;
#[path = "../../../src/state.rs"]
mod state;
#[path = "../../../src/storefront.rs"]
mod storefront;
#[path = "../../../src/theme.rs"]
mod theme;
#[path = "../../../src/toasts.rs"]
mod toasts;
#[path = "../../../src/tracking.rs"]
mod tracking;
#[path = "../../../src/transition.rs"]
mod transition;
#[path = "../../../src/ui.rs"]
mod ui;
#[path = "../../../src/updater/mod.rs"]
mod updater;
#[path = "../../../src/view.rs"]
mod view;

mod snapshot;
mod shell_sync;

pub use state::*;

use std::io;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use lumon_protocol::{
    FrameHeader, InputEvent, KeyModifiers, KeyValue, NamedKey, PROTOCOL_VERSION, PointerButton,
    RuntimeMessage, ShellMessage, UpdateStatus as ShellUpdateStatus, WindowAction, read_packet,
    write_frame, write_runtime_message,
};
use rune::tooling::{HeadlessStepper, HeadlessStepperConfig};
use rune::{KeyEvent as RuneKeyEvent, Mods as RuneMods};

use crate::photos::Photos;

const DEFAULT_WIDTH: f32 = 1280.0;
const DEFAULT_HEIGHT: f32 = 800.0;

static RUNTIME_LABEL: OnceLock<String> = OnceLock::new();

fn runtime_label() -> &'static str {
    RUNTIME_LABEL.get().map(String::as_str).unwrap_or("runtime")
}

fn target_fps() -> f64 {
    std::env::var("LUMON_RUNTIME_FPS")
        .ok()
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|fps| fps.is_finite() && (1.0..=120.0).contains(fps))
        .unwrap_or(30.0)
}

/// Shared stdout writer. Frames and control messages are serialized under one lock so packets
/// never interleave on the pipe.
#[derive(Clone)]
struct Output {
    stdout: Arc<Mutex<io::Stdout>>,
}

impl Output {
    fn new() -> Self {
        Self {
            stdout: Arc::new(Mutex::new(io::stdout())),
        }
    }

    fn message(&self, message: &RuntimeMessage) -> Result<(), String> {
        let mut out = self
            .stdout
            .lock()
            .map_err(|_| "stdout lock poisoned".to_string())?;
        write_runtime_message(&mut *out, message).map_err(|error| error.to_string())
    }

    fn frame(&self, header: &FrameHeader, pixels: &[u8]) -> Result<(), String> {
        let mut out = self
            .stdout
            .lock()
            .map_err(|_| "stdout lock poisoned".to_string())?;
        write_frame(&mut *out, header, pixels).map_err(|error| error.to_string())
    }
}

fn setup(s: &mut State, waker: rune::Waker) {
    s.diagnostics.connect(waker.clone());
    s.photos = Some(Photos::load(waker));
    persistence::load_into(s);
    cloud::install_tls();
    s.cloud.enable();
    auth::load_into(s);
    // A saved session opens directly instead of replaying the landing cover; the
    // shell also restores the outgoing runtime's snapshot after setup.
    s.landing = s.account.is_none();
    cloud::startup(s);
    fleet_node::startup(s);
    s.finish_swap();
}

fn poll(s: &mut State, t: f64, tx: &mut rune::Tx) -> bool {
    let a = toasts::poll(s);
    let b = s.advance_swap(t, tx);
    let c = agency::advance(s, t, tx);
    let d = cloud::poll(s, tx);
    persistence::poll_autosave(s, tx);
    let e = diagnostics::poll(s);
    let f = fleet_node::poll(s, tx);
    cloud::ensure_map(s);
    let g = updater::poll(s, tx);
    a || b || c || d || e || f || g
}

fn parse_label() -> String {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if let Some(value) = arg.strip_prefix("--label=") {
            return value.to_string();
        }
        if arg == "--label" {
            if let Some(value) = args.next() {
                return value;
            }
        }
    }
    "v1".to_string()
}

fn main() {
    let label = parse_label();
    let _ = RUNTIME_LABEL.set(label.clone());
    crate::host_mode::set_shell_hosted();
    let out = Output::new();

    // Update acceptance in the UI asks the shell to stage/swap generations; the
    // runtime never runs the legacy relaunch updater while hosted.
    let update_out = out.clone();
    crate::host_mode::set_update_requester(move || {
        let _ = update_out.message(&RuntimeMessage::UpdateRequested);
    });
    let check_out = out.clone();
    crate::host_mode::set_check_update_requester(move || {
        let _ = check_out.message(&RuntimeMessage::CheckUpdate);
    });
    let window_out = out.clone();
    crate::host_mode::set_window_action_requester(move |action| {
        let action = match action {
            crate::host_mode::HostWindowAction::Minimize => WindowAction::Minimize,
            crate::host_mode::HostWindowAction::Maximize => WindowAction::Maximize,
            crate::host_mode::HostWindowAction::Close => WindowAction::Close,
        };
        let _ = window_out.message(&RuntimeMessage::WindowAction { action });
    });

    // Start reading the shell pipe and answer the handshake before initializing
    // Rune/wgpu. This overlaps the heavy runtime bootstrap with the shell's own
    // window and renderer setup instead of serializing both.
    let (tx, rx) = mpsc::channel::<ShellMessage>();
    std::thread::Builder::new()
        .name("lumon-runtime-stdin".to_string())
        .spawn(move || {
            let mut stdin = io::stdin().lock();
            loop {
                match read_packet(&mut stdin) {
                    Ok(Some(packet)) => match packet.json::<ShellMessage>() {
                        Ok(message) => {
                            if tx.send(message).is_err() {
                                break;
                            }
                        }
                        Err(error) => {
                            eprintln!("lumon-runtime: mensaje del shell inválido: {error}")
                        }
                    },
                    Ok(None) => break,
                    Err(error) => {
                        eprintln!("lumon-runtime: error de stdin: {error}");
                        break;
                    }
                }
            }
        })
        .expect("spawn stdin reader");

    loop {
        match rx.recv() {
            Ok(ShellMessage::Hello { protocol }) => {
                if protocol != PROTOCOL_VERSION {
                    let _ = out.message(&RuntimeMessage::Error {
                        message: format!(
                            "protocolo incompatible: shell {protocol}, runtime {PROTOCOL_VERSION}"
                        ),
                    });
                    std::process::exit(3);
                }
                if let Err(error) = out.message(&RuntimeMessage::Hello {
                    protocol: PROTOCOL_VERSION,
                    runtime_version: format!("{}-{label}", env!("CARGO_PKG_VERSION")),
                    capabilities: vec![
                        "frames.rgba8".into(),
                        "pointer".into(),
                        "wheel".into(),
                        "keyboard".into(),
                        "snapshot".into(),
                        "restore".into(),
                    ],
                }) {
                    eprintln!("lumon-runtime {label}: hello falló: {error}");
                    return;
                }
                break;
            }
            Ok(other) => eprintln!("lumon-runtime {label}: mensaje antes de hello: {other:?}"),
            Err(_) => return,
        }
    }

    let startup_font = persistence::startup_font_family();
    let startup_family: &'static str = Box::leak(fonts::css_family(&startup_font).into_boxed_str());
    let fps = target_fps();

    let frame_out = out.clone();
    let app = rune::App::new(rune::AppSpec::<State> {
        min_size: Some((960.0, 600.0)),
        fonts: BUNDLED_FONTS,
        families: (startup_family, startup_family),
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        ..rune::AppSpec::new(
            "Lumon",
            (DEFAULT_WIDTH, DEFAULT_HEIGHT),
            State::default,
            view::view,
        )
    })
    .settle_ready(Duration::from_secs(5), |s| s.photos_ready())
    .ambient_fps(60.0)
    .unfocused_fps(15.0)
    .on_frame_encoded(diagnostics::record_frame)
    .prewarm_shaders(rune_fx::shader_specs())
    .on_captured_frame(move |frame| {
        let header = FrameHeader {
            seq: frame.index as u64,
            width: frame.width,
            height: frame.height,
            scale: frame.scale,
            time_s: frame.time_s,
        };
        frame_out.frame(&header, &frame.rgba)
    });

    let mut stepper = match HeadlessStepper::new(
        app,
        HeadlessStepperConfig::default()
            .size(DEFAULT_WIDTH, DEFAULT_HEIGHT)
            .scale(1.0)
            .fps(fps)
            .gpu_timestamps(false),
    ) {
        Ok(stepper) => stepper,
        Err(error) => {
            let _ = out.message(&RuntimeMessage::Error {
                message: format!("no se pudo iniciar el runtime Rune: {error}"),
            });
            eprintln!("lumon-runtime {label}: {error}");
            std::process::exit(2);
        }
    };

    let _ = std::thread::Builder::new()
        .name("lumon-shell-sync".to_string())
        .spawn(shell_sync::sync_shell_binary);

    let frame_interval = Duration::from_secs_f64(1.0 / fps);
    let mut next_frame = Instant::now();
    let mut dirty = true;
    let mut started = false;
    let mut started_at: Option<Instant> = None;
    let mut ready_sent = false;

    'main: loop {
        loop {
            match rx.try_recv() {
                Ok(message) => {
                    if !handle_message(message, &mut stepper, &out, &mut started, &mut dirty) {
                        break 'main;
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => break 'main,
            }
        }

        let now = Instant::now();
        if started && started_at.is_none() {
            started_at = Some(now);
        }
        if started && (now >= next_frame || dirty) {
            if let Err(error) = stepper.step_frame() {
                // A closed shell pipe surfaces here through the frame sink.
                eprintln!("lumon-runtime {label}: step falló: {error}");
                break 'main;
            }
            dirty = false;
            next_frame = now + frame_interval;
            if !ready_sent
                && (content_ready(stepper.state())
                    || started_at.is_some_and(|at| at.elapsed() >= Duration::from_secs(6)))
            {
                if let Err(error) = out.message(&RuntimeMessage::Ready) {
                    eprintln!("lumon-runtime {label}: ready falló: {error}");
                    break 'main;
                }
                ready_sent = true;
            }
        }

        let wait = if started {
            next_frame.saturating_duration_since(Instant::now())
        } else {
            Duration::from_millis(50)
        };
        match rx.recv_timeout(wait.min(Duration::from_millis(50))) {
            Ok(message) => {
                if !handle_message(message, &mut stepper, &out, &mut started, &mut dirty) {
                    break;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }

    let _ = stepper.finish();
}

/// The runtime is ready to be revealed once images are settled and the live
/// catalog (when enabled) has loaded, so a swap lens never reveals a loading screen.
fn content_ready(state: &State) -> bool {
    state.photos_ready() && (!state.cloud.enabled || state.cloud.catalog_loaded)
}

/// Applies one shell message. Returns `false` when the runtime should exit.
fn handle_message(
    message: ShellMessage,
    stepper: &mut HeadlessStepper<State>,
    out: &Output,
    started: &mut bool,
    dirty: &mut bool,
) -> bool {
    match message {
        ShellMessage::Hello { .. } => {}
        ShellMessage::Start => {
            *started = true;
            *dirty = true;
        }
        ShellMessage::Restore { snapshot } => match snapshot::apply(stepper.state_mut(), &snapshot)
        {
            Ok(()) => *dirty = true,
            Err(error) => {
                let _ = out.message(&RuntimeMessage::Error {
                    message: format!("no se pudo restaurar el snapshot: {error}"),
                });
            }
        },
        ShellMessage::UpdateAvailable { available, version } => {
            stepper.state_mut().update_available = available;
            if available {
                stepper.state_mut().updater.hosted_version = version;
            }
            *dirty = true;
        }
        ShellMessage::UpdateStatus { status } => {
            let updater = &mut stepper.state_mut().updater;
            match status {
                ShellUpdateStatus::Checking => {
                    updater.status = crate::updater::UpdaterStatus::Checking;
                    updater.error = None;
                    updater.downloaded = 0;
                    updater.total = 0;
                }
                ShellUpdateStatus::UpToDate => {
                    updater.status = crate::updater::UpdaterStatus::UpToDate;
                    updater.hosted_version = None;
                    updater.error = None;
                    updater.downloaded = 0;
                    updater.total = 0;
                }
                ShellUpdateStatus::Ready { version } => {
                    updater.status = crate::updater::UpdaterStatus::Ready;
                    updater.hosted_version = Some(version);
                    updater.error = None;
                }
                ShellUpdateStatus::Error { message } => {
                    updater.status = crate::updater::UpdaterStatus::Error;
                    updater.error = Some(message);
                    updater.downloaded = 0;
                }
            }
            *dirty = true;
        }
        ShellMessage::OpenUrl { url } => {
            let mut tx = rune::Tx::default();
            crate::cloud::on_open_url(stepper.state_mut(), &url, &mut tx);
            *dirty = true;
        }
        ShellMessage::SnapshotRequest { request_id } => {
            let message = match snapshot::capture(stepper.state()) {
                Ok(snapshot) => RuntimeMessage::Snapshot {
                    request_id,
                    snapshot,
                },
                Err(error) => RuntimeMessage::Error {
                    message: format!("no se pudo capturar el snapshot: {error}"),
                },
            };
            if let Err(error) = out.message(&message) {
                eprintln!("lumon-runtime: snapshot falló: {error}");
                return false;
            }
        }
        ShellMessage::Input { event } => {
            apply_input(stepper.runtime_mut(), &event);
            *dirty = true;
        }
        ShellMessage::Resize {
            width,
            height,
            scale,
        } => {
            if width.is_finite()
                && height.is_finite()
                && scale.is_finite()
                && width >= 1.0
                && height >= 1.0
                && scale > 0.0
            {
                if let Err(error) = stepper.resize((width, height), scale) {
                    let _ = out.message(&RuntimeMessage::Error { message: error });
                } else {
                    *dirty = true;
                }
            }
        }
        ShellMessage::Drain { request_id } => {
            let _ = out.message(&RuntimeMessage::Drained { request_id });
        }
        ShellMessage::Quit => return false,
    }
    true
}

fn apply_input(rt: &mut rune::Runtime<State>, event: &InputEvent) {
    match event {
        InputEvent::PointerMove { x, y } => rt.pointer_move(*x, *y),
        InputEvent::PointerDown { x, y, button } => match button {
            PointerButton::Primary => rt.pointer_down(*x, *y),
            PointerButton::Secondary => rt.button_down(*x, *y, rune::PointerButton::Secondary),
            PointerButton::Middle => rt.button_down(*x, *y, rune::PointerButton::Middle),
        },
        InputEvent::PointerUp { x, y, button } => match button {
            PointerButton::Primary => rt.pointer_up(*x, *y),
            PointerButton::Secondary => rt.button_up(*x, *y, rune::PointerButton::Secondary),
            PointerButton::Middle => rt.button_up(*x, *y, rune::PointerButton::Middle),
        },
        InputEvent::Wheel { x, y, delta_y } => rt.wheel(*x, *y, *delta_y),
        InputEvent::Key {
            key,
            text,
            mods,
            repeat,
            pressed,
        } => {
            if let Some(event) = map_key_event(key, text.as_deref(), mods) {
                if *pressed {
                    if *repeat {
                        rt.repeat_key(event);
                    } else {
                        rt.key(event);
                    }
                } else {
                    rt.key_up(event);
                }
            }
        }
        InputEvent::CursorLeft => rt.pointer_leave(),
        InputEvent::Focus { .. } => {}
    }
}

fn map_key_event(key: &KeyValue, text: Option<&str>, mods: &KeyModifiers) -> Option<RuneKeyEvent> {
    use rune::Key as Rk;
    let rune_mods = RuneMods {
        shift: mods.shift,
        cmd: mods.ctrl,
        alt: mods.alt,
        ctrl: mods.ctrl,
        logo: mods.logo,
    };
    let command = mods.ctrl;
    let rune_key = match key {
        KeyValue::Character { value } => {
            if command {
                let chars: Vec<char> = value.chars().collect();
                if chars.len() == 1 && chars[0] == ' ' {
                    Rk::Text(" ".to_string())
                } else if chars.len() == 1 && chars[0].is_ascii_alphanumeric() {
                    Rk::Command(chars[0].to_ascii_lowercase())
                } else {
                    Rk::Text(text.unwrap_or(value).to_string())
                }
            } else {
                Rk::Text(text.unwrap_or(value).to_string())
            }
        }
        KeyValue::Named { key } => match key {
            NamedKey::Enter => Rk::Enter,
            NamedKey::Backspace => Rk::Backspace,
            NamedKey::Delete => Rk::Delete,
            NamedKey::Left => Rk::Left,
            NamedKey::Right => Rk::Right,
            NamedKey::Up => Rk::Up,
            NamedKey::Down => Rk::Down,
            NamedKey::Home => Rk::Home,
            NamedKey::End => Rk::End,
            NamedKey::PageUp => Rk::PageUp,
            NamedKey::PageDown => Rk::PageDown,
            NamedKey::Insert => Rk::Insert,
            NamedKey::Escape => Rk::Escape,
            NamedKey::Tab => Rk::Tab,
            NamedKey::Space => Rk::Text(" ".to_string()),
            NamedKey::ContextMenu => Rk::ContextMenu,
            NamedKey::PrintScreen => Rk::PrintScreen,
            NamedKey::CapsLock => Rk::CapsLock,
            NamedKey::NumLock => Rk::NumLock,
            NamedKey::ScrollLock => Rk::ScrollLock,
            NamedKey::Pause => Rk::Pause,
            NamedKey::Function(n) => Rk::Function(*n),
        },
        KeyValue::Unknown => return None,
    };
    Some(RuneKeyEvent {
        key: rune_key,
        mods: rune_mods,
    })
}
