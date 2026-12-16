//! Domain types shared with apps (CLI, desktop UI). No Spotify JSON or librespot types leak past here.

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
    /// Pass back as `offset` for "show more". `None` when exhausted.
    pub next_offset: Option<u32>,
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

#[derive(Debug, Clone, Serialize)]
pub struct NowPlaying {
    pub uri: String,
    pub name: String,
    pub artists: Vec<String>,
    pub album: String,
    pub image: Option<String>,
    pub duration_ms: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlayerState {
    pub status: PlayStatus,
    pub track: Option<NowPlaying>,
    pub position_ms: u32,
    /// 0–100.
    pub volume: u8,
}

/// librespot starts devices at half volume.
const INITIAL_VOLUME: u8 = 50;

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            status: PlayStatus::default(),
            track: None,
            position_ms: 0,
            volume: INITIAL_VOLUME,
        }
    }
}
