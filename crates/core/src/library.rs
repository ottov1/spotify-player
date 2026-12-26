//! Saved albums and followed artists: cache-first reads, Web API writes.
//!
//!   albums() ──► SQLite cache ──(empty?)──► sync() ──► Web API (paged) ──► replace cache
//!   save()   ──► Web API PUT /me/library ──► fetch item ──► upsert cache

use std::sync::Arc;

use spotify_api::WebApi;
use store::{CachedItem, LibraryDb, SortOrder};

use crate::{
    domain::{Album, Artist, ItemKind},
    error::CoreError,
    mapping,
};

pub struct LibraryService {
    api: Arc<WebApi>,
    db: Arc<LibraryDb>,
}

impl LibraryService {
    pub(crate) fn new(api: Arc<WebApi>, db: Arc<LibraryDb>) -> Self {
        Self { api, db }
    }

    /// Newest saved first. Syncs on first use.
    pub async fn albums(&self) -> Result<Vec<Album>, CoreError> {
        let mut items = self
            .db
            .list(store::ItemKind::Album, SortOrder::Descending)?;
        if items.is_empty() {
            self.sync_albums().await?;
            items = self
                .db
                .list(store::ItemKind::Album, SortOrder::Descending)?;
        }
        decode_all(&items)
    }

    /// Newest followed first. Syncs on first use.
    pub async fn artists(&self) -> Result<Vec<Artist>, CoreError> {
        let mut items = self
            .db
            .list(store::ItemKind::Artist, SortOrder::Descending)?;
        if items.is_empty() {
            self.sync_artists().await?;
            items = self
                .db
                .list(store::ItemKind::Artist, SortOrder::Descending)?;
        }
        decode_all(&items)
    }

    /// Re-downloads the whole library. Call on startup or on demand.
    pub async fn sync(&self) -> Result<(), CoreError> {
        self.sync_albums().await?;
        self.sync_artists().await
    }

    /// Saves an album or follows an artist, by URI.
    pub async fn save(&self, uri: &str) -> Result<(), CoreError> {
        self.api.save(&[uri.to_string()]).await?;

        let item = match kind_of(uri)? {
            ItemKind::Album => {
                let album = self.api.album(id_of(uri)).await?;
                album_item(&mapping::album(&album.summary), &now())?
            }
            ItemKind::Artist => {
                let artist = self.api.artist(id_of(uri)).await?;
                artist_item(&mapping::artist(&artist), &now())?
            }
        };
        self.db.upsert(&item)?;
        Ok(())
    }

    pub async fn remove(&self, uri: &str) -> Result<(), CoreError> {
        kind_of(uri)?;
        self.api.remove(&[uri.to_string()]).await?;
        self.db.remove(uri)?;
        Ok(())
    }

    /// One bool per URI, asked from Spotify (the cache may be stale).
    pub async fn is_saved(&self, uris: &[String]) -> Result<Vec<bool>, CoreError> {
        Ok(self.api.contains(uris).await?)
    }

    async fn sync_albums(&self) -> Result<(), CoreError> {
        let mut items = Vec::new();
        let mut offset = 0;

        loop {
            let page = self.api.saved_albums(offset).await?;
            for saved in &page.items {
                items.push(album_item(&mapping::album(&saved.album), &saved.added_at)?);
            }

            offset += page.items.len() as u32;
            if page.next.is_none() || page.items.is_empty() {
                break;
            }
        }

        log::info!("synced {} albums", items.len());
        self.db.replace(store::ItemKind::Album, &items)?;
        Ok(())
    }

    async fn sync_artists(&self) -> Result<(), CoreError> {
        let mut artists = Vec::new();
        let mut after: Option<String> = None;

        loop {
            let page = self.api.followed_artists(after.as_deref()).await?;
            artists.extend(page.items.iter().map(mapping::artist));

            after = page.cursors.and_then(|c| c.after);
            if page.next.is_none() || after.is_none() {
                break;
            }
        }

        // Spotify gives no follow date but lists newest first (observed, undocumented):
        // rank by position, e.g. first of 574 → 574.
        let items = artists
            .iter()
            .zip((1..=artists.len()).rev())
            .map(|(artist, rank)| artist_item(artist, &rank_key(rank)))
            .collect::<Result<Vec<_>, _>>()?;

        log::info!("synced {} artists", items.len());
        self.db.replace(store::ItemKind::Artist, &items)?;
        Ok(())
    }
}

/// Sorted by when it was saved, e.g. `2024-05-01T12:00:00Z`.
fn album_item(album: &Album, added_at: &str) -> Result<CachedItem, CoreError> {
    Ok(CachedItem {
        uri: album.uri.clone(),
        kind: store::ItemKind::Album,
        name: album.name.clone(),
        subtitle: mapping::artist_names(&album.artists),
        sort_key: added_at.to_string(),
        data: serde_json::to_string(album)?,
    })
}

/// Sorted by when it was followed: a `rank_key` from sync, or `now()` for a fresh follow.
fn artist_item(artist: &Artist, followed: &str) -> Result<CachedItem, CoreError> {
    Ok(CachedItem {
        uri: artist.uri.clone(),
        kind: store::ItemKind::Artist,
        name: artist.name.clone(),
        subtitle: artist.genres.join(", "),
        sort_key: followed.to_string(),
        data: serde_json::to_string(artist)?,
    })
}

/// 574 → `0000000574`. Zero-padded so text order is numeric order, and below any `now()`.
fn rank_key(rank: usize) -> String {
    format!("{rank:010}")
}

fn decode_all<T: serde::de::DeserializeOwned>(items: &[CachedItem]) -> Result<Vec<T>, CoreError> {
    items
        .iter()
        .map(|i| serde_json::from_str(&i.data).map_err(CoreError::from))
        .collect()
}

/// `spotify:album:abc` → Album. Rejects tracks, playlists, garbage.
pub(crate) fn kind_of(uri: &str) -> Result<ItemKind, CoreError> {
    match uri.split(':').nth(1) {
        Some("album") => Ok(ItemKind::Album),
        Some("artist") => Ok(ItemKind::Artist),
        _ => Err(CoreError::InvalidUri(uri.to_string())),
    }
}

/// `spotify:album:abc` → `abc`.
pub(crate) fn id_of(uri: &str) -> &str {
    uri.rsplit(':').next().unwrap_or(uri)
}

/// ISO-8601 UTC, sortable against Spotify's `added_at`.
fn now() -> String {
    jiff::Timestamp::now().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_uri_kinds() {
        assert_eq!(kind_of("spotify:album:x").unwrap(), ItemKind::Album);
        assert_eq!(kind_of("spotify:artist:x").unwrap(), ItemKind::Artist);
        assert!(kind_of("spotify:track:x").is_err());
        assert_eq!(id_of("spotify:album:4aaw"), "4aaw");
    }

    #[test]
    fn rank_keys_sort_numerically_below_now() {
        assert!(rank_key(9) < rank_key(10));
        assert!(rank_key(574) < now());
    }
}
