//! Where audio comes from, behind one interface.
//!
//!   PlaybackService ──► dyn Player
//!                        ├─ SoloistPlayer  local Soloist daemon (engine crate)
//!                        └─ ConnectPlayer  remote control of any Spotify device (Web API)
//!
//! Each player owns its `PlayerState`: Soloist folds pushed events, Connect polls.

mod connect;
mod resume_point;
mod soloist;

use async_trait::async_trait;
use tokio::sync::watch;

use crate::{domain::PlayerState, error::CoreError};

pub(crate) use connect::ConnectPlayer;
pub(crate) use soloist::SoloistPlayer;

#[async_trait]
pub(crate) trait Player: Send + Sync {
    /// Latest state now, and `changed().await` for updates.
    fn state(&self) -> watch::Receiver<PlayerState>;

    /// Plays a context (album) from its start, or from `track_uri` inside it.
    async fn play(&self, context_uri: &str, track_uri: Option<&str>) -> Result<(), CoreError>;

    /// Moves the session (track, position, queue) from another device to the local player.
    async fn play_here(&self) -> Result<(), CoreError>;

    async fn resume(&self) -> Result<(), CoreError>;

    async fn pause(&self) -> Result<(), CoreError>;

    async fn next(&self) -> Result<(), CoreError>;

    async fn prev(&self) -> Result<(), CoreError>;

    async fn seek(&self, position_ms: u32) -> Result<(), CoreError>;

    /// 0–100.
    async fn set_volume(&self, percent: u8) -> Result<(), CoreError>;

    /// Stops what this app started (the Soloist process). Remote devices keep playing.
    fn shutdown(&self) -> Result<(), CoreError>;
}
