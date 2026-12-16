//! Album and artist pages: full track lists, discographies, saved/followed state.

use std::sync::Arc;

use spotify_api::WebApi;

use crate::{
    domain::{AlbumDetail, ArtistDetail},
    error::CoreError,
    mapping,
};

/// Discography cap: 4 pages of 50 covers nearly every artist without hammering the API.
const MAX_ARTIST_ALBUMS: u32 = 200;

pub struct CatalogService {
    api: Arc<WebApi>,
}

impl CatalogService {
    pub(crate) fn new(api: Arc<WebApi>) -> Self {
        Self { api }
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
        let mut albums = Vec::new();

        loop {
            let page = self.api.artist_albums(id, albums.len() as u32).await?;
            albums.extend(page.items.iter().map(mapping::album));

            let capped = albums.len() as u32 >= MAX_ARTIST_ALBUMS;
            if page.next.is_none() || page.items.is_empty() || capped {
                break;
            }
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
