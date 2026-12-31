//! Playback: commands and live state, whichever player is behind it.
//!
//!   apps ──► PlaybackService ──► dyn Player (Soloist or Connect) ──► watch<PlayerState>
//!
//! History comes from the Web API, so it covers every device.

use std::sync::Arc;

use spotify_api::WebApi;
use tokio::sync::watch;

use crate::{
    domain::{HistoryItem, PlayStatus, PlayerState, Track},
    error::CoreError,
    mapping,
    player::Player,
};

pub struct PlaybackService {
    player: Box<dyn Player>,
    api: Arc<WebApi>,
}

impl PlaybackService {
    pub(crate) fn new(player: Box<dyn Player>, api: Arc<WebApi>) -> Self {
        Self { player, api }
    }

    /// Latest state now, and `changed().await` for updates.
    pub fn state(&self) -> watch::Receiver<PlayerState> {
        self.player.state()
    }

    pub async fn play_album(&self, album_uri: &str) -> Result<(), CoreError> {
        self.player.play(album_uri, None).await
    }

    /// Plays the track inside its album, so the album continues (then autoplay) afterwards.
    pub async fn play_track(&self, track: &Track) -> Result<(), CoreError> {
        self.play_album_from(&track.album.uri, &track.uri).await
    }

    pub async fn play_album_from(&self, album_uri: &str, track_uri: &str) -> Result<(), CoreError> {
        self.player.play(album_uri, Some(track_uri)).await
    }

    /// Last 50 played tracks on any device, newest first.
    pub async fn history(&self) -> Result<Vec<HistoryItem>, CoreError> {
        let items = self.api.recently_played().await?;
        Ok(items.iter().map(mapping::history_item).collect())
    }

    pub async fn toggle(&self) -> Result<(), CoreError> {
        let playing = self.player.state().borrow().status == PlayStatus::Playing;
        match playing {
            true => self.pause().await,
            false => self.resume().await,
        }
    }

    /// Takes playback back from another device, e.g. a phone.
    pub async fn play_here(&self) -> Result<(), CoreError> {
        self.player.play_here().await
    }

    pub async fn resume(&self) -> Result<(), CoreError> {
        self.player.resume().await
    }

    pub async fn pause(&self) -> Result<(), CoreError> {
        self.player.pause().await
    }

    pub async fn next(&self) -> Result<(), CoreError> {
        self.player.next().await
    }

    pub async fn prev(&self) -> Result<(), CoreError> {
        self.player.prev().await
    }

    pub async fn seek(&self, position_ms: u32) -> Result<(), CoreError> {
        self.player.seek(position_ms).await
    }

    pub async fn set_volume(&self, percent: u8) -> Result<(), CoreError> {
        self.player.set_volume(percent).await
    }

    /// Stops the local player process, if any. Process exit skips destructors: call on quit.
    pub fn shutdown(&self) -> Result<(), CoreError> {
        self.player.shutdown()
    }
}
