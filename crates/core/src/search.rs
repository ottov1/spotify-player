//! Search: local library hits (instant, FTS) merged above Spotify catalog results.

use std::sync::Arc;

use spotify_api::{SEARCH_MAX_RESULTS, SEARCH_PAGE_SIZE, WebApi};
use store::{CachedItem, LibraryDb};

use crate::{
    domain::{Album, Artist, ItemKind, LibraryHit, SearchResults},
    error::CoreError,
    mapping,
};

/// Library matches shown above catalog results.
const LIBRARY_HITS: u32 = 6;

pub struct SearchService {
    api: Arc<WebApi>,
    db: Arc<LibraryDb>,
}

impl SearchService {
    pub(crate) fn new(api: Arc<WebApi>, db: Arc<LibraryDb>) -> Self {
        Self { api, db }
    }

    /// `offset` 0 for a new query; then `next_offset` from the previous results.
    pub async fn search(&self, query: &str, offset: u32) -> Result<SearchResults, CoreError> {
        let query = query.trim();
        if query.is_empty() {
            return Ok(empty());
        }

        let library = match offset {
            0 => self.library_hits(query)?,
            _ => Vec::new(),
        };

        let resp = self.api.search(query, offset).await?;
        let albums = resp.albums.map(|p| p.items).unwrap_or_default();
        let artists = resp.artists.map(|p| p.items).unwrap_or_default();
        let tracks = resp.tracks.map(|p| p.items).unwrap_or_default();

        // A full page in any category means there may be more; the API stops at 1000.
        let next = offset + SEARCH_PAGE_SIZE;
        let page_full = [albums.len(), artists.len(), tracks.len()]
            .iter()
            .any(|&n| n as u32 == SEARCH_PAGE_SIZE);
        let next_offset =
            (page_full && next + SEARCH_PAGE_SIZE <= SEARCH_MAX_RESULTS).then_some(next);

        Ok(SearchResults {
            library,
            albums: albums.iter().map(mapping::album).collect(),
            artists: artists.iter().map(mapping::artist).collect(),
            tracks: tracks
                .iter()
                .map(|t| mapping::track(&t.track, &mapping::album_ref(&t.album)))
                .collect(),
            next_offset,
        })
    }

    fn library_hits(&self, query: &str) -> Result<Vec<LibraryHit>, CoreError> {
        self.db
            .search(query, LIBRARY_HITS)?
            .iter()
            .map(library_hit)
            .collect()
    }
}

fn library_hit(item: &CachedItem) -> Result<LibraryHit, CoreError> {
    let hit = match item.kind {
        store::ItemKind::Album => {
            let album: Album = serde_json::from_str(&item.data)?;
            LibraryHit {
                kind: ItemKind::Album,
                id: album.id,
                uri: album.uri,
                name: album.name,
                subtitle: item.subtitle.clone(),
                image: album.image,
            }
        }
        store::ItemKind::Artist => {
            let artist: Artist = serde_json::from_str(&item.data)?;
            LibraryHit {
                kind: ItemKind::Artist,
                id: artist.id,
                uri: artist.uri,
                name: artist.name,
                subtitle: item.subtitle.clone(),
                image: artist.image,
            }
        }
    };
    Ok(hit)
}

fn empty() -> SearchResults {
    SearchResults {
        library: Vec::new(),
        artists: Vec::new(),
        albums: Vec::new(),
        tracks: Vec::new(),
        next_offset: None,
    }
}
