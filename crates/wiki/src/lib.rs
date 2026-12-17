//! Wikipedia summaries for Spotify artists and albums. No API key needed.
//!
//!   Spotify artist id ──Wikidata (P1902)──► item Q… ──sitelink──► enwiki title ──► summary
//!   Spotify album id  ──Wikidata (P2205)──► item Q… ──┘
//!          └─ miss: title search among the artist's works (P175 = artist item)
//!
//! Matching on Spotify ids (not names) avoids picking the wrong "Carnation".

use reqwest::{Client, Url};
use serde::Deserialize;
use serde_json::Value;

/// Wikimedia asks API clients for a descriptive User-Agent.
const USER_AGENT: &str = concat!(
    "spotify-player/",
    env!("CARGO_PKG_VERSION"),
    " (desktop client)"
);
const WIKIDATA_API: &str = "https://www.wikidata.org/w/api.php";
const SUMMARY_API: &str = "https://en.wikipedia.org/api/rest_v1/page/summary/";
/// Wikidata property "Spotify artist ID".
const SPOTIFY_ARTIST_PROP: &str = "P1902";
/// Wikidata property "Spotify album ID". Sparse: Spotify has one id per edition/region.
const SPOTIFY_ALBUM_PROP: &str = "P2205";
/// Wikidata property "performer".
const PERFORMER_PROP: &str = "P175";
/// Title matches to try (an album may share its name with a song).
const TITLE_CANDIDATES: &str = "5";
const WIKI_SITE: &str = "enwiki";
/// Summary `type` of pages listing several meanings: useless as a bio.
const DISAMBIGUATION: &str = "disambiguation";

#[derive(Debug, thiserror::Error)]
pub enum WikiError {
    #[error("wikipedia: {0}")]
    Http(#[from] reqwest::Error),
}

/// Lead paragraph of an English Wikipedia article.
#[derive(Debug, Clone)]
pub struct Summary {
    pub extract: String,
    pub url: String,
}

pub struct Wiki {
    http: Client,
}

impl Wiki {
    pub fn new() -> Result<Self, WikiError> {
        let http = Client::builder().user_agent(USER_AGENT).build()?;
        Ok(Self { http })
    }

    /// `None` when Wikidata doesn't know the artist or there's no English article.
    pub async fn artist_summary(&self, spotify_id: &str) -> Result<Option<Summary>, WikiError> {
        let items = self
            .search(&has_id(SPOTIFY_ARTIST_PROP, spotify_id), "1")
            .await?;
        self.first_summary(&items).await
    }

    /// Exact Spotify album id first; else `name` among the works of the artist with
    /// `artist_id`, e.g. "OK Computer (Remastered)" → "OK Computer" by Radiohead.
    pub async fn album_summary(
        &self,
        spotify_id: &str,
        name: &str,
        artist_id: Option<&str>,
    ) -> Result<Option<Summary>, WikiError> {
        let exact = self
            .search(&has_id(SPOTIFY_ALBUM_PROP, spotify_id), "1")
            .await?;
        if !exact.is_empty() {
            return self.first_summary(&exact).await;
        }

        let Some(artist_id) = artist_id else {
            return Ok(None);
        };
        let artist = self
            .search(&has_id(SPOTIFY_ARTIST_PROP, artist_id), "1")
            .await?;
        let Some(artist) = artist.first() else {
            return Ok(None);
        };

        let title = base_title(name).replace('"', "");
        let query = format!("\"{title}\" {}", has_id(PERFORMER_PROP, artist));
        let items = self.search(&query, TITLE_CANDIDATES).await?;
        self.first_summary(&items).await
    }

    /// Summary for the first of `items` (best match first) with an English article.
    async fn first_summary(&self, items: &[String]) -> Result<Option<Summary>, WikiError> {
        let Some(title) = self.first_article(items).await? else {
            return Ok(None);
        };
        self.summary(&title).await
    }

    /// Wikidata items (e.g. `Q671359`) matching a CirrusSearch query, best first.
    async fn search(&self, search: &str, limit: &str) -> Result<Vec<String>, WikiError> {
        let query = [
            ("action", "query"),
            ("list", "search"),
            ("srsearch", search),
            ("srlimit", limit),
            ("format", "json"),
        ];
        let resp: Value = self.get_json(WIKIDATA_API, &query).await?;

        let hits = resp["query"]["search"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        Ok(hits
            .iter()
            .filter_map(|h| h["title"].as_str().map(str::to_string))
            .collect())
    }

    /// English Wikipedia article title of the first item that has one.
    async fn first_article(&self, items: &[String]) -> Result<Option<String>, WikiError> {
        if items.is_empty() {
            return Ok(None);
        }

        let ids = items.join("|");
        let query = [
            ("action", "wbgetentities"),
            ("ids", ids.as_str()),
            ("props", "sitelinks"),
            ("sitefilter", WIKI_SITE),
            ("format", "json"),
        ];
        let resp: Value = self.get_json(WIKIDATA_API, &query).await?;

        // The response is keyed by id, unordered: walk `items` to keep the ranking.
        let title = items
            .iter()
            .find_map(|item| resp["entities"][item]["sitelinks"][WIKI_SITE]["title"].as_str());
        Ok(title.map(str::to_string))
    }

    async fn summary(&self, title: &str) -> Result<Option<Summary>, WikiError> {
        // Titles may hold '/' (AC/DC): push as one encoded path segment.
        let mut url = Url::parse(SUMMARY_API).expect("valid summary URL");
        url.path_segments_mut()
            .expect("base URL has a path")
            .pop_if_empty()
            .push(title);

        let page: Page = self
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        if page.kind == DISAMBIGUATION || page.extract.is_empty() {
            return Ok(None);
        }

        Ok(Some(Summary {
            extract: page.extract,
            url: page.content_urls.desktop.page,
        }))
    }

    async fn get_json(&self, url: &str, query: &[(&str, &str)]) -> Result<Value, WikiError> {
        let resp = self.http.get(url).query(query).send().await?;
        Ok(resp.error_for_status()?.json().await?)
    }
}

/// Search filter for items with `prop` = `value`, e.g. `haswbstatement:P1902=3rt16…`.
fn has_id(prop: &str, value: &str) -> String {
    format!("haswbstatement:{prop}={value}")
}

/// Where Spotify's edition suffixes start: "Kid A (Remastered)", "X - Deluxe Edition".
const EDITION_SEPARATORS: [&str; 3] = [" (", " [", " - "];

/// Album title without edition suffixes.
fn base_title(name: &str) -> &str {
    let cut = EDITION_SEPARATORS
        .iter()
        .filter_map(|sep| name.find(sep))
        .min()
        .unwrap_or(name.len());
    match name[..cut].trim() {
        "" => name,
        base => base,
    }
}

#[derive(Deserialize)]
struct Page {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    extract: String,
    content_urls: ContentUrls,
}

#[derive(Deserialize)]
struct ContentUrls {
    desktop: PageUrl,
}

#[derive(Deserialize)]
struct PageUrl {
    page: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_edition_suffixes() {
        assert_eq!(base_title("OK Computer"), "OK Computer");
        assert_eq!(base_title("Kid A (Remastered)"), "Kid A");
        assert_eq!(
            base_title("Close to a World Below [Reissue]"),
            "Close to a World Below"
        );
        assert_eq!(
            base_title("Dawn of Possession - 2024 Remaster"),
            "Dawn of Possession"
        );
        assert_eq!(
            base_title("(What's the Story) Morning Glory?"),
            "(What's the Story) Morning Glory?"
        );
    }

    /// Hits the network: `cargo test -p wiki -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn finds_immolation() {
        let wiki = Wiki::new().unwrap();
        let summary = wiki
            .artist_summary("3rt16vhD1OuULlsyxUUWIt")
            .await
            .unwrap()
            .unwrap();

        assert!(summary.extract.contains("death metal"));
        assert!(summary.url.ends_with("Immolation_(band)"));
    }

    /// Not tagged with this Spotify id: found by title among Immolation's works.
    #[tokio::test]
    #[ignore]
    async fn finds_album_by_title() {
        let wiki = Wiki::new().unwrap();
        let summary = wiki
            .album_summary(
                "unknown",
                "Close to a World Below (Remastered)",
                Some("3rt16vhD1OuULlsyxUUWIt"),
            )
            .await
            .unwrap()
            .unwrap();

        assert!(summary.url.ends_with("Close_to_a_World_Below"));
    }
}
