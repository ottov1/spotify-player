//! Maps Soloist events to a smaller, Soloist-free EngineEvent.

use crate::protocol::{Entity, Event, Position, QueueEntry};

pub use crate::protocol::{QueueSource, Status};

/// Cover sizes in order of preference: big enough for the UI, not huge.
const COVER_PREFERENCE: &[&str] = &["large", "xlarge", "default", "small"];

const VOLUME_MAX: f64 = 100.0;

/// A related artist or album. Soloist may omit the URI when unknown.
#[derive(Debug, Clone)]
pub struct EntityRef {
    pub name: String,
    pub uri: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TrackInfo {
    pub uri: String,
    pub name: String,
    pub artists: Vec<EntityRef>,
    pub album: Option<EntityRef>,
    pub cover_url: Option<String>,
    pub duration_ms: u32,
}

#[derive(Debug, Clone)]
pub struct QueuedTrack {
    /// Unique per entry: the same track can be queued twice.
    pub uid: String,
    pub source: QueueSource,
    pub track: TrackInfo,
}

#[derive(Debug, Clone)]
pub enum EngineEvent {
    /// `false` until the device is picked once in a Spotify app (pairing).
    Auth {
        logged_in: bool,
    },
    /// Whether Soloist is the active Connect device. `false` while e.g. a phone plays;
    /// track and status events then describe that session.
    Active {
        is_active: bool,
    },
    TrackChanged(TrackInfo),
    Status(Status),
    /// Position at a wall-clock instant; advances by `speed` per ms after it.
    Position {
        position_ms: u32,
        timestamp_ms: u64,
        speed: f64,
    },
    Volume {
        percent: u8,
    },
    /// Everything after the current track, in play order.
    Queue(Vec<QueuedTrack>),
    CommandFailed {
        message: String,
    },
    /// The Soloist process ended; playback is gone until restart.
    Exited {
        reason: String,
    },
}

/// One wire event can carry several changes (a full `playback_state` snapshot).
pub(crate) fn map(event: Event) -> Vec<EngineEvent> {
    match event {
        Event::AuthState {
            logged_in,
            is_active,
        } => {
            let mut events = vec![EngineEvent::Auth { logged_in }];
            events.extend(is_active.map(active_event));
            events
        }
        Event::DeviceChanged { is_active } => vec![active_event(is_active)],
        Event::PlaybackState {
            is_active,
            status,
            item,
            position,
            volume,
        } => {
            let mut events = snapshot(status, item, position, volume);
            events.extend(is_active.map(active_event));
            events
        }
        Event::TrackChanged { item } => track_info(&item)
            .map(EngineEvent::TrackChanged)
            .into_iter()
            .collect(),
        Event::QueueChanged { upcoming } => vec![EngineEvent::Queue(queue(&upcoming))],
        Event::PlaybackChanged { status } => vec![EngineEvent::Status(status)],
        Event::VolumeChanged { volume } => vec![volume_event(volume)],
        Event::PositionSync { position } => vec![position_event(&position)],
        Event::Error { message } => vec![EngineEvent::CommandFailed { message }],
        Event::CommandResult { command } => {
            log::debug!("soloist accepted {command}");
            vec![]
        }
        Event::Other => vec![],
    }
}

fn snapshot(
    status: Status,
    item: Option<Entity>,
    position: Option<Position>,
    volume: Option<f64>,
) -> Vec<EngineEvent> {
    let mut events = vec![EngineEvent::Status(status)];
    events.extend(
        item.as_ref()
            .and_then(track_info)
            .map(EngineEvent::TrackChanged),
    );
    events.extend(position.as_ref().map(position_event));
    events.extend(volume.map(volume_event));
    events
}

fn queue(entries: &[QueueEntry]) -> Vec<QueuedTrack> {
    entries
        .iter()
        .filter_map(|e| {
            let track = track_info(&e.item)?;
            let uid = match e.uid.is_empty() {
                true => track.uri.clone(),
                false => e.uid.clone(),
            };
            Some(QueuedTrack {
                uid,
                source: e.source,
                track,
            })
        })
        .collect()
}

/// None when nothing is loaded (empty URI).
fn track_info(item: &Entity) -> Option<TrackInfo> {
    if item.uri.is_empty() {
        return None;
    }

    let decorations = &item.decorations;
    let artists = decorations
        .creators
        .iter()
        .map(|c| entity_ref(&c.entity))
        .collect();
    let album = decorations.parent.as_ref().map(|p| entity_ref(&p.entity));
    let duration_ms = decorations
        .playback
        .as_ref()
        .map(|p| p.duration_ms as u32)
        .unwrap_or_default();

    Some(TrackInfo {
        uri: item.uri.clone(),
        name: item.name(),
        artists,
        album,
        cover_url: cover(item),
        duration_ms,
    })
}

fn entity_ref(entity: &Entity) -> EntityRef {
    let uri = (!entity.uri.is_empty()).then(|| entity.uri.clone());
    EntityRef {
        name: entity.name(),
        uri,
    }
}

fn cover(item: &Entity) -> Option<String> {
    let covers = &item.decorations.visual_identity.as_ref()?.cover;
    COVER_PREFERENCE
        .iter()
        .find_map(|size| covers.iter().find(|c| c.size == *size))
        .or(covers.first())
        .map(|c| c.url.clone())
}

fn active_event(is_active: bool) -> EngineEvent {
    EngineEvent::Active { is_active }
}

fn position_event(p: &Position) -> EngineEvent {
    EngineEvent::Position {
        position_ms: p.position_ms as u32,
        timestamp_ms: p.timestamp_ms as u64,
        speed: p.speed,
    }
}

fn volume_event(volume: f64) -> EngineEvent {
    EngineEvent::Volume {
        percent: volume.round().clamp(0.0, VOLUME_MAX) as u8,
    }
}
