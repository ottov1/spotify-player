//! Maps librespot's PlayerEvent stream to a smaller, librespot-free EngineEvent.

use librespot_metadata::audio::{AudioItem, UniqueFields};
use librespot_playback::player::{PlayerEvent, PlayerEventChannel};
use tokio::sync::broadcast;

use crate::volume_percent;

#[derive(Debug, Clone)]
pub struct TrackInfo {
    pub uri: String,
    pub name: String,
    pub artists: Vec<String>,
    pub album: String,
    pub cover_url: Option<String>,
    pub duration_ms: u32,
}

#[derive(Debug, Clone)]
pub enum EngineEvent {
    TrackChanged(TrackInfo),
    Loading,
    Playing {
        position_ms: u32,
    },
    Paused {
        position_ms: u32,
    },
    /// Periodic tick while playing, and after seeks.
    Position {
        position_ms: u32,
    },
    Stopped,
    Volume {
        percent: u8,
    },
    Unavailable {
        uri: String,
    },
}

/// Runs until the player shuts down and its channel closes.
pub(crate) fn forward(mut rx: PlayerEventChannel, tx: broadcast::Sender<EngineEvent>) {
    tokio::spawn(async move {
        while let Some(event) = rx.recv().await {
            let Some(mapped) = map(event) else { continue };

            // Err only means no subscribers yet: fine to drop.
            let _ = tx.send(mapped);
        }
    });
}

fn map(event: PlayerEvent) -> Option<EngineEvent> {
    let mapped = match event {
        PlayerEvent::TrackChanged { audio_item } => {
            EngineEvent::TrackChanged(track_info(&audio_item))
        }
        PlayerEvent::Loading { .. } => EngineEvent::Loading,
        PlayerEvent::Playing { position_ms, .. } => EngineEvent::Playing { position_ms },
        PlayerEvent::Paused { position_ms, .. } => EngineEvent::Paused { position_ms },
        PlayerEvent::PositionChanged { position_ms, .. }
        | PlayerEvent::PositionCorrection { position_ms, .. }
        | PlayerEvent::Seeked { position_ms, .. } => EngineEvent::Position { position_ms },
        PlayerEvent::Stopped { .. } => EngineEvent::Stopped,
        PlayerEvent::VolumeChanged { volume } => EngineEvent::Volume {
            percent: volume_percent(volume),
        },
        PlayerEvent::Unavailable { track_id, .. } => EngineEvent::Unavailable {
            uri: track_id.to_string(),
        },
        _ => return None,
    };
    Some(mapped)
}

fn track_info(item: &AudioItem) -> TrackInfo {
    let (artists, album) = match &item.unique_fields {
        UniqueFields::Track { artists, album, .. } => {
            let names = artists.0.iter().map(|a| a.name.clone()).collect();
            (names, album.clone())
        }
        UniqueFields::Episode { show_name, .. } => (vec![show_name.clone()], String::new()),
        UniqueFields::Local { artists, album, .. } => (
            artists.iter().cloned().collect(),
            album.clone().unwrap_or_default(),
        ),
    };

    // Largest cover: the UI scales down.
    let cover_url = item
        .covers
        .iter()
        .max_by_key(|c| c.width)
        .map(|c| c.url.clone());

    TrackInfo {
        uri: item.uri.clone(),
        name: item.name.clone(),
        artists,
        album,
        cover_url,
        duration_ms: item.duration_ms,
    }
}
