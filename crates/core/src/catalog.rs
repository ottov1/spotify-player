//! Album and artist pages: full track lists, discographies, saved/followed state, bios.

use std::{
    collections::HashMap,
    future::Future,
    sync::{Arc, Mutex},
};

use spotify_api::{ARTIST_ALBUMS_PAGE_SIZE, WebApi};
use tokio::task::JoinSet;
use wiki::{Summary, Wiki, WikiError};

use crate::{
    domain::{AlbumDetail, ArtistDetail, Bio},
    error::CoreError,
    mapping,
};

/// Discography cap: 20 pages of 10 covers nearly every artist without hammering the API.
const MAX_ARTIST_ALBUMS: u32 = 200;

pub struct CatalogService {
    api: Arc<WebApi>,
    wiki: Wiki,
    /// Bios by Spotify URI, misses included: they rarely change, and back-navigation is common.
    bios: Mutex<HashMap<String, Option<Bio>>>,
}

impl CatalogService {
    pub(crate) fn new(api: Arc<WebApi>, wiki: Wiki) -> Self {
        Self {
            api,
            wiki,
            bios: Mutex::default(),
        }
    }

    /// Wikipedia lead paragraph, matched on the Spotify id. `None` if there's no article.
    pub async fn artist_bio(&self, id: &str) -> Result<Option<Bio>, CoreError> {
        let key = format!("spotify:artist:{id}");
        self.cached_bio(key, self.wiki.artist_summary(id)).await
    }

    /// Album article: by Spotify id, else by `name` among the works of `artist_id`.
    pub async fn album_bio(
        &self,
        id: &str,
        name: &str,
        artist_id: Option<&str>,
    ) -> Result<Option<Bio>, CoreError> {
        let key = format!("spotify:album:{id}");
        let lookup = self.wiki.album_summary(id, name, artist_id);
        self.cached_bio(key, lookup).await
    }

    /// Runs `lookup` once per `key`; later calls answer from the cache.
    async fn cached_bio(
        &self,
        key: String,
        lookup: impl Future<Output = Result<Option<Summary>, WikiError>>,
    ) -> Result<Option<Bio>, CoreError> {
        if let Some(cached) = self.bios.lock().expect("bio cache poisoned").get(&key) {
            return Ok(cached.clone());
        }

        let bio = lookup.await?.map(|s| Bio {
            summary: s.extract,
            url: s.url,
        });
        self.bios
            .lock()
            .expect("bio cache poisoned")
            .insert(key, bio.clone());
        Ok(bio)
    }

    /// Album with every track (pages beyond the first 50 fetched as needed).
    pub async fn album(&self, id: &str) -> Result<AlbumDetail, CoreError> {
        let raw = self.api.album(id).await?;
        let album_ref = mapping::album_ref(&raw.summary);
        let mut tracks: Vec<_> = raw
            .tracks
            .items
            .iter()
            .map(|t| mapping::track(t, &album_ref))
            .collect();

        let mut next = raw.tracks.next;
        while next.is_some() {
            let page = self.api.album_tracks(id, tracks.len() as u32).await?;
            if page.items.is_empty() {
                break;
            }

            tracks.extend(page.items.iter().map(|t| mapping::track(t, &album_ref)));
            next = page.next;
        }

        let album = mapping::album(&raw.summary);
        let saved = self.is_saved(&album.uri).await?;
        Ok(AlbumDetail {
            album,
            tracks,
            saved,
        })
    }

    /// Artist with albums and singles, newest first as Spotify orders them.
    pub async fn artist(&self, id: &str) -> Result<ArtistDetail, CoreError> {
        let artist = mapping::artist(&self.api.artist(id).await?);

        // First page tells the total; the rest (10 per page) load in parallel.
        let first = self.api.artist_albums(id, 0).await?;
        let total = first.total.min(MAX_ARTIST_ALBUMS);
        let mut albums: Vec<_> = first.items.iter().map(mapping::album).collect();

        let mut pages = JoinSet::new();
        for offset in (ARTIST_ALBUMS_PAGE_SIZE..total).step_by(ARTIST_ALBUMS_PAGE_SIZE as usize) {
            let (api, id) = (self.api.clone(), id.to_string());
            pages.spawn(async move { (offset, api.artist_albums(&id, offset).await) });
        }

        // Pages finish in any order: sort by offset to keep Spotify's ordering.
        let mut rest = Vec::new();
        while let Some(joined) = pages.join_next().await {
            let (offset, page) = joined.expect("album page task panicked");
            rest.push((offset, page?));
        }
        rest.sort_by_key(|(offset, _)| *offset);
        for (_, page) in rest {
            albums.extend(page.items.iter().map(mapping::album));
        }

        let followed = self.is_saved(&artist.uri).await?;
        Ok(ArtistDetail {
            artist,
            albums,
            followed,
        })
    }

    async fn is_saved(&self, uri: &str) -> Result<bool, CoreError> {
        let flags = self.api.contains(&[uri.to_string()]).await?;
        Ok(flags.first().copied().unwrap_or(false))
    }
}
