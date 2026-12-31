//! Domain types shared with apps (CLI, desktop UI). No Spotify JSON or librespot types leak past here.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistRef {
    pub id: String,
    pub uri: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Album {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub artists: Vec<ArtistRef>,
    /// e.g. "1997". Spotify gives "1997", "1997-05" or "1997-05-21".
    pub year: String,
    pub image: Option<String>,
    pub total_tracks: u32,
    /// "album", "single" or "compilation".
    pub album_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artist {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub image: Option<String>,
    pub genres: Vec<String>,
}

/// Minimal album info carried by a track, enough to play it in its album context.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumRef {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub image: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub artists: Vec<ArtistRef>,
    pub duration_ms: u32,
    pub number: u32,
    pub disc: u32,
    pub album: AlbumRef,
}

#[derive(Debug, Clone, Serialize)]
pub struct AlbumDetail {
    pub album: Album,
    pub tracks: Vec<Track>,
    pub saved: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ArtistDetail {
    pub artist: Artist,
    pub albums: Vec<Album>,
    pub followed: bool,
}

/// Artist or album bio from Wikipedia (the Web API has none). `url` credits the source.
#[derive(Debug, Clone, Serialize)]
pub struct Bio {
    pub summary: String,
    pub url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Album,
    Artist,
}

/// A saved album or followed artist matching a search.
#[derive(Debug, Clone, Serialize)]
pub struct LibraryHit {
    pub kind: ItemKind,
    pub id: String,
    pub uri: String,
    pub name: String,
    pub subtitle: String,
    pub image: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchResults {
    /// Only on the first page: your library ranks above the catalog.
    pub library: Vec<LibraryHit>,
    pub artists: Vec<Artist>,
    pub albums: Vec<Album>,
    pub tracks: Vec<Track>,
    /// Catalog sections, closest match to the query first.
    pub sections: Vec<SearchSection>,
    /// Pass back as `offset` for "show more". `None` when exhausted.
    pub next_offset: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchSection {
    Tracks,
    Artists,
    Albums,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PlayStatus {
    #[default]
    Stopped,
    Loading,
    Playing,
    Paused,
}

/// Artist or album of the playing track. `id` is None when the player didn't say.
#[derive(Debug, Clone, Serialize)]
pub struct PlayingRef {
    pub id: Option<String>,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct NowPlaying {
    pub uri: String,
    pub name: String,
    pub artists: Vec<PlayingRef>,
    pub album: Option<PlayingRef>,
    pub image: Option<String>,
    pub duration_ms: u32,
}

/// Why a track is queued.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueSource {
    /// Rest of the playing album.
    Context,
    /// Added by the user.
    Queue,
    /// Spotify's picks after the album ends.
    Autoplay,
    /// Source not reported (the Web API queue mixes all three).
    Upcoming,
}

#[derive(Debug, Clone, Serialize)]
pub struct QueueItem {
    /// Unique per entry: the same track can be queued twice.
    pub uid: String,
    pub source: QueueSource,
    pub track: NowPlaying,
}

/// A finished track, e.g. `played_at: "2026-12-17T10:05:00.123Z"` (ISO-8601 UTC).
#[derive(Debug, Clone, Serialize)]
pub struct HistoryItem {
    pub played_at: String,
    pub track: NowPlaying,
}

/// Where audio plays.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlayerKind {
    /// Spotify Soloist on this computer.
    Soloist,
    /// Remote control of any Spotify device (phone, speaker, desktop app) via the Web API.
    Connect,
}

/// The playback device, as opposed to what it plays.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceStatus {
    #[default]
    Starting,
    /// Soloist: needs a one-time pick in a Spotify app's device list.
    /// Connect: no Spotify device is open anywhere.
    Unpaired,
    Ready,
    /// Player process ended; see `PlayerState::error`.
    Offline,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlayerState {
    pub device: DeviceStatus,
    /// Remote device being controlled, e.g. "Kitchen speaker". None for the local player.
    pub device_name: Option<String>,
    /// The local player isn't the active device, e.g. a phone took over. Always false for
    /// remote control, which has no local player.
    pub elsewhere: bool,
    /// The last session is still being pulled over after a start: commands aren't safe yet.
    pub restoring: bool,
    pub status: PlayStatus,
    pub track: Option<NowPlaying>,
    /// Position at `position_at_ms`. Stale on its own: use [`PlayerState::position_now`].
    pub position_ms: u32,
    /// Unix epoch ms when `position_ms` was measured, e.g. `1797501953312`.
    pub position_at_ms: u64,
    /// How fast position advances after that: 1.0 playing, 0.0 paused.
    pub position_speed: f64,
    /// 0–100.
    pub volume: u8,
    /// Upcoming tracks after the current one, in play order.
    pub queue: Vec<QueueItem>,
    /// Last player error, e.g. a rejected command.
    pub error: Option<String>,
}

/// Shown until the player reports its real volume.
const INITIAL_VOLUME: u8 = 100;

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            device: DeviceStatus::default(),
            device_name: None,
            elsewhere: false,
            restoring: false,
            status: PlayStatus::default(),
            track: None,
            position_ms: 0,
            position_at_ms: 0,
            position_speed: 0.0,
            volume: INITIAL_VOLUME,
            queue: Vec::new(),
            error: None,
        }
    }
}

impl PlayerState {
    /// Position extrapolated to now: `pos + (now - at) * speed`, capped at the track length.
    pub fn position_now(&self) -> u32 {
        let elapsed = now_ms().saturating_sub(self.position_at_ms) as f64;
        let position = self.position_ms + (elapsed * self.position_speed) as u32;

        match &self.track {
            Some(t) if t.duration_ms > 0 => position.min(t.duration_ms),
            _ => position,
        }
    }
}

/// Wall clock as Unix epoch ms, the same clock Soloist anchors positions to.
pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}
