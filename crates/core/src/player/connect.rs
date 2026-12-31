//! Remote control of whatever Spotify device is active (phone, speaker, desktop app).
//! The Web API pushes nothing, so state is polled:
//!
//!   poll loop ──GET /me/player (+ /queue on track change)──► watch<PlayerState>
//!   command ──PUT/POST /me/player/…──► optimistic state update ──► re-poll shortly
//!
//! Works anywhere the Web API does: no local audio, no Soloist key.

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use spotify_api::{ApiError, PlayingItem, WebApi};
use tokio::{
    sync::{Notify, watch},
    task::JoinHandle,
};

use super::Player;
use crate::{
    domain::{DeviceStatus, PlayStatus, PlayerState, QueueItem, QueueSource, now_ms},
    error::CoreError,
    mapping,
};

/// Position is extrapolated between polls, so these only bound how fast remote changes show.
const PLAYING_POLL: Duration = Duration::from_secs(2);
const IDLE_POLL: Duration = Duration::from_secs(5);

/// Queue changes elsewhere (e.g. added from a phone) show within this many polls.
const QUEUE_REFRESH_POLLS: u32 = 8;

/// Spotify applies commands asynchronously: re-read a moment after one.
const SETTLE_DELAY: Duration = Duration::from_millis(400);

/// Spotify answers 404 `NO_ACTIVE_DEVICE` when nothing is open to take the command.
const HTTP_NOT_FOUND: u16 = 404;

/// Position advance per ms: playing vs. paused.
const SPEED_PLAYING: f64 = 1.0;
const SPEED_PAUSED: f64 = 0.0;

pub(crate) struct ConnectPlayer {
    api: Arc<WebApi>,
    state: Arc<watch::Sender<PlayerState>>,
    /// Wakes the poll loop early after a command.
    poke: Arc<Notify>,
    poller: JoinHandle<()>,
}

impl ConnectPlayer {
    pub(crate) fn new(api: Arc<WebApi>) -> Self {
        let state = Arc::new(watch::Sender::new(PlayerState::default()));
        let poke = Arc::new(Notify::new());
        let poller = tokio::spawn(poll_loop(api.clone(), state.clone(), poke.clone()));

        Self {
            api,
            state,
            poke,
            poller,
        }
    }

    /// The active device (None lets Spotify pick it), else the first one available.
    async fn target_device(&self) -> Result<Option<String>, CoreError> {
        if self.state.borrow().device == DeviceStatus::Ready {
            return Ok(None);
        }

        let devices = self.api.devices().await?;
        let id = devices.into_iter().find_map(|d| d.id);
        id.map(Some).ok_or(CoreError::NoDevice)
    }

    /// Shows a command's effect now and re-polls to confirm it.
    fn optimistic(&self, change: impl FnOnce(&mut PlayerState)) {
        self.state.send_modify(change);
        self.poke.notify_one();
    }
}

impl Drop for ConnectPlayer {
    fn drop(&mut self) {
        self.poller.abort();
    }
}

#[async_trait]
impl Player for ConnectPlayer {
    fn state(&self) -> watch::Receiver<PlayerState> {
        self.state.subscribe()
    }

    async fn play(&self, context_uri: &str, track_uri: Option<&str>) -> Result<(), CoreError> {
        let device = self.target_device().await?;
        self.api
            .start_playback(device.as_deref(), context_uri, track_uri)
            .await
            .map_err(command_error)?;

        self.poke.notify_one();
        Ok(())
    }

    /// Remote control has no local player to move playback to.
    async fn play_here(&self) -> Result<(), CoreError> {
        Err(CoreError::PlaybackDisabled)
    }

    async fn resume(&self) -> Result<(), CoreError> {
        let device = self.target_device().await?;
        self.api
            .resume_playback(device.as_deref())
            .await
            .map_err(command_error)?;

        self.optimistic(|s| anchor(s, s.position_now(), PlayStatus::Playing));
        Ok(())
    }

    async fn pause(&self) -> Result<(), CoreError> {
        self.api.pause_playback(None).await.map_err(command_error)?;
        self.optimistic(|s| anchor(s, s.position_now(), PlayStatus::Paused));
        Ok(())
    }

    async fn next(&self) -> Result<(), CoreError> {
        self.api.skip_next(None).await.map_err(command_error)?;
        self.poke.notify_one();
        Ok(())
    }

    async fn prev(&self) -> Result<(), CoreError> {
        self.api.skip_previous(None).await.map_err(command_error)?;
        self.poke.notify_one();
        Ok(())
    }

    async fn seek(&self, position_ms: u32) -> Result<(), CoreError> {
        self.api
            .seek_to(position_ms, None)
            .await
            .map_err(command_error)?;

        self.optimistic(|s| anchor(s, position_ms, s.status));
        Ok(())
    }

    async fn set_volume(&self, percent: u8) -> Result<(), CoreError> {
        self.api
            .set_volume(percent, None)
            .await
            .map_err(command_error)?;

        self.optimistic(|s| s.volume = percent);
        Ok(())
    }

    /// Nothing local to stop: the remote device keeps playing.
    fn shutdown(&self) -> Result<(), CoreError> {
        Ok(())
    }
}

/// Polls until the player is dropped; faster while playing, immediately after a command.
async fn poll_loop(api: Arc<WebApi>, state: Arc<watch::Sender<PlayerState>>, poke: Arc<Notify>) {
    let mut last_track: Option<String> = None;
    let mut polls_since_queue = 0;

    loop {
        let queue_due = polls_since_queue >= QUEUE_REFRESH_POLLS;
        match refresh(&api, &state, &mut last_track, queue_due).await {
            Ok(Queue::Refreshed) => polls_since_queue = 0,
            Ok(Queue::Kept) => polls_since_queue += 1,
            Err(e) => {
                log::warn!("connect poll: {e}");
                state.send_modify(|s| s.error = Some(e.to_string()));
            }
        }

        let interval = match state.borrow().status {
            PlayStatus::Playing => PLAYING_POLL,
            _ => IDLE_POLL,
        };
        tokio::select! {
            _ = tokio::time::sleep(interval) => {}
            _ = poke.notified() => tokio::time::sleep(SETTLE_DELAY).await,
        }
    }
}

/// Whether a poll also re-read the queue.
enum Queue {
    Refreshed,
    Kept,
}

/// One poll: session state, plus the queue when the track changed or it's due.
async fn refresh(
    api: &WebApi,
    state: &watch::Sender<PlayerState>,
    last_track: &mut Option<String>,
    queue_due: bool,
) -> Result<Queue, CoreError> {
    let Some(playback) = api.playback().await? else {
        // Nothing open anywhere: the UI asks to start Spotify somewhere.
        *last_track = None;
        state.send_modify(|s| {
            s.device = DeviceStatus::Unpaired;
            s.device_name = None;
            s.track = None;
            s.queue.clear();
            anchor(s, 0, PlayStatus::Stopped);
        });
        return Ok(Queue::Kept);
    };

    let track = playback
        .item
        .as_ref()
        .and_then(PlayingItem::track)
        .map(mapping::now_playing);
    let uri = track.as_ref().map(|t| t.uri.clone());

    let queue = match queue_due || uri != *last_track {
        true => Some(fetch_queue(api).await?),
        false => None,
    };
    *last_track = uri;

    let status = match playback.is_playing {
        true => PlayStatus::Playing,
        false => PlayStatus::Paused,
    };
    let refreshed = match queue.is_some() {
        true => Queue::Refreshed,
        false => Queue::Kept,
    };

    state.send_modify(|s| {
        s.device = DeviceStatus::Ready;
        s.device_name = Some(playback.device.name.clone());
        s.volume = playback.device.volume_percent.unwrap_or(s.volume);
        s.track = track;
        s.error = None;
        anchor(s, playback.progress_ms.unwrap_or(0), status);
        if let Some(queue) = queue {
            s.queue = queue;
        }
    });
    Ok(refreshed)
}

/// Up next, as tracks only (episodes skipped). The API doesn't say why each is queued.
async fn fetch_queue(api: &WebApi) -> Result<Vec<QueueItem>, CoreError> {
    let queue = api.queue().await?;
    let items = queue
        .queue
        .iter()
        .filter_map(PlayingItem::track)
        .enumerate()
        .map(|(i, t)| QueueItem {
            // The same track can be queued twice: position keeps uids unique.
            uid: format!("{i}:{}", t.track.uri),
            source: QueueSource::Upcoming,
            track: mapping::now_playing(t),
        })
        .collect();
    Ok(items)
}

/// Re-anchors position at now; it advances only while playing.
fn anchor(state: &mut PlayerState, position_ms: u32, status: PlayStatus) {
    state.status = status;
    state.position_ms = position_ms;
    state.position_at_ms = now_ms();
    state.position_speed = match status {
        PlayStatus::Playing => SPEED_PLAYING,
        _ => SPEED_PAUSED,
    };
}

/// "Nothing open" deserves a clear message, not a raw 404.
fn command_error(e: ApiError) -> CoreError {
    match e {
        ApiError::Status {
            status: HTTP_NOT_FOUND,
            ..
        } => CoreError::NoDevice,
        other => other.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_freezes_position_unless_playing() {
        let mut state = PlayerState::default();

        anchor(&mut state, 30_000, PlayStatus::Paused);
        assert_eq!(state.position_speed, SPEED_PAUSED);
        assert_eq!(state.position_now(), 30_000);

        anchor(&mut state, 30_000, PlayStatus::Playing);
        assert_eq!(state.position_speed, SPEED_PLAYING);
    }

    #[test]
    fn missing_device_gets_a_clear_error() {
        let not_found = ApiError::Status {
            status: HTTP_NOT_FOUND,
            body: r#"{"error":{"reason":"NO_ACTIVE_DEVICE"}}"#.into(),
        };
        assert!(matches!(command_error(not_found), CoreError::NoDevice));

        let forbidden = ApiError::Status {
            status: 403,
            body: String::new(),
        };
        assert!(matches!(command_error(forbidden), CoreError::Api(_)));
    }
}
