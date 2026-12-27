//! LUMON versioned Rune runtime (native hot-swap Phase 1).
//!
//! This process owns no top-level window. Rune renders the app offscreen through
//! `HeadlessStepper`, and every stepped frame is sent to the persistent shell as an RGBA8 frame
//! packet over the inherited stdout pipe. Input, resize, snapshot/restore and shutdown travel the
//! other way over stdin. The same protocol works for the real Lumon app once its modules move
//! here; this binary is the Phase 1 vertical slice with a small demo view.

use std::io;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use lumon_protocol::{
    read_packet, write_frame, write_runtime_message, FrameHeader, InputEvent, PointerButton,
    RuntimeMessage, ShellMessage, SnapshotEnvelope, PROTOCOL_VERSION,
};
use rune::tooling::{HeadlessStepper, HeadlessStepperConfig};
use rune::{col, oklch, text, Cx, El, TextStyle};

const DEFAULT_WIDTH: f32 = 1280.0;
const DEFAULT_HEIGHT: f32 = 800.0;
const TARGET_FPS: f64 = 30.0;

static RUNTIME_LABEL: OnceLock<String> = OnceLock::new();
static OUTPUT: OnceLock<Output> = OnceLock::new();

fn label() -> &'static str {
    RUNTIME_LABEL.get().map(String::as_str).unwrap_or("v1")
}

/// Demo update action: reports `UpdateRequested` to the shell, which owns the lens and staging.
fn request_update(_s: &mut DemoState) {
    if let Some(out) = OUTPUT.get() {
        let _ = out.message(&RuntimeMessage::UpdateRequested);
    }
}

/// UI state owned by the runtime and handed to the next generation through a snapshot.
struct DemoState {
    label: String,
    clicks: u32,
    clock: f64,
}

impl Default for DemoState {
    fn default() -> Self {
        Self {
            label: label().to_string(),
            clicks: 0,
            clock: 0.0,
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq)]
struct DemoSnapshot {
    clicks: u32,
}

fn view(s: &DemoState, _: &mut Cx<DemoState>) -> El {
    let pulse = ((s.clock * 2.0).sin() * 0.5 + 0.5) as f32;
    let accent = oklch(0.62, 0.16, 250.0 + pulse * 40.0);
    col()
        .key("root")
        .w_full()
        .h_full()
        .padding(36.0)
        .gap(18.0)
        .fill(oklch(0.16, 0.02, 265.0))
        .child(text("LUMON native hot-swap runtime").font(TextStyle::new(24.0, 650.0)))
        .child(text(format!("Generation: {}", s.label)).font(TextStyle::new(18.0, 500.0)))
        .child(text(format!("Runtime clock: {:.2}s", s.clock)).font(TextStyle::new(14.0, 400.0)))
        .child(
            col()
                .key("spike-button")
                .w(300.0)
                .h(64.0)
                .radius(16.0)
                .center()
                .fill(accent)
                .on_press(|s: &mut DemoState| s.clicks += 1)
                .child(
                    text(format!("Clicks: {} (click me)", s.clicks))
                        .font(TextStyle::new(17.0, 600.0)),
                ),
        )
        .child(
            col()
                .key("pulse")
                .w(300.0)
                .h(10.0)
                .radius(5.0)
                .fill(oklch(0.32, 0.03, 265.0))
                .child(
                    col()
                        .absolute(pulse * 260.0, 0.0)
                        .w(40.0)
                        .h(10.0)
                        .radius(5.0)
                        .fill(oklch(0.86, 0.10, 205.0)),
                ),
        )
        .child(
            col()
                .key("update-button")
                .w(360.0)
                .h(52.0)
                .radius(14.0)
                .center()
                .fill(oklch(0.36, 0.05, 265.0))
                .on_press(|s: &mut DemoState| request_update(s))
                .child(
                    text("Solicitar actualización (hot swap)").font(TextStyle::new(15.0, 500.0)),
                ),
        )
        .child(
            text("Input arrives from the shell over stdin; frames return over stdout.")
                .font(TextStyle::new(12.0, 400.0)),
        )
}

fn poll(s: &mut DemoState, t: f64, _tx: &mut rune::Tx) -> bool {
    s.clock = t;
    true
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
    let out = Output::new();
    let _ = OUTPUT.set(out.clone());

    // Build the Rune app with the frame sink that ships each stepped frame to the shell.
    let frame_out = out.clone();
    let app = rune::App::new(rune::AppSpec::<DemoState> {
        poll: Some(poll),
        ..rune::AppSpec::new(
            "LUMON Runtime",
            (DEFAULT_WIDTH, DEFAULT_HEIGHT),
            DemoState::default,
            view,
        )
    })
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
            .fps(TARGET_FPS)
            .gpu_timestamps(false),
    ) {
        Ok(stepper) => stepper,
        Err(error) => {
            let _ = out.message(&RuntimeMessage::Error {
                message: format!("cannot start headless Rune runtime: {error}"),
            });
            eprintln!("lumon-runtime: {error}");
            std::process::exit(2);
        }
    };

    // Reader thread: stdin packets become queued shell messages. EOF means the shell is gone.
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
                        Err(error) => eprintln!("lumon-runtime: bad shell message: {error}"),
                    },
                    Ok(None) => break,
                    Err(error) => {
                        eprintln!("lumon-runtime: stdin error: {error}");
                        break;
                    }
                }
            }
        })
        .expect("spawn stdin reader");

    // Handshake: wait for Hello before emitting frames.
    loop {
        match rx.recv() {
            Ok(ShellMessage::Hello { protocol }) => {
                if protocol != PROTOCOL_VERSION {
                    let _ = out.message(&RuntimeMessage::Error {
                        message: format!(
                            "protocol mismatch: shell {protocol}, runtime {}",
                            PROTOCOL_VERSION
                        ),
                    });
                    std::process::exit(3);
                }
                if let Err(error) = out.message(&RuntimeMessage::Hello {
                    protocol: PROTOCOL_VERSION,
                    runtime_version: label.clone(),
                    capabilities: vec!["frames.rgba8".into(), "pointer".into(), "wheel".into()],
                }) {
                    eprintln!("lumon-runtime: handshake write failed: {error}");
                    return;
                }
                break;
            }
            Ok(other) => eprintln!("lumon-runtime: message before hello ignored: {other:?}"),
            Err(_) => return,
        }
    }

    let frame_interval = Duration::from_secs_f64(1.0 / TARGET_FPS);
    let mut next_frame = Instant::now();
    let mut dirty = true;
    let mut started = false;
    let mut pending_snapshot: Option<u64> = None;

    'main: loop {
        // Drain all queued messages without blocking first.
        loop {
            match rx.try_recv() {
                Ok(message) => {
                    if !handle_message(
                        message,
                        &mut stepper,
                        &out,
                        &mut started,
                        &mut pending_snapshot,
                        &mut dirty,
                    ) {
                        break 'main;
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => break 'main,
            }
        }

        let now = Instant::now();
        if started && (now >= next_frame || dirty) {
            if let Some(request_id) = pending_snapshot.take() {
                let snapshot = DemoSnapshot {
                    clicks: stepper.state().clicks,
                };
                let message = match SnapshotEnvelope::new(&snapshot) {
                    Ok(snapshot) => RuntimeMessage::Snapshot {
                        request_id,
                        snapshot,
                    },
                    Err(error) => RuntimeMessage::Error {
                        message: format!("cannot encode snapshot: {error}"),
                    },
                };
                if let Err(error) = out.message(&message) {
                    eprintln!("lumon-runtime: snapshot write failed: {error}");
                    break 'main;
                }
            }
            if let Err(error) = stepper.step_frame() {
                // A closed shell pipe surfaces here through the frame sink.
                eprintln!("lumon-runtime: frame step failed: {error}");
                break 'main;
            }
            dirty = false;
            next_frame = now + frame_interval;
        }

        let wait = if started {
            next_frame.saturating_duration_since(Instant::now())
        } else {
            Duration::from_millis(50)
        };
        match rx.recv_timeout(wait.min(Duration::from_millis(50))) {
            Ok(message) => {
                if !handle_message(
                    message,
                    &mut stepper,
                    &out,
                    &mut started,
                    &mut pending_snapshot,
                    &mut dirty,
                ) {
                    break;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }

    let _ = stepper.finish();
}

/// Applies one shell message. Returns `false` when the runtime should exit.
fn handle_message(
    message: ShellMessage,
    stepper: &mut HeadlessStepper<DemoState>,
    out: &Output,
    started: &mut bool,
    pending_snapshot: &mut Option<u64>,
    dirty: &mut bool,
) -> bool {
    match message {
        ShellMessage::Hello { .. } => {}
        ShellMessage::Start => {
            *started = true;
            *dirty = true;
        }
        ShellMessage::Restore { snapshot } => match snapshot.decode::<DemoSnapshot>() {
            Ok(restored) => {
                stepper.state_mut().clicks = restored.clicks;
                *dirty = true;
            }
            Err(error) => {
                let _ = out.message(&RuntimeMessage::Error {
                    message: format!("cannot restore snapshot: {error}"),
                });
            }
        },
        ShellMessage::SnapshotRequest { request_id } => {
            *pending_snapshot = Some(request_id);
            *dirty = true;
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
            return false;
        }
        ShellMessage::Quit => return false,
    }
    true
}

fn apply_input(rt: &mut rune::Runtime<DemoState>, event: &InputEvent) {
    match *event {
        InputEvent::PointerMove { x, y } => rt.pointer_move(x, y),
        InputEvent::PointerDown { x, y, button } => match button {
            PointerButton::Primary => rt.pointer_down(x, y),
            PointerButton::Secondary => rt.button_down(x, y, rune::PointerButton::Secondary),
            PointerButton::Middle => rt.button_down(x, y, rune::PointerButton::Middle),
        },
        InputEvent::PointerUp { x, y, button } => match button {
            PointerButton::Primary => rt.pointer_up(x, y),
            PointerButton::Secondary => rt.button_up(x, y, rune::PointerButton::Secondary),
            PointerButton::Middle => rt.button_up(x, y, rune::PointerButton::Middle),
        },
        InputEvent::Wheel { x, y, delta_y } => rt.wheel(x, y, delta_y),
        InputEvent::CursorLeft => rt.pointer_leave(),
        InputEvent::Focus { .. } => {}
    }
}
