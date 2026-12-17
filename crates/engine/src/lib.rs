//! Driver for audio playback: Spotify Soloist, the official headless player, as a child process.
//!
//!   Engine ──spawn──► soloist (Spotify Connect device, CoreAudio output)
//!     │                  ▲
//!     └──WebSocket 127.0.0.1──┘  commands out, events in
//!
//! The device also shows up in other Spotify clients, so phone/desktop can control it too.
//! First use needs pairing: pick the device once in any Spotify app on the same network.
//! Soloist outlives app restarts; `shutdown` stops it (on quit).

mod event;
mod install;
mod process;
mod protocol;
mod volume;
mod ws;

use std::{path::PathBuf, sync::Mutex};

use tokio::sync::{broadcast, mpsc};

pub use event::{EngineEvent, EntityRef, QueueSource, QueuedTrack, Status, TrackInfo};

use protocol::Command;

/// Events buffered per subscriber before the slowest one starts losing them.
const EVENT_BUFFER: usize = 64;

/// Soloist's exit code for a build past its 90-day lifetime.
const EXIT_BUILD_EXPIRED: i32 = 10;

const PERCENT_MAX: u8 = 100;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("Soloist has no build for this OS/CPU")]
    Unsupported,

    #[error("Soloist download failed: {0}")]
    Download(#[from] reqwest::Error),

    #[error("Soloist install failed: {0}")]
    Install(String),

    #[error("no Soloist API key: add it in Settings")]
    NoApiKey,

    #[error("Soloist exited (code {code:?}): {output}")]
    Exited { code: Option<i32>, output: String },

    #[error("Soloist start failed: {0}")]
    Startup(String),

    #[error("Soloist connection: {0}")]
    Socket(#[from] tokio_tungstenite::tungstenite::Error),

    #[error("Soloist is not running")]
    Closed,

    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

pub struct EngineConfig {
    /// Name shown in Spotify Connect device lists.
    pub device_name: String,
    /// Holds the downloaded `soloist` binary.
    pub bin_dir: PathBuf,
    /// Soloist's own state: API key, paired session.
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
}

/// Whether Spotify ships a Soloist build for this OS/CPU (e.g. no Intel Mac build).
pub fn supported() -> bool {
    install::supported()
}

/// Downloaded binary and saved API key, without starting playback.
pub struct Installation {
    bin_dir: PathBuf,
    data_dir: PathBuf,
}

impl Installation {
    pub fn new(bin_dir: PathBuf, data_dir: PathBuf) -> Self {
        Self { bin_dir, data_dir }
    }

    pub fn has_api_key(&self) -> bool {
        install::has_api_key(&self.data_dir)
    }

    /// Downloads Soloist first if needed: saving goes through its own CLI.
    /// Stops a running Soloist, which holds the data dir lock (start it again afterwards).
    pub async fn save_api_key(&self, key: &str) -> Result<(), EngineError> {
        let binary = self.binary().await?;
        process::kill_stale(&self.data_dir).await;
        install::save_api_key(&binary, &self.data_dir, key).await
    }

    async fn binary(&self) -> Result<PathBuf, EngineError> {
        let binary = install::binary_path(&self.bin_dir);
        if binary.exists() {
            return Ok(binary);
        }
        install::install(&self.bin_dir).await
    }
}

/// How the player came up: decides whether the previous session needs restoring.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Startup {
    /// New Soloist process: nothing loaded yet.
    Fresh,
    /// Soloist from a previous app session, still playing whatever it was playing.
    Reattached,
}

pub struct Engine {
    commands: mpsc::UnboundedSender<Command>,
    events: broadcast::Sender<EngineEvent>,
    startup: Startup,
    /// Taken on shutdown, so stopping twice is a no-op.
    pid: Mutex<Option<u32>>,
}

impl Engine {
    /// Reattaches to a running Soloist, else installs (if missing) and starts one.
    /// Re-downloads once if the build expired.
    pub async fn start(config: EngineConfig) -> Result<Self, EngineError> {
        let installation = Installation::new(config.bin_dir.clone(), config.data_dir.clone());
        if !installation.has_api_key() {
            return Err(EngineError::NoApiKey);
        }

        let (events, _) = broadcast::channel(EVENT_BUFFER);

        if let Some((pid, port)) = process::find_running(&config.data_dir) {
            match ws::connect(port, events.clone(), config.data_dir.clone()).await {
                Ok(commands) => {
                    log::info!("reattached to running soloist ({pid})");
                    return Ok(Self::new(commands, events, Startup::Reattached, pid));
                }
                Err(e) => log::warn!("running soloist unreachable ({e}), restarting it"),
            }
        }

        let binary = installation.binary().await?;
        let spawned = match process::spawn(launch(&config, &binary)).await {
            Err(EngineError::Exited {
                code: Some(EXIT_BUILD_EXPIRED),
                ..
            }) => {
                log::info!("Soloist build expired, updating");
                let binary = install::install(&config.bin_dir).await?;
                process::spawn(launch(&config, &binary)).await?
            }
            other => other?,
        };

        let commands = ws::connect(spawned.port, events.clone(), config.data_dir.clone()).await?;
        let pid = spawned.child.id().unwrap_or_default();
        reap(spawned.child);
        Ok(Self::new(commands, events, Startup::Fresh, pid))
    }

    fn new(
        commands: mpsc::UnboundedSender<Command>,
        events: broadcast::Sender<EngineEvent>,
        startup: Startup,
        pid: u32,
    ) -> Self {
        Self {
            commands,
            events,
            startup,
            pid: Mutex::new(Some(pid)),
        }
    }

    pub fn startup(&self) -> Startup {
        self.startup
    }

    /// Subscribe, then call `request_state` so the first snapshot isn't missed.
    pub fn subscribe(&self) -> broadcast::Receiver<EngineEvent> {
        self.events.subscribe()
    }

    /// Asks for auth state; a playback snapshot follows automatically once logged in.
    pub fn request_state(&self) -> Result<(), EngineError> {
        self.send(Command::GetAuthState)
    }

    /// Starts a URI (album, track, playlist) from its beginning.
    pub fn play_uri(&self, uri: &str) -> Result<(), EngineError> {
        self.send(Command::Play {
            uri: Some(uri.to_string()),
        })
    }

    pub fn resume(&self) -> Result<(), EngineError> {
        self.send(Command::Play { uri: None })
    }

    pub fn pause(&self) -> Result<(), EngineError> {
        self.send(Command::Pause)
    }

    pub fn next(&self) -> Result<(), EngineError> {
        self.send(Command::SkipNext)
    }

    pub fn prev(&self) -> Result<(), EngineError> {
        self.send(Command::SkipPrev)
    }

    pub fn seek(&self, position_ms: u32) -> Result<(), EngineError> {
        self.send(Command::Seek { position_ms })
    }

    /// 0–100.
    pub fn set_volume(&self, percent: u8) -> Result<(), EngineError> {
        self.send(Command::SetVolume {
            volume: percent.min(PERCENT_MAX),
        })
    }

    pub fn shutdown(&self) -> Result<(), EngineError> {
        let Some(pid) = self.pid.lock().expect("not poisoned").take() else {
            return Ok(());
        };
        process::terminate(pid);
        Ok(())
    }

    fn send(&self, command: Command) -> Result<(), EngineError> {
        self.commands.send(command).map_err(|_| EngineError::Closed)
    }
}

fn launch<'a>(config: &'a EngineConfig, binary: &'a std::path::Path) -> process::Launch<'a> {
    process::Launch {
        binary,
        device_name: &config.device_name,
        data_dir: &config.data_dir,
        cache_dir: &config.cache_dir,
        initial_volume: volume::load(&config.data_dir),
    }
}

/// Waits on the child so it doesn't linger as a zombie. Exit is reported by the socket closing.
fn reap(mut child: tokio::process::Child) {
    tokio::spawn(async move {
        match child.wait().await {
            Ok(status) => log::info!("soloist exited: {status}"),
            Err(e) => log::warn!("waiting on soloist: {e}"),
        }
    });
}
