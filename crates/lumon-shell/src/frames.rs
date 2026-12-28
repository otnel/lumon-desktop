//! Frame buffers shared between runtime reader threads, the host state machine and the
//! compositor. Only the latest frame per runtime is retained, so a slow compositor drops frames
//! instead of building an unbounded queue.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use lumon_protocol::FrameHeader;

/// Update lens duration. Kept identical to the existing app transition (`src/transition.rs`).
pub const SWAP_SECS: f64 = 1.7;
/// Lens origin in normalized window coordinates (bottom-left update action).
pub const LENS_ORIGIN: [f32; 2] = [0.13, 0.86];
/// Lens progress at which the incoming generation becomes the shader's `new_tex`. Before this
/// point the old generation is shown and the shader fades it to the blackout canvas; from here on
/// the new generation feeds the bubble, sweep and settle phases.
pub const LENS_SWAP_PROGRESS: f32 = 0.13;

static NEXT_RUNTIME_ID: AtomicU64 = AtomicU64::new(1);

/// One immutable RGBA8 frame received from a runtime.
#[derive(Clone)]
pub struct FrameSnapshot {
    pub header: FrameHeader,
    pub pixels: Arc<Vec<u8>>,
}

/// Latest frame plus a serial that increments per delivered frame.
#[derive(Clone)]
pub struct LatestFrame {
    pub serial: u64,
    pub frame: FrameSnapshot,
}

struct FrameState {
    latest: Option<FrameSnapshot>,
    serial: u64,
}

/// Latest-frame mailbox for one runtime process.
pub struct RuntimeFrames {
    id: u64,
    state: Mutex<FrameState>,
    ready: Condvar,
}

impl RuntimeFrames {
    pub fn new() -> Self {
        Self {
            id: NEXT_RUNTIME_ID.fetch_add(1, Ordering::SeqCst),
            state: Mutex::new(FrameState {
                latest: None,
                serial: 0,
            }),
            ready: Condvar::new(),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn publish(&self, frame: FrameSnapshot) {
        if let Ok(mut state) = self.state.lock() {
            state.latest = Some(frame);
            state.serial = state.serial.wrapping_add(1);
        }
        self.ready.notify_all();
    }

    pub fn latest(&self) -> Option<LatestFrame> {
        let state = self.state.lock().ok()?;
        let frame = state.latest.clone()?;
        Some(LatestFrame {
            serial: state.serial,
            frame,
        })
    }

    /// Blocks until the runtime delivers its first frame or `timeout` elapses.
    #[allow(dead_code)]
    pub fn wait_first(&self, timeout: Duration) -> Option<FrameSnapshot> {
        let deadline = Instant::now() + timeout;
        let mut state = self.state.lock().ok()?;
        loop {
            if let Some(frame) = state.latest.clone() {
                return Some(frame);
            }
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            let (next, _) = self.ready.wait_timeout(state, deadline - now).ok()?;
            state = next;
        }
    }
}

/// What the compositor should present right now.
#[derive(Clone)]
pub enum Present {
    /// No runtime frame yet: clear to the window background.
    Empty,
    /// Show the latest frame of this runtime generation.
    Live(Arc<RuntimeFrames>),
    /// Update lens over frozen `old` and `new` frames.
    Lens {
        token: u64,
        old: FrameSnapshot,
        new: FrameSnapshot,
        started: Instant,
    },
}

impl Present {
    pub fn lens_progress(&self) -> Option<f32> {
        match self {
            Self::Lens { started, .. } => {
                Some((started.elapsed().as_secs_f64() / SWAP_SECS).clamp(0.0, 1.0) as f32)
            }
            _ => None,
        }
    }
}

/// Shared presentation state read by the compositor and updated by the host state machine.
pub struct ViewState {
    inner: Mutex<Present>,
    next_token: AtomicU64,
}

impl ViewState {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Present::Empty),
            next_token: AtomicU64::new(1),
        }
    }

    pub fn set_live(&self, frames: Arc<RuntimeFrames>) {
        if let Ok(mut inner) = self.inner.lock() {
            *inner = Present::Live(frames);
        }
    }

    /// Freezes both frames and starts the update lens.
    pub fn start_lens(&self, old: FrameSnapshot, new: FrameSnapshot) -> u64 {
        let token = self.next_token.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut inner) = self.inner.lock() {
            *inner = Present::Lens {
                token,
                old,
                new,
                started: Instant::now(),
            };
        }
        token
    }

    /// Switches from the lens to live frames of the committed generation.
    pub fn finish_lens(&self, frames: Arc<RuntimeFrames>) {
        self.set_live(frames);
    }

    pub fn current(&self) -> Present {
        self.inner
            .lock()
            .map(|inner| inner.clone())
            .unwrap_or(Present::Empty)
    }

    /// Current lens progress while a lens is active.
    pub fn lens_progress(&self) -> Option<f32> {
        self.inner
            .lock()
            .ok()
            .and_then(|inner| inner.lens_progress())
    }
}

impl Default for ViewState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(seq: u64, byte: u8) -> FrameSnapshot {
        FrameSnapshot {
            header: FrameHeader {
                seq,
                width: 1,
                height: 1,
                scale: 1.0,
                time_s: 0.0,
            },
            pixels: Arc::new(vec![byte; 4]),
        }
    }

    #[test]
    fn runtime_frames_keep_only_the_latest_and_wake_waiters() {
        let frames = Arc::new(RuntimeFrames::new());
        let waiter = Arc::clone(&frames);
        let handle = std::thread::spawn(move || waiter.wait_first(Duration::from_secs(2)));
        std::thread::sleep(Duration::from_millis(20));
        frames.publish(frame(1, 10));
        let first = handle.join().unwrap().expect("first frame delivered");
        assert_eq!(first.header.seq, 1);
        frames.publish(frame(2, 20));
        let latest = frames.latest().expect("latest frame");
        assert_eq!(latest.frame.header.seq, 2);
        assert_eq!(latest.serial, 2);
        assert_eq!(latest.frame.pixels[0], 20);
    }

    #[test]
    fn wait_first_times_out_without_a_frame() {
        let frames = RuntimeFrames::new();
        assert!(frames.wait_first(Duration::from_millis(30)).is_none());
    }

    #[test]
    fn view_state_switches_from_live_to_lens_to_new_live() {
        let view = ViewState::new();
        assert!(matches!(view.current(), Present::Empty));
        assert!(view.lens_progress().is_none());

        let old_frames = Arc::new(RuntimeFrames::new());
        view.set_live(Arc::clone(&old_frames));
        assert!(matches!(view.current(), Present::Live(_)));

        let token = view.start_lens(frame(1, 1), frame(2, 2));
        let lens = view.current();
        assert!(matches!(lens, Present::Lens { token: got, .. } if got == token));
        let progress = view.lens_progress().expect("lens progress");
        assert!((0.0..=1.0).contains(&progress));

        let new_frames = Arc::new(RuntimeFrames::new());
        view.finish_lens(Arc::clone(&new_frames));
        match view.current() {
            Present::Live(frames) => assert_eq!(frames.id(), new_frames.id()),
            _ => panic!("expected live presentation after lens"),
        }
        assert!(view.lens_progress().is_none());
    }

    #[test]
    fn lens_duration_is_the_app_update_sequence() {
        assert_eq!(SWAP_SECS, 1.7);
        assert_eq!(LENS_ORIGIN, [0.13, 0.86]);
        assert_eq!(LENS_SWAP_PROGRESS, 0.13);
    }
}
