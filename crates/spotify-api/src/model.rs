//! Raw Web API JSON shapes. Only fields we use; `#[serde(default)]` where Spotify
//! has been removing fields (Feb 2026 dropped popularity, label, followers, ...).

use serde::Deserialize;

/// Offset paging: `{ items, total, next, offset }`.
#[derive(Debug, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    #[serde(default)]
    pub total: u32,
    pub next: Option<String>,
    #[serde(default)]
    pub offset: u32,
}

/// Cursor paging, used by `/me/following`: `{ items, next, cursors: { after } }`.
#[derive(Debug, Deserialize)]
pub struct CursorPage<T> {
    pub items: Vec<T>,
    pub next: Option<String>,
    pub cursors: Option<Cursors>,
}

#[derive(Debug, Deserialize)]
pub struct Cursors {
    pub after: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Image {
    pub url: String,
    pub width: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ArtistRef {
    pub id: String,
    pub name: String,
    pub uri: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub uri: String,
    #[serde(default)]
    pub images: Vec<Image>,
    #[serde(default)]
    pub genres: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SimpleAlbum {
    pub id: String,
    pub name: String,
    pub uri: String,
    #[serde(default)]
    pub album_type: String,
    #[serde(default)]
    pub artists: Vec<ArtistRef>,
    #[serde(default)]
    pub images: Vec<Image>,
    #[serde(default)]
    pub release_date: String,
    #[serde(default)]
    pub total_tracks: u32,
}

/// Full album: the simple fields plus the first page of tracks.
#[derive(Debug, Deserialize)]
pub struct Album {
    #[serde(flatten)]
    pub summary: SimpleAlbum,
    pub tracks: Page<SimpleTrack>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SimpleTrack {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub uri: String,
    #[serde(default)]
    pub duration_ms: u32,
    #[serde(default)]
    pub track_number: u32,
    #[serde(default)]
    pub disc_number: u32,
    #[serde(default)]
    pub artists: Vec<ArtistRef>,
}

/// Track with its album, as returned by search.
#[derive(Debug, Clone, Deserialize)]
pub struct Track {
    #[serde(flatten)]
    pub track: SimpleTrack,
    pub album: SimpleAlbum,
}

/// Item of `/me/albums`.
#[derive(Debug, Deserialize)]
pub struct SavedAlbum {
    pub added_at: String,
    pub album: SimpleAlbum,
}

/// `/me/following?type=artist` wraps the page: `{ "artists": { ... } }`.
#[derive(Debug, Deserialize)]
pub(crate) struct FollowedArtists {
    pub artists: CursorPage<Artist>,
}

#[derive(Debug, Deserialize)]
pub struct SearchResponse {
    pub albums: Option<Page<SimpleAlbum>>,
    pub artists: Option<Page<Artist>>,
    pub tracks: Option<Page<Track>>,
}

/// A Spotify Connect device, from `GET /me/player/devices`.
#[derive(Debug, Clone, Deserialize)]
pub struct Device {
    /// Null for some restricted devices.
    pub id: Option<String>,
    pub name: String,
    pub is_active: bool,
    /// Null for devices without volume control.
    #[serde(default)]
    pub volume_percent: Option<u8>,
}

#[derive(Debug, Deserialize)]
pub struct Devices {
    pub devices: Vec<Device>,
}

/// Item of `/me/player/recently-played`, e.g. `played_at: "2026-12-17T10:05:00.123Z"`.
#[derive(Debug, Deserialize)]
pub struct PlayHistory {
    pub track: Track,
    pub played_at: String,
}

/// `GET /me/player`: the current Connect session, on whichever device.
#[derive(Debug, Clone, Deserialize)]
pub struct Playback {
    pub device: Device,
    pub is_playing: bool,
    /// Position in the current item when the response was made.
    #[serde(default)]
    pub progress_ms: Option<u32>,
    #[serde(default)]
    pub item: Option<PlayingItem>,
}

/// What a session plays: a track, or something we don't model (podcast episode, ad).
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum PlayingItem {
    Track(Box<Track>),
    Other(serde_json::Value),
}

impl PlayingItem {
    pub fn track(&self) -> Option<&Track> {
        match self {
            Self::Track(t) => Some(t),
            Self::Other(_) => None,
        }
    }
}

/// `GET /me/player/queue`: up next, in play order (user queue first, then context).
#[derive(Debug, Deserialize)]
pub struct Queue {
    #[serde(default)]
    pub queue: Vec<PlayingItem>,
}
