//! Services and domain types. Apps (CLI, desktop) talk only to this crate.
//!
//!   ┌──────────── apps: cli, desktop ─────────────┐
//!   └──────────────────────┬──────────────────────┘
//!                          ▼
//!   Core ─► LibraryService · CatalogService · SearchService · PlaybackService ─► dyn Player
//!                          │                                        (Soloist | Connect)
//!          ┌───────────────┼────────────────┬──────────────┐
//!          ▼               ▼                ▼              ▼
//!     spotify-api       engine            store           wiki
//!     (Web API)       (Soloist)     (SQLite, token file)  (bios)

mod catalog;
mod domain;
mod error;
mod library;
mod mapping;
mod playback;
mod player;
mod search;

use std::{path::PathBuf, sync::Arc};

use engine::{Engine, EngineConfig, Installation};
use player::{ConnectPlayer, Player, SoloistPlayer};
use serde::{Deserialize, Serialize};
use spotify_api::{Authenticator, WebApi};
use store::{LibraryDb, Secrets};

pub use catalog::CatalogService;
pub use domain::*;
pub use error::CoreError;
pub use library::LibraryService;
pub use playback::PlaybackService;
pub use search::SearchService;

const APP_DIR: &str = "spotify-player";
const CONFIG_FILE: &str = "config.json";
const LIBRARY_DB_FILE: &str = "library.db";
const RESUME_POINT_FILE: &str = "resume_point.json";
const CLIENT_ID_ENV: &str = "SPOTIFY_CLIENT_ID";

/// Under the data dir: downloaded Soloist binary, and Soloist's own state (key, session).
const SOLOIST_BIN_DIR: &str = "bin";
const SOLOIST_DATA_DIR: &str = "soloist";

/// Must be registered as a Redirect URI in the Spotify developer dashboard.
pub const WEB_REDIRECT_URI: &str = "http://127.0.0.1:8888/callback";

/// Name of the local player in Spotify Connect device lists (what the user picks to pair).
pub const DEVICE_NAME: &str = "Spotify Player (Rust)";

/// What to start: library-only commands skip the player process.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Features {
    LibraryOnly,
    Full,
}

pub struct CoreConfig {
    /// From your app at developer.spotify.com/dashboard.
    pub client_id: String,
    /// e.g. `~/Library/Application Support/spotify-player`.
    pub data_dir: PathBuf,
    pub player: PlayerKind,
}

/// `config.json`, e.g. `{"client_id": "…", "player": "soloist"}`.
#[derive(Serialize, Deserialize)]
struct ConfigFile {
    client_id: String,
    /// Missing in files written before players were selectable.
    #[serde(default = "default_player")]
    player: PlayerKind,
}

/// Local audio where Soloist runs, else remote control.
fn default_player() -> PlayerKind {
    match engine::supported() {
        true => PlayerKind::Soloist,
        false => PlayerKind::Connect,
    }
}

/// Spotify client IDs are 32 hex chars, e.g. `0123456789abcdef0123456789abcdef`.
const CLIENT_ID_LEN: usize = 32;

impl CoreConfig {
    /// Client ID from `$SPOTIFY_CLIENT_ID`, else `<data_dir>/config.json`: `{"client_id": "..."}`.
    pub fn load() -> Result<Self, CoreError> {
        let data_dir = data_dir()?;
        let Some(client_id) = Self::client_id()? else {
            return Err(CoreError::Config(format!(
                "no Spotify client ID: set it in the desktop app, set ${CLIENT_ID_ENV}, or create {} with {{\"client_id\": \"...\"}}",
                data_dir.join(CONFIG_FILE).display()
            )));
        };

        Ok(Self {
            client_id,
            data_dir,
            player: Self::player()?,
        })
    }

    /// The configured client ID, if any. The env var wins over the file.
    pub fn client_id() -> Result<Option<String>, CoreError> {
        if let Ok(id) = std::env::var(CLIENT_ID_ENV) {
            return Ok(Some(id));
        }
        Ok(read_config()?.map(|file| file.client_id))
    }

    /// The selected player; the platform default until one is saved.
    pub fn player() -> Result<PlayerKind, CoreError> {
        Ok(read_config()?.map_or_else(default_player, |file| file.player))
    }

    /// Whether this machine can run the local player at all.
    pub fn soloist_supported() -> bool {
        engine::supported()
    }

    /// Validates and writes client ID and player to `config.json`. Takes effect on next `Core::start`.
    pub fn save(id: &str, player: PlayerKind) -> Result<(), CoreError> {
        // A saved file would be silently shadowed by the env var.
        if std::env::var(CLIENT_ID_ENV).is_ok() {
            return Err(CoreError::Config(format!(
                "${CLIENT_ID_ENV} is set and overrides this setting; unset it first"
            )));
        }

        let id = id.trim();
        if !is_client_id(id) {
            return Err(CoreError::Config(format!(
                "client ID must be {CLIENT_ID_LEN} hex characters"
            )));
        }

        if player == PlayerKind::Soloist && !engine::supported() {
            return Err(CoreError::Config(
                "Soloist has no build for this computer: use remote control".into(),
            ));
        }

        let file = ConfigFile {
            client_id: id.to_string(),
            player,
        };
        let path = data_dir()?.join(CONFIG_FILE);
        std::fs::write(path, serde_json::to_string_pretty(&file)?)?;
        Ok(())
    }
}

/// `config.json`, or None before the first save.
fn read_config() -> Result<Option<ConfigFile>, CoreError> {
    let path = data_dir()?.join(CONFIG_FILE);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(None);
    };
    Ok(Some(serde_json::from_str(&text)?))
}

/// e.g. `~/Library/Application Support/spotify-player`, created on first use.
fn data_dir() -> Result<PathBuf, CoreError> {
    let dir = dirs::data_dir()
        .ok_or_else(|| CoreError::Config("no data directory on this OS".into()))?
        .join(APP_DIR);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

impl CoreConfig {
    /// Whether the Soloist API key (from developer.spotify.com/dashboard/soloist) is saved.
    pub fn has_player_key() -> Result<bool, CoreError> {
        Ok(installation()?.has_api_key())
    }

    /// Saves the Soloist API key; downloads Soloist first if needed.
    pub async fn save_player_key(key: &str) -> Result<(), CoreError> {
        let key = key.trim();
        if key.is_empty() {
            return Err(CoreError::Config("Soloist API key is empty".into()));
        }
        Ok(installation()?.save_api_key(key).await?)
    }
}

fn installation() -> Result<Installation, CoreError> {
    let dir = data_dir()?;
    Ok(Installation::new(
        dir.join(SOLOIST_BIN_DIR),
        dir.join(SOLOIST_DATA_DIR),
    ))
}

/// e.g. `~/Library/Caches/spotify-player/soloist`: audio cache, safe to delete.
fn soloist_cache_dir(data_dir: &std::path::Path) -> PathBuf {
    dirs::cache_dir()
        .map(|d| d.join(APP_DIR))
        .unwrap_or_else(|| data_dir.to_path_buf())
        .join(SOLOIST_DATA_DIR)
}

fn is_client_id(id: &str) -> bool {
    id.len() == CLIENT_ID_LEN && id.chars().all(|c| c.is_ascii_hexdigit())
}

pub struct Core {
    library: LibraryService,
    catalog: CatalogService,
    search: SearchService,
    playback: Option<PlaybackService>,
}

impl Core {
    /// First run opens the browser for the Web API login. The player pairs via a Spotify app.
    pub async fn start(config: CoreConfig, features: Features) -> Result<Self, CoreError> {
        let api = Arc::new(connect_web_api(&config.client_id).await?);
        let db = Arc::new(LibraryDb::open(&config.data_dir.join(LIBRARY_DB_FILE))?);

        let playback = match features {
            Features::LibraryOnly => None,
            Features::Full => {
                let player = start_player(&config, api.clone()).await?;
                Some(PlaybackService::new(player, api.clone()))
            }
        };

        Ok(Self {
            library: LibraryService::new(api.clone(), db.clone()),
            catalog: CatalogService::new(api.clone(), wiki::Wiki::new()?),
            search: SearchService::new(api, db),
            playback,
        })
    }

    pub fn library(&self) -> &LibraryService {
        &self.library
    }

    pub fn catalog(&self) -> &CatalogService {
        &self.catalog
    }

    pub fn search(&self) -> &SearchService {
        &self.search
    }

    pub fn playback(&self) -> Result<&PlaybackService, CoreError> {
        self.playback.as_ref().ok_or(CoreError::PlaybackDisabled)
    }
}

/// The configured player: spawns (or reattaches to) Soloist, or starts polling for Connect.
async fn start_player(config: &CoreConfig, api: Arc<WebApi>) -> Result<Box<dyn Player>, CoreError> {
    if config.player == PlayerKind::Connect {
        return Ok(Box::new(ConnectPlayer::new(api)));
    }

    let engine = Engine::start(EngineConfig {
        device_name: DEVICE_NAME.into(),
        bin_dir: config.data_dir.join(SOLOIST_BIN_DIR),
        data_dir: config.data_dir.join(SOLOIST_DATA_DIR),
        cache_dir: soloist_cache_dir(&config.data_dir),
    })
    .await?;
    Ok(Box::new(SoloistPlayer::new(
        engine,
        api,
        DEVICE_NAME.into(),
        config.data_dir.join(RESUME_POINT_FILE),
    )?))
}

/// Reuses the stored refresh token when it still works, else logs in via browser.
async fn connect_web_api(client_id: &str) -> Result<WebApi, CoreError> {
    let secrets = Arc::new(Secrets::open(&data_dir()?)?);
    let auth = Authenticator::new(client_id, WEB_REDIRECT_URI)?;

    let stored = secrets.refresh_token()?;
    let token = match stored {
        Some(refresh) => match auth.refresh(&refresh).await {
            Ok(token) if token.has_all_scopes() => token,
            Ok(_) => {
                log::info!("stored login lacks new scopes, logging in again");
                auth.login().await?
            }
            Err(e) => {
                log::warn!("stored login rejected ({e}), logging in again");
                auth.login().await?
            }
        },
        None => auth.login().await?,
    };
    secrets.set_refresh_token(token.refresh_token())?;

    // Spotify rotates refresh tokens: persist each new one.
    let on_token = Box::new(move |refresh: &str| {
        if let Err(e) = secrets.set_refresh_token(refresh) {
            log::warn!("could not save refresh token: {e}");
        }
    });

    Ok(WebApi::new(auth, token, on_token))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_client_id() {
        assert!(is_client_id("0123456789abcdefABCDEF0123456789"));
        assert!(!is_client_id("0123456789abcdef"));
        assert!(!is_client_id("0123456789abcdef0123456789abcdeg"));
    }
}
