//! Services and domain types. Apps (CLI, desktop) talk only to this crate.
//!
//!   ┌──────────── apps: cli, desktop ─────────────┐
//!   └──────────────────────┬──────────────────────┘
//!                          ▼
//!   Core ─► LibraryService · CatalogService · SearchService · PlaybackService
//!                          │
//!          ┌───────────────┼────────────────┐
//!          ▼               ▼                ▼
//!     spotify-api       engine            store
//!     (Web API)       (librespot)   (SQLite, Keychain)

mod catalog;
mod domain;
mod error;
mod library;
mod mapping;
mod playback;
mod search;

use std::{path::PathBuf, sync::Arc};

use engine::{Engine, EngineConfig};
use serde::Deserialize;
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
const CLIENT_ID_ENV: &str = "SPOTIFY_CLIENT_ID";

/// Must be registered as a Redirect URI in the Spotify developer dashboard.
pub const WEB_REDIRECT_URI: &str = "http://127.0.0.1:8888/callback";

const DEVICE_NAME: &str = "Spotify Player (Rust)";

/// What to start: library-only commands skip the librespot login and audio device.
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
}

#[derive(Deserialize)]
struct ConfigFile {
    client_id: String,
}

impl CoreConfig {
    /// Client ID from `$SPOTIFY_CLIENT_ID`, else `<data_dir>/config.json`: `{"client_id": "..."}`.
    pub fn load() -> Result<Self, CoreError> {
        let data_dir = dirs::data_dir()
            .ok_or_else(|| CoreError::Config("no data directory on this OS".into()))?
            .join(APP_DIR);
        std::fs::create_dir_all(&data_dir)?;

        if let Ok(client_id) = std::env::var(CLIENT_ID_ENV) {
            return Ok(Self {
                client_id,
                data_dir,
            });
        }

        let path = data_dir.join(CONFIG_FILE);
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Err(CoreError::Config(format!(
                "set ${CLIENT_ID_ENV} or create {} with {{\"client_id\": \"...\"}}",
                path.display()
            )));
        };

        let file: ConfigFile = serde_json::from_str(&text)?;
        Ok(Self {
            client_id: file.client_id,
            data_dir,
        })
    }
}

pub struct Core {
    library: LibraryService,
    catalog: CatalogService,
    search: SearchService,
    playback: Option<PlaybackService>,
}

impl Core {
    /// First run opens the browser for login (twice with `Features::Full`: Web API, then player).
    pub async fn start(config: CoreConfig, features: Features) -> Result<Self, CoreError> {
        let api = Arc::new(connect_web_api(&config.client_id).await?);
        let db = Arc::new(LibraryDb::open(&config.data_dir.join(LIBRARY_DB_FILE))?);

        let playback = match features {
            Features::LibraryOnly => None,
            Features::Full => {
                let engine = Engine::start(EngineConfig {
                    device_name: DEVICE_NAME.into(),
                    cache_dir: config.data_dir.clone(),
                })
                .await?;
                Some(PlaybackService::new(engine))
            }
        };

        Ok(Self {
            library: LibraryService::new(api.clone(), db.clone()),
            catalog: CatalogService::new(api.clone()),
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

/// Reuses the keychain refresh token when it still works, else logs in via browser.
async fn connect_web_api(client_id: &str) -> Result<WebApi, CoreError> {
    let secrets = Arc::new(Secrets::open()?);
    let auth = Authenticator::new(client_id, WEB_REDIRECT_URI)?;

    let stored = secrets.refresh_token()?;
    let token = match stored {
        Some(refresh) => match auth.refresh(&refresh).await {
            Ok(token) => token,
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
