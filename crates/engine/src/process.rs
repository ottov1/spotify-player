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
//! Process lookup and signals go through `sysinfo`, not `ps`/`kill`, to stay portable.

use std::{
    fs::File,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, Signal, System};
use tokio::process::{Child, Command};

use crate::EngineError;

/// Loopback only: the WebSocket API has no authentication.
const WS_BIND: &str = "127.0.0.1:0";

const WS_PORT_FILE: &str = "ws.port";
const WS_ADDR_FILE: &str = "ws.addr";
const PID_FILE: &str = "soloist.pid";
pub(crate) const LOG_FILE: &str = "soloist.log";

/// `process_group(0)`: a new group led by the child itself.
#[cfg(unix)]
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

    let mut command = Command::new(launch.binary);
    command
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
        .stderr(log);

    // Windows will need DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP here instead.
    #[cfg(unix)]
    command.process_group(OWN_PROCESS_GROUP);

    let mut child = command.spawn()?;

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
/// Falls back to a hard kill where there are no signals (Windows).
pub(crate) fn terminate(pid: u32) {
    let Some(system) = load_process(pid) else {
        return;
    };
    let Some(process) = system.process(Pid::from_u32(pid)) else {
        return;
    };

    let stopped = process
        .kill_with(Signal::Term)
        .unwrap_or_else(|| process.kill());
    if !stopped {
        log::warn!("could not stop soloist ({pid})");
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

/// Whether `pid` is a running `soloist` (pids get reused by unrelated processes).
fn is_soloist(pid: u32) -> bool {
    let Some(system) = load_process(pid) else {
        return false;
    };
    let Some(process) = system.process(Pid::from_u32(pid)) else {
        return false;
    };

    let name = process.name().to_string_lossy();
    name.trim_end_matches(EXE_SUFFIX) == crate::install::BINARY
}

/// Windows names executables `soloist.exe`.
const EXE_SUFFIX: &str = ".exe";

/// Snapshot of just one process: cheap, unlike a full process table refresh.
fn load_process(pid: u32) -> Option<System> {
    let mut system = System::new()
        .inspect_err(|e| log::warn!("process lookup unavailable: {e}"))
        .ok()?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[Pid::from_u32(pid)]),
        true,
        ProcessRefreshKind::nothing(),
    );
    Some(system)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_soloist_processes_match() {
        // The test runner is alive but not Soloist; a huge pid is not alive at all.
        assert!(!is_soloist(std::process::id()));
        assert!(!is_soloist(u32::MAX - 1));
    }
}
