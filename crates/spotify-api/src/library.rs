//! The user's library: saved albums, followed artists, save/remove.

use reqwest::Method;

use crate::{
    client::WebApi,
    error::ApiError,
    model::{Artist, CursorPage, FollowedArtists, Page, SavedAlbum},
};

/// Max page size for `/me/albums` and `/me/following`.
const LIBRARY_PAGE_SIZE: u32 = 50;

/// Max URIs per `/me/library` call (Feb 2026 API).
const LIBRARY_BATCH_SIZE: usize = 40;

impl WebApi {
    pub async fn saved_albums(&self, offset: u32) -> Result<Page<SavedAlbum>, ApiError> {
        let query = [
            ("limit", LIBRARY_PAGE_SIZE.to_string()),
            ("offset", offset.to_string()),
        ];
        self.get("/me/albums", &query).await
    }

    /// Cursor-paged: pass the previous page's `cursors.after`, `None` for the first page.
    pub async fn followed_artists(
        &self,
        after: Option<&str>,
    ) -> Result<CursorPage<Artist>, ApiError> {
        let mut query = vec![
            ("type", "artist".to_string()),
            ("limit", LIBRARY_PAGE_SIZE.to_string()),
        ];
        if let Some(after) = after {
            query.push(("after", after.to_string()));
        }

        let resp: FollowedArtists = self.get("/me/following", &query).await?;
        Ok(resp.artists)
    }

    /// Saves albums/tracks or follows artists, e.g. `["spotify:album:4aawyAB9vmqN3uQ7FjRGTy"]`.
    pub async fn save(&self, uris: &[String]) -> Result<(), ApiError> {
        for chunk in uris.chunks(LIBRARY_BATCH_SIZE) {
            self.call(Method::PUT, "/me/library", &uris_query(chunk))
                .await?;
        }
        Ok(())
    }

    pub async fn remove(&self, uris: &[String]) -> Result<(), ApiError> {
        for chunk in uris.chunks(LIBRARY_BATCH_SIZE) {
            self.call(Method::DELETE, "/me/library", &uris_query(chunk))
                .await?;
        }
        Ok(())
    }

    /// One bool per URI, same order as the input.
    pub async fn contains(&self, uris: &[String]) -> Result<Vec<bool>, ApiError> {
        let mut saved = Vec::with_capacity(uris.len());
        for chunk in uris.chunks(LIBRARY_BATCH_SIZE) {
            let flags: Vec<bool> = self.get("/me/library/contains", &uris_query(chunk)).await?;
            saved.extend(flags);
        }
        Ok(saved)
    }
}

/// `uris=spotify:album:a,spotify:artist:b`
fn uris_query(uris: &[String]) -> [(&'static str, String); 1] {
    [("uris", uris.join(","))]
}
