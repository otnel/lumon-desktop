//! Child-process supervision for one versioned `lumon-runtime` generation.
//!
//! The runtime talks to the shell only through its inherited stdin/stdout pipes. A reader thread
//! turns stdout packets into latest-frame mailbox updates (`RuntimeFrames`) and JSON control
//! events (`RuntimeEvent`) for the host loop.

use std::io::{BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use lumon_protocol::{
    PROTOCOL_VERSION, Packet, RuntimeMessage, ShellMessage, read_packet, write_shell_message,
};

use crate::frames::{FrameSnapshot, RuntimeFrames};

/// JSON event delivered by a runtime reader thread.
pub struct RuntimeEvent {
    pub runtime_id: u64,
    pub message: RuntimeMessage,
}

/// A spawned runtime process and its handles.
pub struct RuntimeHandle {
    pub id: u64,
    pub label: String,
    child: Option<Child>,
    stdin: Arc<Mutex<Option<ChildStdin>>>,
    pub frames: Arc<RuntimeFrames>,
    reader: Option<JoinHandle<()>>,
}

impl RuntimeHandle {
    /// Spawns the runtime binary, starts its stdout reader and sends the hello handshake.
    pub fn spawn(label: &str, events: Sender<RuntimeEvent>) -> Result<Self, String> {
        Self::spawn_with_exe(label, events, None)
    }

    /// Spawns a specific staged runtime executable (or the default one when `exe` is `None`).
    pub fn spawn_with_exe(
        label: &str,
        events: Sender<RuntimeEvent>,
        exe: Option<PathBuf>,
    ) -> Result<Self, String> {
        let exe = match exe {
            Some(path) => path,
            None => runtime_exe()?,
        };
        let mut child = Command::new(&exe)
            .arg("--label")
            .arg(label)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| format!("no se pudo iniciar {}: {error}", exe.display()))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "el runtime no expone stdin".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "el runtime no expone stdout".to_string())?;
        let frames = Arc::new(RuntimeFrames::new());
        let id = frames.id();
        let stdin = Arc::new(Mutex::new(Some(stdin)));
        let reader_frames = Arc::clone(&frames);
        let reader = thread::Builder::new()
            .name(format!("lumon-runtime-reader-{id}"))
            .spawn(move || {
                let mut reader = BufReader::new(stdout);
                loop {
                    match read_packet(&mut reader) {
                        Ok(Some(Packet::Frame(frame))) => {
                            reader_frames.publish(FrameSnapshot {
                                header: frame.header,
                                pixels: Arc::new(frame.pixels),
                            });
                        }
                        Ok(Some(Packet::Json(bytes))) => {
                            match serde_json::from_slice::<RuntimeMessage>(&bytes) {
                                Ok(message) => {
                                    if events
                                        .send(RuntimeEvent {
                                            runtime_id: id,
                                            message,
                                        })
                                        .is_err()
                                    {
                                        break;
                                    }
                                }
                                Err(error) => {
                                    eprintln!(
                                        "[shell] runtime {id}: mensaje JSON inválido: {error}"
                                    );
                                }
                            }
                        }
                        Ok(None) => break,
                        Err(error) => {
                            eprintln!("[shell] runtime {id}: error de lectura: {error}");
                            break;
                        }
                    }
                }
                let _ = events.send(RuntimeEvent {
                    runtime_id: id,
                    message: RuntimeMessage::Error {
                        message: "el canal del runtime se cerró".to_string(),
                    },
                });
            })
            .map_err(|error| format!("no se pudo crear el hilo lector: {error}"))?;

        let handle = Self {
            id,
            label: label.to_string(),
            child: Some(child),
            stdin,
            frames,
            reader: Some(reader),
        };
        handle.send(&ShellMessage::Hello {
            protocol: PROTOCOL_VERSION,
        })?;
        Ok(handle)
    }

    /// Sends one framed message to the runtime's stdin.
    pub fn send(&self, message: &ShellMessage) -> Result<(), String> {
        let mut guard = self
            .stdin
            .lock()
            .map_err(|_| "stdin del runtime bloqueado".to_string())?;
        let stdin = guard
            .as_mut()
            .ok_or_else(|| "stdin del runtime ya está cerrado".to_string())?;
        write_shell_message(stdin, message).map_err(|error| error.to_string())?;
        let _ = stdin.flush();
        Ok(())
    }

    /// Gracefully retires the process on a background thread so the UI loop never blocks on it.
    pub fn retire(mut self) {
        let _ = self.send(&ShellMessage::Quit);
        if let Ok(mut guard) = self.stdin.lock() {
            guard.take();
        }
        let child = self.child.take();
        let reader = self.reader.take();
        let _ = thread::Builder::new()
            .name("lumon-runtime-reaper".to_string())
            .spawn(move || {
                if let Some(mut child) = child {
                    wait_or_kill(&mut child, Duration::from_millis(800));
                }
            });
        drop(reader);
    }

    /// Best-effort cleanup used when the shell exits abruptly.
    pub fn kill_now(&mut self) {
        if let Ok(mut guard) = self.stdin.lock() {
            guard.take();
        }
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        drop(self.reader.take());
    }
}

impl Drop for RuntimeHandle {
    fn drop(&mut self) {
        self.kill_now();
    }
}

fn wait_or_kill(child: &mut Child, grace: Duration) {
    let deadline = Instant::now() + grace;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return,
            Ok(None) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(20));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return;
            }
        }
    }
}

fn runtime_exe() -> Result<PathBuf, String> {
    if let Some(raw) = std::env::var_os("LUMON_RUNTIME_EXE") {
        let path = PathBuf::from(raw);
        if path.is_file() {
            return Ok(path);
        }
        return Err(format!(
            "LUMON_RUNTIME_EXE apunta a un archivo inexistente: {}",
            path.display()
        ));
    }
    let exe = std::env::current_exe()
        .map_err(|error| format!("no se pudo ubicar el ejecutable del shell: {error}"))?;
    let sibling = exe.with_file_name(if cfg!(windows) {
        "lumon-runtime.exe"
    } else {
        "lumon-runtime"
    });
    if sibling.is_file() {
        return Ok(sibling);
    }
    Err(format!(
        "no se encontró lumon-runtime junto al shell ({}); define LUMON_RUNTIME_EXE",
        sibling.display()
    ))
}
