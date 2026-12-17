//! Runs the Soloist daemon and finds its WebSocket port.
//!
//!   running soloist (pid file + ws.port)? ──yes──► reuse it: playback continues across app restarts
//!        │ no
//!        ▼
//!   spawn soloist --ws 127.0.0.1:0 ──► writes <data>/ws.port ──► we connect
//!        │
//!        └─ stdout/stderr ──► <data>/soloist.log
//!
//! Soloist is detached from the app: its own process group (terminal Ctrl+C and
//! dev-server restarts don't reach it) and output to a file (no pipe to break).

use std::{
    fs::File,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use tokio::process::{Child, Command};

use crate::EngineError;

/// Loopback only: the WebSocket API has no authentication.
const WS_BIND: &str = "127.0.0.1:0";

const WS_PORT_FILE: &str = "ws.port";
const WS_ADDR_FILE: &str = "ws.addr";
const PID_FILE: &str = "soloist.pid";
pub(crate) const LOG_FILE: &str = "soloist.log";

/// `process_group(0)`: a new group led by the child itself.
const OWN_PROCESS_GROUP: i32 = 0;

const STARTUP_TIMEOUT: Duration = Duration::from_secs(10);
const POLL_INTERVAL: Duration = Duration::from_millis(100);
const STALE_EXIT_POLLS: u32 = 30;

pub(crate) struct Launch<'a> {
    pub binary: &'a Path,
    pub device_name: &'a str,
    pub data_dir: &'a Path,
    pub cache_dir: &'a Path,
    /// 0–100, e.g. the volume from the previous session.
    pub initial_volume: u8,
}

pub(crate) struct Spawned {
    pub child: Child,
    pub port: u16,
}

/// A Soloist left running by a previous app session: `(pid, ws port)`.
pub(crate) fn find_running(data_dir: &Path) -> Option<(u32, u16)> {
    let pid = read_number(&data_dir.join(PID_FILE))?;
    if !is_soloist(pid) {
        return None;
    }

    let port = read_number(&data_dir.join(WS_PORT_FILE))?;
    Some((pid, port))
}

/// Starts Soloist and waits until its WebSocket server is listening.
pub(crate) async fn spawn(launch: Launch<'_>) -> Result<Spawned, EngineError> {
    kill_stale(launch.data_dir).await;
    std::fs::create_dir_all(launch.data_dir)?;
    std::fs::create_dir_all(launch.cache_dir)?;

    // Leftovers from a crash would point at a dead port.
    for file in [WS_PORT_FILE, WS_ADDR_FILE] {
        let _ = std::fs::remove_file(launch.data_dir.join(file));
    }

    let log_path = launch.data_dir.join(LOG_FILE);
    let log = File::create(&log_path)?;

    let mut child = Command::new(launch.binary)
        .arg("--device-name")
        .arg(launch.device_name)
        .arg("--data-dir")
        .arg(launch.data_dir)
        .arg("--cache-dir")
        .arg(launch.cache_dir)
        .arg("--initial-volume")
        .arg(launch.initial_volume.to_string())
        .arg("--ws")
        .arg(WS_BIND)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .process_group(OWN_PROCESS_GROUP)
        .spawn()?;

    let port_file = launch.data_dir.join(WS_PORT_FILE);
    let polls = STARTUP_TIMEOUT.as_millis() / POLL_INTERVAL.as_millis();
    for _ in 0..polls {
        if let Some(status) = child.try_wait()? {
            return Err(EngineError::Exited {
                code: status.code(),
                output: last_log_line(launch.data_dir),
            });
        }

        if let Some(port) = read_number(&port_file) {
            return Ok(Spawned { child, port });
        }
        tokio::time::sleep(POLL_INTERVAL).await;
    }

    Err(EngineError::Startup(
        "Soloist did not open its WebSocket port".into(),
    ))
}

/// SIGTERM so Soloist shuts down cleanly and removes its port files.
pub(crate) fn terminate(pid: u32) {
    let result = std::process::Command::new("kill")
        .arg(pid.to_string())
        .status();
    if let Err(e) = result {
        log::warn!("could not stop soloist ({pid}): {e}");
    }
}

/// e.g. "Error: API key setup is incomplete…", for error messages.
pub(crate) fn last_log_line(data_dir: &Path) -> String {
    let text = std::fs::read_to_string(data_dir.join(LOG_FILE)).unwrap_or_default();
    text.lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default()
        .to_string()
}

/// Pid and port files hold a bare number, e.g. `60955`.
fn read_number<T: std::str::FromStr>(path: &PathBuf) -> Option<T> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// A Soloist we can't talk to still holds the data dir lock: stop it.
/// Only kills the pid if it is still a `soloist` process (pids get reused).
pub(crate) async fn kill_stale(data_dir: &Path) {
    let Some(pid) = read_number::<u32>(&data_dir.join(PID_FILE)) else {
        return;
    };

    if !is_soloist(pid) {
        return;
    }

    log::warn!("stopping stale soloist ({pid})");
    terminate(pid);
    for _ in 0..STALE_EXIT_POLLS {
        if !is_soloist(pid) {
            return;
        }
        tokio::time::sleep(POLL_INTERVAL).await;
    }
}

/// `ps -p 123 -o comm=` prints the executable path, e.g. `/…/bin/soloist`.
fn is_soloist(pid: u32) -> bool {
    let Ok(output) = std::process::Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "comm="])
        .output()
    else {
        return false;
    };

    String::from_utf8_lossy(&output.stdout)
        .trim()
        .ends_with(crate::install::BINARY)
}
