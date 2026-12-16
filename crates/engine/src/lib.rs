//! Driver for audio playback: an embedded librespot Spotify Connect device.
//!
//!   Engine ──commands──► Spirc (Connect state machine: queue, autoplay)
//!                          │
//!                          ▼
//!                        Player ──► rodio/CoreAudio
//!                          │
//!   EngineEvent ◄──map──── PlayerEvent
//!
//! The device also shows up in other Spotify clients, so phone/desktop can control it too.

mod event;

use std::{path::PathBuf, time::Duration};

use librespot_connect::{ConnectConfig, LoadRequest, LoadRequestOptions, PlayingTrack, Spirc};
use librespot_core::{
    Session, SessionConfig, authentication::Credentials, cache::Cache, config::DeviceType,
};
use librespot_oauth::OAuthClientBuilder;
use librespot_playback::{
    audio_backend,
    config::{AudioFormat, Bitrate, PlayerConfig},
    mixer::{self, MixerConfig},
    player::Player,
};
use tokio::sync::broadcast;

pub use event::{EngineEvent, TrackInfo};

/// librespot's own login redirect, registered for its built-in client ID.
const SESSION_REDIRECT_URI: &str = "http://127.0.0.1:5588/login";

/// Streaming needs only this scope; library work goes through the Web API.
const SESSION_SCOPES: &[&str] = &["streaming"];

const LOGIN_DONE_PAGE: &str = "Player connected. You can close this tab.";

/// How often the player reports position while playing.
const POSITION_INTERVAL: Duration = Duration::from_secs(1);

/// Events buffered per subscriber before the slowest one starts losing them.
const EVENT_BUFFER: usize = 64;

const VOLUME_MAX: u32 = u16::MAX as u32;
const PERCENT_MAX: u32 = 100;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("librespot: {0}")]
    Librespot(#[from] librespot_core::Error),

    #[error("player login failed: {0}")]
    Login(String),

    #[error("no audio backend or mixer available")]
    NoAudio,
}

pub struct EngineConfig {
    /// Name shown in Spotify Connect device lists.
    pub device_name: String,
    /// Holds reusable session credentials and the audio file cache.
    pub cache_dir: PathBuf,
}

/// Where to start inside a context (album).
pub enum Start {
    First,
    Track(String),
}

pub struct Engine {
    spirc: Spirc,
    events: broadcast::Sender<EngineEvent>,
}

impl Engine {
    /// Logs in (cached credentials, else browser OAuth) and registers the Connect device.
    pub async fn start(config: EngineConfig) -> Result<Self, EngineError> {
        let session_config = SessionConfig {
            autoplay: Some(true),
            ..SessionConfig::default()
        };

        // Credentials + volume share a dir; audio files get their own.
        let state_dir = config.cache_dir.join("session");
        let audio_dir = config.cache_dir.join("audio");
        let cache = Cache::new(Some(&state_dir), Some(&state_dir), Some(&audio_dir), None)?;
        let credentials = match cache.credentials() {
            Some(c) => c,
            None => login(&session_config.client_id).await?,
        };

        let session = Session::new(session_config, Some(cache));
        let mixer_fn = mixer::find(None).ok_or(EngineError::NoAudio)?;
        let mixer = mixer_fn(MixerConfig::default())?;
        let sink = audio_backend::find(None).ok_or(EngineError::NoAudio)?;

        let player_config = PlayerConfig {
            bitrate: Bitrate::Bitrate320,
            position_update_interval: Some(POSITION_INTERVAL),
            ..PlayerConfig::default()
        };
        let player = Player::new(
            player_config,
            session.clone(),
            mixer.get_soft_volume(),
            move || sink(None, AudioFormat::default()),
        );

        let (events, _) = broadcast::channel(EVENT_BUFFER);
        event::forward(player.get_player_event_channel(), events.clone());

        let connect_config = ConnectConfig {
            name: config.device_name,
            device_type: DeviceType::Computer,
            ..ConnectConfig::default()
        };
        let (spirc, task) = Spirc::new(connect_config, session, credentials, player, mixer).await?;
        tokio::spawn(task);

        spirc.activate()?;
        Ok(Self { spirc, events })
    }

    pub fn subscribe(&self) -> broadcast::Receiver<EngineEvent> {
        self.events.subscribe()
    }

    /// Plays a context (album URI). When it ends, Spotify autoplay continues with similar tracks.
    pub fn load(&self, context_uri: &str, start: Start) -> Result<(), EngineError> {
        let playing_track = match start {
            Start::First => None,
            Start::Track(uri) => Some(PlayingTrack::Uri(uri)),
        };

        let options = LoadRequestOptions {
            start_playing: true,
            playing_track,
            ..LoadRequestOptions::default()
        };
        let request = LoadRequest::from_context_uri(context_uri.to_string(), options);
        Ok(self.spirc.load(request)?)
    }

    pub fn play(&self) -> Result<(), EngineError> {
        Ok(self.spirc.play()?)
    }

    pub fn pause(&self) -> Result<(), EngineError> {
        Ok(self.spirc.pause()?)
    }

    pub fn toggle(&self) -> Result<(), EngineError> {
        Ok(self.spirc.play_pause()?)
    }

    pub fn next(&self) -> Result<(), EngineError> {
        Ok(self.spirc.next()?)
    }

    pub fn prev(&self) -> Result<(), EngineError> {
        Ok(self.spirc.prev()?)
    }

    pub fn seek(&self, position_ms: u32) -> Result<(), EngineError> {
        Ok(self.spirc.set_position_ms(position_ms)?)
    }

    /// 0–100, mapped onto librespot's 0–65535.
    pub fn set_volume(&self, percent: u8) -> Result<(), EngineError> {
        let percent = u32::from(percent).min(PERCENT_MAX);
        let volume = (percent * VOLUME_MAX / PERCENT_MAX) as u16;
        Ok(self.spirc.set_volume(volume)?)
    }

    pub fn shutdown(&self) -> Result<(), EngineError> {
        Ok(self.spirc.shutdown()?)
    }
}

fn volume_percent(volume: u16) -> u8 {
    (u32::from(volume) * PERCENT_MAX / VOLUME_MAX) as u8
}

/// First run only: afterwards the session stores reusable credentials in the cache.
async fn login(client_id: &str) -> Result<Credentials, EngineError> {
    let client = OAuthClientBuilder::new(client_id, SESSION_REDIRECT_URI, SESSION_SCOPES.to_vec())
        .open_in_browser()
        .with_custom_message(LOGIN_DONE_PAGE)
        .build()
        .map_err(|e| EngineError::Login(e.to_string()))?;

    let token = client
        .get_access_token_async()
        .await
        .map_err(|e| EngineError::Login(e.to_string()))?;

    Ok(Credentials::with_access_token(token.access_token))
}
