//! Local performance readings for Rendimiento. Frame observations do not
//! request frames. A button starts one process query on a short-lived worker.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

const FRAME_LIMIT: usize = 120;

thread_local! {
    static FRAMES: RefCell<VecDeque<f64>> = RefCell::new(VecDeque::with_capacity(FRAME_LIMIT));
    static FPS_WINDOW: RefCell<FpsWindow> = RefCell::new(FpsWindow::default());
}

#[derive(Default)]
struct FpsWindow {
    window_start: Option<Instant>,
    frames: u32,
    last_frame: Option<Instant>,
    fps: Option<f64>,
}

/// Only include frames Rune actually drew. The elapsed times describe work on
/// the UI thread, excluding idle time, waiting for vsync and GPU execution.
pub fn record_frame(frame: &rune::FrameEncoded) {
    if frame.outcome() != rune::FrameOutcome::Drawn {
        return;
    }
    note_frame_for_fps();
    if let (Some(update), Some(encode)) = (frame.update_ms(), frame.encode_ms()) {
        FRAMES.with_borrow_mut(|frames| push_frame(frames, update + encode));
    }
}

fn note_frame_for_fps() {
    FPS_WINDOW.with_borrow_mut(|w| {
        let now = Instant::now();
        w.last_frame = Some(now);
        let start = *w.window_start.get_or_insert(now);
        w.frames = w.frames.saturating_add(1);
        let elapsed = now.duration_since(start).as_secs_f64();
        if elapsed >= 0.5 {
            if elapsed > 0.0 {
                w.fps = Some(f64::from(w.frames) / elapsed);
            }
            w.frames = 0;
            w.window_start = Some(now);
        }
    });
}

/// Measured drawn-frame rate over the last half-second window, or `None` while
/// idle/resting (no draw within the last 2 s) or headless.
pub fn live_fps() -> Option<f64> {
    FPS_WINDOW.with_borrow(|w| {
        let last = w.last_frame?;
        if last.elapsed() > Duration::from_secs(2) {
            None
        } else {
            w.fps
        }
    })
}

fn push_frame(frames: &mut VecDeque<f64>, ms: f64) {
    if !ms.is_finite() || ms < 0.0 {
        return;
    }
    if frames.len() == FRAME_LIMIT {
        frames.pop_front();
    }
    frames.push_back(ms);
}

fn frame_p95(frames: &VecDeque<f64>) -> Option<(f64, usize)> {
    if frames.is_empty() {
        return None;
    }
    let mut sorted: Vec<_> = frames.iter().copied().collect();
    sorted.sort_unstable_by(f64::total_cmp);
    let count = sorted.len();
    Some((sorted[(count * 95).div_ceil(100) - 1], count))
}

#[derive(Default)]
pub struct Usage {
    pub cpu: Option<f64>,
    pub gpu: Option<u64>,
    pub working_set_mib: Option<u64>,
}

#[derive(Default)]
pub struct Diagnostics {
    wake: Option<rune::Waker>,
    pending: Option<Receiver<Usage>>,
    pub usage: Option<Usage>,
    pub frame: Option<(f64, usize)>,
}

impl Diagnostics {
    pub fn connect(&mut self, wake: rune::Waker) {
        self.wake = Some(wake);
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub fn measure(&mut self) {
        if self.busy() {
            return;
        }
        self.frame = FRAMES.with_borrow(frame_p95);
        self.usage = None;
        let Some(wake) = self.wake.clone() else {
            self.usage = Some(Usage::default());
            return;
        };
        let (tx, rx) = mpsc::sync_channel(1);
        let worker = std::thread::Builder::new()
            .name("lumon-usage".into())
            .spawn(move || {
                if tx.send(process_usage()).is_ok() {
                    wake();
                }
            });
        if worker.is_ok() {
            self.pending = Some(rx);
        } else {
            self.usage = Some(Usage::default());
        }
    }
}

pub fn poll(state: &mut crate::State) -> bool {
    let diag = &mut state.diagnostics;
    let Some(rx) = diag.pending.as_ref() else {
        return false;
    };
    diag.usage = Some(match rx.try_recv() {
        Ok(usage) => usage,
        Err(TryRecvError::Empty) => return false,
        Err(TryRecvError::Disconnected) => Usage::default(),
    });
    diag.pending = None;
    true
}

#[cfg(not(windows))]
fn process_usage() -> Usage {
    Usage::default()
}

#[cfg(windows)]
fn process_usage() -> Usage {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Process {
        working_set: u64,
        percent_processor_time: u64,
    }

    #[derive(serde::Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Engine {
        utilization_percentage: u64,
    }

    let Ok(wmi) = wmi::WMIConnection::new() else {
        return Usage::default();
    };
    let pid = std::process::id();
    let process = wmi.raw_query::<Process>(format!(
        "SELECT WorkingSet, PercentProcessorTime FROM Win32_PerfFormattedData_PerfProc_Process WHERE IDProcess={pid}"
    )).ok().and_then(|rows| rows.into_iter().next());
    // The Windows process counter sums across logical processors. Normalize
    // to the CPU capacity available to this process.
    let cpu = process.as_ref().and_then(|p| {
        let threads = std::thread::available_parallelism().ok()?.get();
        Some((p.percent_processor_time as f64 / threads as f64).min(100.0))
    });
    // Each GPU engine has its own percentage. Adding engines could exceed
    // 100%. Match the exact PID prefix, including the literal underscores.
    let gpu = wmi.raw_query::<Engine>(format!(
        "SELECT UtilizationPercentage FROM Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine WHERE Name LIKE 'pid[_]{pid}[_]%'"
    )).ok().and_then(|rows| rows.into_iter().map(|row| row.utilization_percentage).max());
    Usage {
        cpu,
        gpu,
        working_set_mib: process.map(|p| p.working_set / (1024 * 1024)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_percentile_uses_recent_draws_and_rejects_invalid_measurements() {
        let mut frames = VecDeque::new();
        push_frame(&mut frames, f64::NAN);
        push_frame(&mut frames, -1.0);
        assert!(frame_p95(&frames).is_none());
        for ms in 1..=150 {
            push_frame(&mut frames, ms as f64);
        }
        assert_eq!(frame_p95(&frames), Some((144.0, 120)));
    }

    #[test]
    fn no_host_leaves_process_readings_unavailable() {
        let mut diagnostics = Diagnostics::default();
        diagnostics.measure();
        assert!(!diagnostics.busy());
        let usage = diagnostics.usage.unwrap();
        assert!(usage.cpu.is_none() && usage.gpu.is_none() && usage.working_set_mib.is_none());
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires a local Windows performance counter provider"]
    fn windows_process_counters_are_readable() {
        let readings = std::thread::spawn(process_usage).join().unwrap();
        assert!(readings.working_set_mib.is_some_and(|mib| mib > 0));
        assert!(readings.cpu.is_some_and(|value| (0.0..=100.0).contains(&value)));
        assert!(readings.gpu.is_none_or(|value| value <= 100));
    }
}
