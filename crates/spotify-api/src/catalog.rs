//! Public catalog: albums, artists, search. Batch endpoints (`/albums?ids=`) were
//! removed in Feb 2026, so everything is fetched one item at a time.

use crate::{
    client::WebApi,
    error::ApiError,
    model::{Album, Artist, Page, SearchResponse, SimpleAlbum, SimpleTrack},
};

const TRACKS_PAGE_SIZE: u32 = 50;

/// Artist albums caps `limit` at 10 (default 5); larger values get 400 "Invalid limit".
pub const ARTIST_ALBUMS_PAGE_SIZE: u32 = 10;

/// Search caps `limit` at 10 since Feb 2026.
pub const SEARCH_PAGE_SIZE: u32 = 10;

/// Search rejects `offset + limit > 1000`.
pub const SEARCH_MAX_RESULTS: u32 = 1000;

/// Albums and singles; skips "appears_on" compilations that clutter discographies.
const ARTIST_ALBUM_GROUPS: &str = "album,single";

const SEARCH_TYPES: &str = "album,artist,track";

impl WebApi {
    pub async fn album(&self, id: &str) -> Result<Album, ApiError> {
        self.get(&format!("/albums/{id}"), &[]).await
    }

    /// Tracks beyond the first page embedded in [`Album`].
    pub async fn album_tracks(&self, id: &str, offset: u32) -> Result<Page<SimpleTrack>, ApiError> {
        let query = [
            ("limit", TRACKS_PAGE_SIZE.to_string()),
            ("offset", offset.to_string()),
        ];
        self.get(&format!("/albums/{id}/tracks"), &query).await
    }

    pub async fn artist(&self, id: &str) -> Result<Artist, ApiError> {
        self.get(&format!("/artists/{id}"), &[]).await
    }

    pub async fn artist_albums(
        &self,
        id: &str,
        offset: u32,
    ) -> Result<Page<SimpleAlbum>, ApiError> {
        let query = [
            ("include_groups", ARTIST_ALBUM_GROUPS.to_string()),
            ("limit", ARTIST_ALBUMS_PAGE_SIZE.to_string()),
            ("offset", offset.to_string()),
        ];
        self.get(&format!("/artists/{id}/albums"), &query).await
    }

    /// One page of albums, artists and tracks. Supports filters: `artist:radiohead year:1997`.
    pub async fn search(&self, q: &str, offset: u32) -> Result<SearchResponse, ApiError> {
        let query = [
            ("q", q.to_string()),
            ("type", SEARCH_TYPES.to_string()),
            ("limit", SEARCH_PAGE_SIZE.to_string()),
            ("offset", offset.to_string()),
        ];
        self.get("/search", &query).await
    }
}
