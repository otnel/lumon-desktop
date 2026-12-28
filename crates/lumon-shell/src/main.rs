//! LUMON persistent native shell (hot-swap Phase 1 spike).
//!
//! The shell owns the single top-level window and its event loop for the lifetime of the
//! process. Runtime generations are separate `lumon-runtime` processes whose offscreen RGBA
//! frames arrive over stdout pipes. Accepting an update starts a second runtime, restores the
//! snapshot taken from the active one, then runs the update lens in this same window and swaps
//! the frame source underneath it. No window is destroyed or recreated.
//!
//! Build/run (from the workspace root):
//! `cargo run -p lumon-shell` (the runtime binary is looked up next to the shell executable,
//! or through `LUMON_RUNTIME_EXE`). Press F5, click the runtime's update button, or set
//! `LUMON_SPIKE_SWAP_AFTER=<seconds>` to trigger a swap.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// The spike calls Rune's raw-window-handle embedding entry point directly. That `unsafe` block
// is the only one in the shell and is kept under the same safety contract as Rune's own
// `embed_window` example; moving it behind `lumon-platform` is planned before real integration.
#![allow(unsafe_code)]

mod compositor;
mod frames;
mod runtime_proc;
mod updater;

#[path = "../../../src/shell_identity.rs"]
mod shell_identity;

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use lumon_protocol::{
    InputEvent, KeyModifiers, KeyValue, NamedKey, PROTOCOL_VERSION, PointerButton, RuntimeMessage,
    ShellMessage, SnapshotEnvelope,
};
use rune::embed::LayerHost;
use rune::{AppSpec, Cx, El, el};
use rune_window as winit;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey as WindowNamedKey};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{Window, WindowId};

use crate::compositor::ShellCompositor;
use crate::frames::{FrameSnapshot, ViewState};
use crate::runtime_proc::{RuntimeEvent, RuntimeHandle};
use crate::updater::{PreparedRuntime, UpdaterEvent};

/// Minimal state for the shell's own (empty) Rune surface; the compositor paints the runtime
/// frames instead of Rune's element tree.
#[derive(Default)]
pub struct ShellState;

fn shell_view(_state: &ShellState, _cx: &mut Cx<ShellState>) -> El {
    el()
}

fn shell_spec() -> AppSpec<ShellState> {
    AppSpec::new("LUMON", (1280.0, 800.0), ShellState::default, shell_view)
}

enum PrepStage {
    AwaitSnapshot {
        active_id: u64,
        request_id: u64,
        deadline: Instant,
    },
    WaitHello {
        target: RuntimeHandle,
        deadline: Instant,
        snapshot: SnapshotEnvelope,
        old_frame: FrameSnapshot,
        update_version: Option<String>,
    },
    WaitReady {
        target: RuntimeHandle,
        deadline: Instant,
        old_frame: FrameSnapshot,
        update_version: Option<String>,
    },
}

impl PrepStage {
    fn deadline(&self) -> Instant {
        match self {
            Self::AwaitSnapshot { deadline, .. }
            | Self::WaitHello { deadline, .. }
            | Self::WaitReady { deadline, .. } => *deadline,
        }
    }

    fn into_target(self) -> Option<RuntimeHandle> {
        match self {
            Self::AwaitSnapshot { .. } => None,
            Self::WaitHello { target, .. } | Self::WaitReady { target, .. } => Some(target),
        }
    }
}

struct Host {
    // Field order matters: the layer host (and its surface) must drop before the window.
    ui: Option<LayerHost<ShellState>>,
    window: Option<Arc<Window>>,
    view: Arc<ViewState>,
    events_tx: Sender<RuntimeEvent>,
    events_rx: Receiver<RuntimeEvent>,
    active: Option<RuntimeHandle>,
    pending: Option<RuntimeHandle>,
    pending_version: Option<String>,
    prep: Option<PrepStage>,
    updater_rx: Receiver<UpdaterEvent>,
    prepared_update: Option<PreparedRuntime>,
    lens_active: bool,
    swap_requested: bool,
    announce_update_on_ready: bool,
    update_announced: bool,
    generation: u32,
    snapshot_seq: u64,
    auto_swap_after: Option<Duration>,
    auto_swap_at: Option<Instant>,
    scale: f32,
    logical_size: (f32, f32),
    cursor: (f32, f32),
    modifiers: ModifiersState,
}

impl Host {
    fn new() -> Self {
        let (events_tx, events_rx) = mpsc::channel();
        let (updater_tx, updater_rx) = mpsc::channel();
        if std::env::var_os("LUMON_SHELL_UPDATE_DISABLE").is_none() {
            updater::start_check(env!("CARGO_PKG_VERSION"), updater_tx);
        }
        let auto_swap_after = std::env::var("LUMON_SPIKE_SWAP_AFTER")
            .ok()
            .and_then(|value| value.trim().parse::<f64>().ok())
            .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
            .map(Duration::from_secs_f64);
        Self {
            ui: None,
            window: None,
            view: Arc::new(ViewState::new()),
            events_tx,
            events_rx,
            active: None,
            pending: None,
            pending_version: None,
            prep: None,
            updater_rx,
            prepared_update: None,
            lens_active: false,
            swap_requested: false,
            announce_update_on_ready: std::env::var("LUMON_SPIKE_UPDATE_AVAILABLE")
                .is_ok_and(|value| matches!(value.trim(), "1" | "true" | "yes")),
            update_announced: false,
            generation: 1,
            snapshot_seq: 0,
            auto_swap_after,
            auto_swap_at: None,
            scale: 1.0,
            logical_size: (1280.0, 800.0),
            cursor: (0.0, 0.0),
            modifiers: ModifiersState::default(),
        }
    }

    /// Blocking handshake used only for the initial cold-start runtime.
    fn wait_hello(&mut self, runtime_id: u64, timeout: Duration) -> Result<(), String> {
        let deadline = Instant::now() + timeout;
        loop {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                return Err("tiempo agotado esperando hello del runtime".to_string());
            };
            match self
                .events_rx
                .recv_timeout(remaining.min(Duration::from_millis(200)))
            {
                Ok(event) if event.runtime_id == runtime_id => match event.message {
                    RuntimeMessage::Hello {
                        protocol,
                        runtime_version,
                        ..
                    } => {
                        if protocol != PROTOCOL_VERSION {
                            return Err(format!(
                                "protocolo incompatible: shell {PROTOCOL_VERSION}, runtime {protocol}"
                            ));
                        }
                        eprintln!("[shell] runtime {runtime_id} listo (versión {runtime_version})");
                        return Ok(());
                    }
                    RuntimeMessage::Error { message } => return Err(message),
                    other => eprintln!(
                        "[shell] runtime {runtime_id}: mensaje inesperado en hello: {other:?}"
                    ),
                },
                Ok(event) => {
                    self.handle_background_event(&event);
                }
                Err(RecvTimeoutError::Timeout) => {
                    if Instant::now() >= deadline {
                        return Err("tiempo agotado esperando hello del runtime".to_string());
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("canal de eventos del runtime cerrado".to_string());
                }
            }
        }
    }

    fn handle_background_event(&self, event: &RuntimeEvent) {
        if let RuntimeMessage::Error { message } = &event.message {
            // Intentional retirements also close the pipe; only surface real messages.
            if message != "el canal del runtime se cerró" {
                eprintln!("[shell] runtime {}: {message}", event.runtime_id);
            }
        }
    }

    /// Spawns the cold-start runtime, waits for its hello handshake and sends the viewport size.
    fn spawn_runtime(&mut self, label: &str) -> Result<RuntimeHandle, String> {
        let exe = if std::env::var_os("LUMON_RUNTIME_EXE").is_some() {
            None
        } else {
            updater::active_runtime_path()
        };
        let handle = RuntimeHandle::spawn_with_exe(label, self.events_tx.clone(), exe)?;
        if let Err(error) = self.wait_hello(handle.id, Duration::from_secs(12)) {
            handle.retire();
            return Err(error);
        }
        let (width, height) = self.logical_size;
        if let Err(error) = handle.send(&ShellMessage::Resize {
            width,
            height,
            scale: self.scale,
        }) {
            handle.retire();
            return Err(error);
        }
        Ok(handle)
    }

    /// Begins a non-blocking update: asks the active runtime for a snapshot and returns
    /// immediately. The active runtime keeps rendering and accepting input while the next
    /// generation starts, restores and warms up on its own; `handle_runtime_event` advances
    /// the preparation state machine.
    fn request_update(&mut self) {
        if self.lens_active || self.prep.is_some() {
            return;
        }
        let Some(active) = self.active.as_ref() else {
            return;
        };
        let active_id = active.id;
        self.snapshot_seq = self.snapshot_seq.wrapping_add(1).max(1);
        let request_id = self.snapshot_seq;
        if let Err(error) = active.send(&ShellMessage::SnapshotRequest { request_id }) {
            eprintln!("[shell] no se pudo pedir el snapshot: {error}");
            return;
        }
        self.prep = Some(PrepStage::AwaitSnapshot {
            active_id,
            request_id,
            deadline: Instant::now() + Duration::from_secs(5),
        });
    }

    fn abort_prep(&mut self, reason: &str) {
        if let Some(stage) = self.prep.take() {
            if let Some(target) = stage.into_target() {
                target.retire();
            }
            eprintln!("[shell] preparación cancelada: {reason}");
        }
    }

    fn check_prep_timeout(&mut self) {
        if self
            .prep
            .as_ref()
            .is_some_and(|stage| Instant::now() >= stage.deadline())
        {
            self.abort_prep("tiempo agotado");
        }
    }

    fn handle_runtime_event(&mut self, event: RuntimeEvent) {
        let active_id = self.active.as_ref().map(|active| active.id);
        let message = event.message.clone();

        if let Some(stage) = self.prep.take() {
            match stage {
                PrepStage::AwaitSnapshot {
                    active_id: wait_id,
                    request_id,
                    deadline,
                } => {
                    if event.runtime_id == wait_id {
                        match &message {
                            RuntimeMessage::Snapshot {
                                request_id: got,
                                snapshot,
                            } if *got == request_id => {
                                let Some(old_frame) = self
                                    .active
                                    .as_ref()
                                    .and_then(|active| active.frames.latest())
                                    .map(|latest| latest.frame)
                                else {
                                    eprintln!(
                                        "[shell] la generación activa no tiene frame que congelar"
                                    );
                                    return;
                                };
                                let label = format!("v{}", self.generation + 1);
                                eprintln!("[shell] preparando la generación {label} en paralelo…");
                                let prepared_update = self.prepared_update.take();
                                let exe = prepared_update.as_ref().map(|item| item.path.clone());
                                let update_version =
                                    prepared_update.as_ref().map(|item| item.version.clone());
                                match RuntimeHandle::spawn_with_exe(
                                    &label,
                                    self.events_tx.clone(),
                                    exe,
                                ) {
                                    Ok(target) => {
                                        self.prep = Some(PrepStage::WaitHello {
                                            target,
                                            deadline: Instant::now() + Duration::from_secs(12),
                                            snapshot: snapshot.clone(),
                                            old_frame,
                                            update_version,
                                        });
                                    }
                                    Err(error) => {
                                        self.prepared_update = prepared_update;
                                        eprintln!(
                                            "[shell] no se pudo iniciar la nueva generación: {error}"
                                        );
                                    }
                                }
                                return;
                            }
                            RuntimeMessage::Error { message } => {
                                eprintln!("[shell] snapshot fallido: {message}");
                                return;
                            }
                            _ => {
                                self.prep = Some(PrepStage::AwaitSnapshot {
                                    active_id: wait_id,
                                    request_id,
                                    deadline,
                                });
                            }
                        }
                    } else {
                        self.prep = Some(stage);
                    }
                }
                PrepStage::WaitHello {
                    target,
                    deadline,
                    snapshot,
                    old_frame,
                    update_version,
                } => {
                    if event.runtime_id == target.id {
                        match &message {
                            RuntimeMessage::Hello { protocol, .. } => {
                                if *protocol != PROTOCOL_VERSION {
                                    eprintln!(
                                        "[shell] protocolo incompatible: shell {PROTOCOL_VERSION}, runtime {protocol}"
                                    );
                                    target.retire();
                                    return;
                                }
                                let (width, height) = self.logical_size;
                                let configured = target
                                    .send(&ShellMessage::Resize {
                                        width,
                                        height,
                                        scale: self.scale,
                                    })
                                    .and_then(|_| {
                                        target.send(&ShellMessage::Restore {
                                            snapshot: snapshot.clone(),
                                        })
                                    })
                                    .and_then(|_| target.send(&ShellMessage::Start));
                                match configured {
                                    Ok(()) => {
                                        self.prep = Some(PrepStage::WaitReady {
                                            target,
                                            deadline: Instant::now() + Duration::from_secs(12),
                                            old_frame,
                                            update_version,
                                        });
                                    }
                                    Err(error) => {
                                        eprintln!(
                                            "[shell] no se pudo configurar la nueva generación: {error}"
                                        );
                                        target.retire();
                                    }
                                }
                                return;
                            }
                            RuntimeMessage::Error { message } => {
                                eprintln!("[shell] la nueva generación falló: {message}");
                                target.retire();
                                return;
                            }
                            _ => {
                                self.prep = Some(PrepStage::WaitHello {
                                    target,
                                    deadline,
                                    snapshot,
                                    old_frame,
                                    update_version,
                                });
                            }
                        }
                    } else {
                        self.prep = Some(PrepStage::WaitHello {
                            target,
                            deadline,
                            snapshot,
                            old_frame,
                            update_version,
                        });
                    }
                }
                PrepStage::WaitReady {
                    target,
                    deadline,
                    old_frame,
                    update_version,
                } => {
                    if event.runtime_id == target.id {
                        match &message {
                            RuntimeMessage::Ready => {
                                let Some(new_frame) =
                                    target.frames.latest().map(|latest| latest.frame)
                                else {
                                    eprintln!(
                                        "[shell] la nueva generación no entregó su primer frame; se descarta"
                                    );
                                    target.retire();
                                    return;
                                };
                                if let Ok(generation) =
                                    target.label.trim_start_matches('v').parse::<u32>()
                                {
                                    self.generation = generation;
                                }
                                eprintln!(
                                    "[shell] nueva generación {} lista; iniciando lente",
                                    target.label
                                );
                                self.view.start_lens(old_frame, new_frame);
                                self.pending = Some(target);
                                self.pending_version = update_version;
                                self.lens_active = true;
                                return;
                            }
                            RuntimeMessage::Error { message } => {
                                eprintln!("[shell] la nueva generación falló: {message}");
                                target.retire();
                                return;
                            }
                            _ => {
                                self.prep = Some(PrepStage::WaitReady {
                                    target,
                                    deadline,
                                    old_frame,
                                    update_version,
                                });
                            }
                        }
                    } else {
                        self.prep = Some(PrepStage::WaitReady {
                            target,
                            deadline,
                            old_frame,
                            update_version,
                        });
                    }
                }
            }
        }

        // Events not consumed by preparation belong to the active runtime (or stray targets).
        if Some(event.runtime_id) == active_id {
            match event.message {
                RuntimeMessage::Ready => {}
                RuntimeMessage::UpdateRequested => {
                    eprintln!("[shell] el runtime pidió actualizar");
                    self.swap_requested = true;
                }
                RuntimeMessage::Error { message } => {
                    if message != "el canal del runtime se cerró" {
                        eprintln!("[shell] runtime {}: {message}", event.runtime_id);
                    }
                }
                _ => {}
            }
        } else if let RuntimeMessage::Error { message } = &event.message {
            if message != "el canal del runtime se cerró" {
                eprintln!("[shell] runtime {}: {message}", event.runtime_id);
            }
        }
    }

    fn drain_events(&mut self) {
        while let Ok(event) = self.events_rx.try_recv() {
            self.handle_runtime_event(event);
        }
    }

    fn drain_updater_events(&mut self) {
        while let Ok(event) = self.updater_rx.try_recv() {
            match event {
                UpdaterEvent::Prepared(prepared) => {
                    eprintln!(
                        "[shell] runtime {} verificado y preparado en {}",
                        prepared.version,
                        prepared.path.display()
                    );
                    self.prepared_update = Some(prepared);
                }
                UpdaterEvent::NoUpdate => {}
                UpdaterEvent::Error(message) => {
                    eprintln!("[shell] updater: {message}");
                }
            }
        }
    }

    fn maybe_announce_update(&mut self) {
        if self.update_announced
            || !(self.announce_update_on_ready || self.prepared_update.is_some())
            || self.lens_active
            || self.prep.is_some()
        {
            return;
        }
        let Some(active) = self.active.as_ref() else {
            return;
        };
        if active
            .send(&ShellMessage::UpdateAvailable { available: true })
            .is_ok()
        {
            self.update_announced = true;
            eprintln!("[shell] actualización disponible anunciada al runtime");
        }
    }

    fn finish_lens_if_due(&mut self) {
        if !self.lens_active {
            return;
        }
        let Some(progress) = self.view.lens_progress() else {
            return;
        };
        if progress < 1.0 {
            return;
        }
        let Some(target) = self.pending.take() else {
            return;
        };
        let label = target.label.clone();
        if let Some(version) = self.pending_version.take() {
            if let Err(error) = updater::commit_version(&version) {
                eprintln!("[shell] no se pudo registrar el runtime {version}: {error}");
            } else {
                eprintln!("[shell] runtime {version} confirmado como activo");
            }
        }
        self.view.finish_lens(Arc::clone(&target.frames));
        let old = self.active.replace(target);
        if let Some(old) = old {
            old.retire();
        }
        if let Some(window) = self.window.as_ref() {
            window.set_title(&format!("LUMON — hot swap nativo (spike) · {label}"));
        }
        self.lens_active = false;
        eprintln!("[shell] swap completado: generación {label} activa en la misma ventana");
    }

    fn send_resize(&self) {
        let resize = ShellMessage::Resize {
            width: self.logical_size.0,
            height: self.logical_size.1,
            scale: self.scale,
        };
        if let Some(active) = self.active.as_ref() {
            let _ = active.send(&resize);
        }
        if let Some(pending) = self.pending.as_ref() {
            let _ = pending.send(&resize);
        }
        if let Some(target) = self.prep.as_ref().and_then(|stage| match stage {
            PrepStage::WaitHello { target, .. } | PrepStage::WaitReady { target, .. } => {
                Some(target)
            }
            PrepStage::AwaitSnapshot { .. } => None,
        }) {
            let _ = target.send(&resize);
        }
    }

    fn forward_input(&self, event: InputEvent) {
        if self.lens_active {
            return;
        }
        // During non-blocking preparation input still goes to the visible active runtime.
        if let Some(active) = self.active.as_ref() {
            let _ = active.send(&ShellMessage::Input { event });
        }
    }

    fn shutdown(&mut self) {
        if let Some(stage) = self.prep.take() {
            if let Some(target) = stage.into_target() {
                target.retire();
            }
        }
        if let Some(pending) = self.pending.take() {
            pending.retire();
        }
        if let Some(active) = self.active.take() {
            active.retire();
        }
    }
}
impl ApplicationHandler for Host {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.ui.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("LUMON — hot swap nativo (spike)")
            .with_inner_size(LogicalSize::new(1280.0, 800.0))
            .with_min_inner_size(LogicalSize::new(960.0, 600.0));
        let window = match event_loop.create_window(attrs) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                eprintln!("[shell] no se pudo crear la ventana: {error}");
                event_loop.exit();
                return;
            }
        };
        let scale = window.scale_factor() as f32;
        let size = window.inner_size().to_logical::<f32>(scale as f64);
        let (Ok(display), Ok(handle)) = (window.display_handle(), window.window_handle()) else {
            eprintln!("[shell] la ventana no expone handles nativos");
            event_loop.exit();
            return;
        };
        let spec = shell_spec();
        // SAFETY: `window` is stored on `Host` after `ui` (see field order) so the surface is
        // dropped before the window, and every call runs on this window's UI thread.
        let ui = unsafe {
            LayerHost::from_window_handle(
                display.as_raw(),
                handle.as_raw(),
                &spec,
                ShellState,
                (size.width, size.height),
                scale,
                true,
                Arc::new(|| {}),
            )
        };
        let ui = match ui {
            Ok(ui) => ui.with_compositor(ShellCompositor::new(Arc::clone(&self.view))),
            Err(error) => {
                eprintln!("[shell] no se pudo adjuntar Rune a la ventana: {error}");
                event_loop.exit();
                return;
            }
        };
        self.window = Some(window);
        self.ui = Some(ui);
        self.scale = scale;
        self.logical_size = (size.width, size.height);

        match self.spawn_runtime("v1") {
            Ok(runtime) => {
                if let Err(error) = runtime.send(&ShellMessage::Start) {
                    eprintln!("[shell] no se pudo iniciar el runtime v1: {error}");
                    runtime.retire();
                } else {
                    self.view.set_live(Arc::clone(&runtime.frames));
                    self.active = Some(runtime);
                    if let Some(delay) = self.auto_swap_after {
                        self.auto_swap_at = Some(Instant::now() + delay);
                    }
                }
            }
            Err(error) => eprintln!("[shell] no se pudo iniciar el runtime v1: {error}"),
        }
        event_loop.set_control_flow(ControlFlow::Poll);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if self.ui.is_none() {
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                self.shutdown();
                self.ui = None;
                self.window = None;
                event_loop.exit();
            }
            WindowEvent::Resized(px) => {
                let scale = self.scale;
                if px.width == 0 || px.height == 0 {
                    return;
                }
                let width = px.width as f32 / scale;
                let height = px.height as f32 / scale;
                self.logical_size = (width, height);
                if let Some(ui) = self.ui.as_mut() {
                    ui.resize((width, height), scale);
                }
                self.send_resize();
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                let scale = scale_factor as f32;
                let Some(window) = self.window.as_ref() else {
                    return;
                };
                let px = window.inner_size();
                if px.width == 0 || px.height == 0 {
                    return;
                }
                let width = px.width as f32 / scale;
                let height = px.height as f32 / scale;
                self.scale = scale;
                self.logical_size = (width, height);
                if let Some(ui) = self.ui.as_mut() {
                    ui.resize((width, height), scale);
                }
                self.send_resize();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let scale = self.scale;
                let x = position.x as f32 / scale;
                let y = position.y as f32 / scale;
                self.cursor = (x, y);
                self.forward_input(InputEvent::PointerMove { x, y });
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => PointerButton::Primary,
                    MouseButton::Right => PointerButton::Secondary,
                    MouseButton::Middle => PointerButton::Middle,
                    _ => return,
                };
                let (x, y) = self.cursor;
                let event = match state {
                    ElementState::Pressed => InputEvent::PointerDown { x, y, button },
                    ElementState::Released => InputEvent::PointerUp { x, y, button },
                };
                self.forward_input(event);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let scale = self.scale;
                let delta_y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y * 32.0,
                    MouseScrollDelta::PixelDelta(position) => position.y as f32 / scale,
                };
                let (x, y) = self.cursor;
                self.forward_input(InputEvent::Wheel { x, y, delta_y });
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed
                    && !event.repeat
                    && matches!(event.logical_key, Key::Named(WindowNamedKey::F5))
                {
                    self.swap_requested = true;
                } else {
                    let wire = translate_key_event(&event, self.modifiers);
                    self.forward_input(wire);
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.forward_input(InputEvent::CursorLeft);
            }
            WindowEvent::Focused(focused) => {
                self.forward_input(InputEvent::Focus { focused });
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        self.drain_updater_events();
        self.drain_events();
        self.maybe_announce_update();
        self.check_prep_timeout();

        if let Some(at) = self.auto_swap_at {
            if Instant::now() >= at {
                self.auto_swap_at = None;
                self.swap_requested = true;
            }
        }
        if self.swap_requested {
            self.swap_requested = false;
            self.request_update();
        }
        self.finish_lens_if_due();

        if let Some(ui) = self.ui.as_mut() {
            let _ = ui.frame();
        }
        std::thread::sleep(Duration::from_millis(8));
    }
}

fn translate_key_event(event: &winit::keyboard::KeyEvent, modifiers: ModifiersState) -> InputEvent {
    let key = match &event.logical_key {
        Key::Character(value) => KeyValue::Character {
            value: value.to_string(),
        },
        Key::Named(named) => match window_named_key(named) {
            Some(key) => KeyValue::Named { key },
            None => KeyValue::Unknown,
        },
        _ => KeyValue::Unknown,
    };
    let pressed = event.state == ElementState::Pressed;
    InputEvent::Key {
        key,
        text: if pressed {
            event.text.as_ref().map(|text| text.to_string())
        } else {
            None
        },
        mods: KeyModifiers {
            shift: modifiers.shift_key(),
            ctrl: modifiers.control_key(),
            alt: modifiers.alt_key(),
            logo: modifiers.super_key(),
        },
        repeat: event.repeat,
        pressed,
    }
}

fn window_named_key(named: &WindowNamedKey) -> Option<NamedKey> {
    Some(match named {
        WindowNamedKey::Enter => NamedKey::Enter,
        WindowNamedKey::Backspace => NamedKey::Backspace,
        WindowNamedKey::Delete => NamedKey::Delete,
        WindowNamedKey::ArrowLeft => NamedKey::Left,
        WindowNamedKey::ArrowRight => NamedKey::Right,
        WindowNamedKey::ArrowUp => NamedKey::Up,
        WindowNamedKey::ArrowDown => NamedKey::Down,
        WindowNamedKey::Home => NamedKey::Home,
        WindowNamedKey::End => NamedKey::End,
        WindowNamedKey::PageUp => NamedKey::PageUp,
        WindowNamedKey::PageDown => NamedKey::PageDown,
        WindowNamedKey::Insert => NamedKey::Insert,
        WindowNamedKey::Escape => NamedKey::Escape,
        WindowNamedKey::Tab => NamedKey::Tab,
        WindowNamedKey::Space => NamedKey::Space,
        WindowNamedKey::ContextMenu => NamedKey::ContextMenu,
        WindowNamedKey::PrintScreen => NamedKey::PrintScreen,
        WindowNamedKey::CapsLock => NamedKey::CapsLock,
        WindowNamedKey::NumLock => NamedKey::NumLock,
        WindowNamedKey::ScrollLock => NamedKey::ScrollLock,
        WindowNamedKey::Pause => NamedKey::Pause,
        WindowNamedKey::F1 => NamedKey::Function(1),
        WindowNamedKey::F2 => NamedKey::Function(2),
        WindowNamedKey::F3 => NamedKey::Function(3),
        WindowNamedKey::F4 => NamedKey::Function(4),
        WindowNamedKey::F5 => NamedKey::Function(5),
        WindowNamedKey::F6 => NamedKey::Function(6),
        WindowNamedKey::F7 => NamedKey::Function(7),
        WindowNamedKey::F8 => NamedKey::Function(8),
        WindowNamedKey::F9 => NamedKey::Function(9),
        WindowNamedKey::F10 => NamedKey::Function(10),
        WindowNamedKey::F11 => NamedKey::Function(11),
        WindowNamedKey::F12 => NamedKey::Function(12),
        WindowNamedKey::F13 => NamedKey::Function(13),
        WindowNamedKey::F14 => NamedKey::Function(14),
        WindowNamedKey::F15 => NamedKey::Function(15),
        WindowNamedKey::F16 => NamedKey::Function(16),
        WindowNamedKey::F17 => NamedKey::Function(17),
        WindowNamedKey::F18 => NamedKey::Function(18),
        WindowNamedKey::F19 => NamedKey::Function(19),
        WindowNamedKey::F20 => NamedKey::Function(20),
        WindowNamedKey::F21 => NamedKey::Function(21),
        WindowNamedKey::F22 => NamedKey::Function(22),
        WindowNamedKey::F23 => NamedKey::Function(23),
        WindowNamedKey::F24 => NamedKey::Function(24),
        _ => return None,
    })
}

fn main() {
    shell_identity::register();
    let event_loop = match EventLoop::new() {
        Ok(event_loop) => event_loop,
        Err(error) => {
            eprintln!("[shell] no se pudo crear el event loop: {error}");
            std::process::exit(1);
        }
    };
    let mut host = Host::new();
    if let Err(error) = event_loop.run_app(&mut host) {
        eprintln!("[shell] error del event loop: {error}");
        std::process::exit(1);
    }
    host.shutdown();
}
