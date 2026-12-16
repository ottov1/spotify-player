//! Playback: commands to the engine, and a live `PlayerState` folded from its events.
//!
//!   EngineEvent stream ──fold──► watch<PlayerState> ──► UI / CLI subscribers

use engine::{Engine, EngineEvent, Start};
use tokio::sync::{broadcast::error::RecvError, watch};

use crate::{
    domain::{NowPlaying, PlayStatus, PlayerState, Track},
    error::CoreError,
};

pub struct PlaybackService {
    engine: Engine,
    state: watch::Receiver<PlayerState>,
}

impl PlaybackService {
    pub(crate) fn new(engine: Engine) -> Self {
        let (tx, state) = watch::channel(PlayerState::default());
        track_state(engine.subscribe(), tx);
        Self { engine, state }
    }

    /// Latest state now, and `changed().await` for updates.
    pub fn state(&self) -> watch::Receiver<PlayerState> {
        self.state.clone()
    }

    pub fn play_album(&self, album_uri: &str) -> Result<(), CoreError> {
        Ok(self.engine.load(album_uri, Start::First)?)
    }

    /// Plays the track inside its album, so the album continues (then autoplay) afterwards.
    pub fn play_track(&self, track: &Track) -> Result<(), CoreError> {
        self.play_album_from(&track.album.uri, &track.uri)
    }

    pub fn play_album_from(&self, album_uri: &str, track_uri: &str) -> Result<(), CoreError> {
        Ok(self
            .engine
            .load(album_uri, Start::Track(track_uri.to_string()))?)
    }

    pub fn toggle(&self) -> Result<(), CoreError> {
        Ok(self.engine.toggle()?)
    }

    pub fn resume(&self) -> Result<(), CoreError> {
        Ok(self.engine.play()?)
    }

    pub fn pause(&self) -> Result<(), CoreError> {
        Ok(self.engine.pause()?)
    }

    pub fn next(&self) -> Result<(), CoreError> {
        Ok(self.engine.next()?)
    }

    pub fn prev(&self) -> Result<(), CoreError> {
        Ok(self.engine.prev()?)
    }

    pub fn seek(&self, position_ms: u32) -> Result<(), CoreError> {
        Ok(self.engine.seek(position_ms)?)
    }

    pub fn set_volume(&self, percent: u8) -> Result<(), CoreError> {
        Ok(self.engine.set_volume(percent)?)
    }

    pub fn shutdown(&self) -> Result<(), CoreError> {
        Ok(self.engine.shutdown()?)
    }
}

/// Folds engine events into the watched state until the engine goes away.
fn track_state(
    mut events: tokio::sync::broadcast::Receiver<EngineEvent>,
    tx: watch::Sender<PlayerState>,
) {
    tokio::spawn(async move {
        loop {
            let event = match events.recv().await {
                Ok(e) => e,
                // Missed a few events under load: the next ones resync the state.
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => break,
            };

            tx.send_modify(|state| apply(state, event));
        }
    });
}

fn apply(state: &mut PlayerState, event: EngineEvent) {
    match event {
        EngineEvent::TrackChanged(t) => {
            state.position_ms = 0;
            state.track = Some(NowPlaying {
                uri: t.uri,
                name: t.name,
                artists: t.artists,
                album: t.album,
                image: t.cover_url,
                duration_ms: t.duration_ms,
            });
        }
        EngineEvent::Loading => state.status = PlayStatus::Loading,
        EngineEvent::Playing { position_ms } => {
            state.status = PlayStatus::Playing;
            state.position_ms = position_ms;
        }
        EngineEvent::Paused { position_ms } => {
            state.status = PlayStatus::Paused;
            state.position_ms = position_ms;
        }
        EngineEvent::Position { position_ms } => state.position_ms = position_ms,
        EngineEvent::Stopped => {
            state.status = PlayStatus::Stopped;
            state.position_ms = 0;
        }
        EngineEvent::Volume { percent } => state.volume = percent,
        EngineEvent::Unavailable { uri } => log::warn!("track unavailable: {uri}"),
    }
}
