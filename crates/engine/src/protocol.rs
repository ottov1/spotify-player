//! Soloist WebSocket wire format: JSON text frames.
//!
//!   client → `{"type":"command","command":"seek","position_ms":30000}`
//!   server → `{"type":"position_sync","position":{"position_ms":45000,"timestamp_ms":…,"speed":1.0}}`
//!
//! Spec: developer.spotify.com/documentation/soloist/reference/websocket-api

use serde::{Deserialize, Serialize};

const COMMAND_TYPE: &str = "command";

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub(crate) enum Command {
    /// Resumes, or starts a URI when given.
    Play {
        #[serde(skip_serializing_if = "Option::is_none")]
        uri: Option<String>,
    },
    Pause,
    SkipNext,
    SkipPrev,
    Seek {
        position_ms: u32,
    },
    SetVolume {
        volume: u8,
    },
    GetAuthState,
    /// Needs login; answered with a `playback_state` event.
    GetState,
    /// Answered with `queue_changed`. Limit 0 means every entry.
    GetQueue {
        limit: u32,
    },
}

#[derive(Serialize)]
struct Envelope<'a> {
    r#type: &'static str,
    #[serde(flatten)]
    command: &'a Command,
}

impl Command {
    pub(crate) fn to_json(&self) -> String {
        let envelope = Envelope {
            r#type: COMMAND_TYPE,
            command: self,
        };
        serde_json::to_string(&envelope).expect("commands always serialize")
    }
}

/// Numbers are JSON numbers without a declared integer type, so they parse as f64.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Event {
    AuthState {
        logged_in: bool,
        is_active: Option<bool>,
    },
    /// Soloist gained or lost playback, e.g. a phone took over.
    DeviceChanged {
        is_active: bool,
    },
    PlaybackState {
        is_active: Option<bool>,
        status: Status,
        item: Option<Entity>,
        position: Option<Position>,
        volume: Option<f64>,
    },
    TrackChanged {
        item: Entity,
    },
    PlaybackChanged {
        status: Status,
    },
    VolumeChanged {
        volume: f64,
    },
    PositionSync {
        position: Position,
    },
    CommandResult {
        command: String,
    },
    Error {
        message: String,
    },
    QueueChanged {
        #[serde(default)]
        upcoming: Vec<QueueEntry>,
    },
    /// context_changed, options_changed: unused for now.
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Idle,
    Playing,
    Paused,
    Buffering,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Deserialize)]
pub(crate) struct QueueEntry {
    /// Stable entry id when available, else the item URI.
    #[serde(default)]
    pub uid: String,
    pub source: QueueSource,
    pub item: Entity,
}

/// Why an entry is queued.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum QueueSource {
    /// Rest of the playing album/playlist.
    Context,
    /// Added by the user.
    Queue,
    /// Spotify's picks after the context ends.
    Autoplay,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Position {
    pub position_ms: f64,
    /// Server wall clock, Unix epoch ms.
    pub timestamp_ms: f64,
    /// 0.0 while paused.
    pub speed: f64,
}

/// Common envelope for tracks, albums, artists. Every decoration is optional.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct Entity {
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub decorations: Decorations,
}

#[derive(Debug, Default, Deserialize)]
pub(crate) struct Decorations {
    pub identity: Option<Identity>,
    pub visual_identity: Option<VisualIdentity>,
    /// Album of a track.
    pub parent: Option<Box<Related>>,
    #[serde(default)]
    pub creators: Vec<Related>,
    pub playback: Option<PlaybackInfo>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Identity {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct VisualIdentity {
    #[serde(default)]
    pub cover: Vec<Cover>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Cover {
    pub url: String,
    /// small, default, large, xlarge.
    #[serde(default)]
    pub size: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Related {
    pub entity: Entity,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PlaybackInfo {
    pub duration_ms: f64,
}

impl Entity {
    pub(crate) fn name(&self) -> String {
        self.decorations
            .identity
            .as_ref()
            .map(|i| i.name.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_commands() {
        let seek = Command::Seek { position_ms: 30000 };
        assert_eq!(
            seek.to_json(),
            r#"{"type":"command","command":"seek","position_ms":30000}"#
        );

        let resume = Command::Play { uri: None };
        assert_eq!(resume.to_json(), r#"{"type":"command","command":"play"}"#);
    }

    #[test]
    fn parses_events() {
        let json =
            r#"{"type":"auth_state","logged_in":false,"is_active":false,"device_name":"Test"}"#;
        let event: Event = serde_json::from_str(json).unwrap();
        assert!(matches!(
            event,
            Event::AuthState {
                logged_in: false,
                is_active: Some(false)
            }
        ));

        let json = r#"{"type":"device_changed","is_active":true,"device_name":"Test"}"#;
        let event: Event = serde_json::from_str(json).unwrap();
        assert!(matches!(event, Event::DeviceChanged { is_active: true }));

        let json = r#"{"type":"track_changed","item":{"uri":"spotify:track:1","entity_type":"track",
            "decorations":{"identity":{"name":"Song"},"creators":[{"entity":{"decorations":{"identity":{"name":"Band"}}}}],
            "playback":{"duration_ms":210000,"content_ratings":[]}}}}"#;
        let Event::TrackChanged { item } = serde_json::from_str(json).unwrap() else {
            panic!("expected track_changed");
        };
        assert_eq!(item.name(), "Song");
        assert_eq!(item.decorations.creators[0].entity.name(), "Band");

        let json = r#"{"type":"queue_changed","previous":[],"upcoming":[
            {"uid":"u1","source":"autoplay","item":{"uri":"spotify:track:2","entity_type":"track","decorations":{}}}]}"#;
        let Event::QueueChanged { upcoming } = serde_json::from_str(json).unwrap() else {
            panic!("expected queue_changed");
        };
        assert_eq!(upcoming[0].source, QueueSource::Autoplay);

        let json = r#"{"type":"options_changed","options":{}}"#;
        let event: Event = serde_json::from_str(json).unwrap();
        assert!(matches!(event, Event::Other));
    }
}
