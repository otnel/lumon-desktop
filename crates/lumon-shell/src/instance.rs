//! Single-instance lock and lightweight request mailbox for the persistent
//! shell. The first shell process holds an exclusive lock file; later launches
//! (including `pymeshub://` deep links) drop their arguments in the pending
//! folder and exit. The primary polls the folder and forwards links to the
//! active runtime, focusing the existing window.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct InstanceGuard {
    _lock: File,
    pending: PathBuf,
}

impl InstanceGuard {
    /// Returns `Some` for the primary process, or forwards `args` to the
    /// running shell and returns `None` when another instance is active.
    pub fn acquire_or_forward(args: &[String]) -> Option<Self> {
        let root = install_root();
        let lock_path = root.join("shell-instance.lock");
        let pending = root.join("shell-pending");
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(false);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(0);
        }
        match options.open(&lock_path) {
            Ok(mut file) => {
                let _ = file.set_len(0);
                let _ = write!(file, "{}", std::process::id());
                let _ = file.flush();
                let _ = fs::create_dir_all(&pending);
                clear_pending(&pending);
                Some(Self {
                    _lock: file,
                    pending,
                })
            }
            Err(_) => {
                write_request(&pending, args);
                None
            }
        }
    }

    /// Drains queued launches (empty argument list means "bring the window
    /// forward").
    pub fn take_requests(&self) -> Vec<Vec<String>> {
        let Ok(entries) = fs::read_dir(&self.pending) else {
            return Vec::new();
        };
        let mut names: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        names.sort();
        let mut requests = Vec::new();
        for path in names {
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if !name.starts_with("req-") {
                continue;
            }
            let args = fs::read_to_string(&path)
                .map(|text| {
                    text.lines()
                        .filter(|line| !line.is_empty())
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let _ = fs::remove_file(&path);
            requests.push(args);
        }
        requests
    }
}

fn install_root() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| std::env::temp_dir().join("lumon"))
}

fn write_request(pending: &Path, args: &[String]) {
    if fs::create_dir_all(pending).is_err() {
        return;
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let name = format!("req-{:020}-{}", nanos, std::process::id());
    let temp = pending.join(format!(".tmp-{name}"));
    let target = pending.join(name);
    let mut body = String::new();
    for arg in args {
        if !arg.contains(['\r', '\n']) {
            body.push_str(arg);
            body.push('\n');
        }
    }
    if fs::write(&temp, body).is_ok() {
        let _ = fs::rename(&temp, &target);
    }
}

fn clear_pending(pending: &Path) {
    if let Ok(entries) = fs::read_dir(pending) {
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_file()) {
                let _ = fs::remove_file(&path);
            }
        }
    }
}
