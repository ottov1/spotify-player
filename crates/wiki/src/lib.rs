//! Wikipedia summaries for Spotify artists. No API key needed.
//!
//!   Spotify artist id ──Wikidata (P1902)──► item Q… ──sitelink──► enwiki title ──► summary
//!
//! Matching on the Spotify id (not the name) avoids picking the wrong "Carnation".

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
        let Some(item) = self.item_for(spotify_id).await? else {
            return Ok(None);
        };

        let Some(title) = self.article_for(&item).await? else {
            return Ok(None);
        };

        self.summary(&title).await
    }

    /// Wikidata item (e.g. `Q671359`) carrying this Spotify artist id.
    async fn item_for(&self, spotify_id: &str) -> Result<Option<String>, WikiError> {
        let search = format!("haswbstatement:{SPOTIFY_ARTIST_PROP}={spotify_id}");
        let query = [
            ("action", "query"),
            ("list", "search"),
            ("srsearch", search.as_str()),
            ("format", "json"),
        ];
        let resp: Value = self.get_json(WIKIDATA_API, &query).await?;

        let item = resp["query"]["search"][0]["title"].as_str();
        Ok(item.map(str::to_string))
    }

    /// English Wikipedia article title linked from a Wikidata item.
    async fn article_for(&self, item: &str) -> Result<Option<String>, WikiError> {
        let query = [
            ("action", "wbgetentities"),
            ("ids", item),
            ("props", "sitelinks"),
            ("sitefilter", WIKI_SITE),
            ("format", "json"),
        ];
        let resp: Value = self.get_json(WIKIDATA_API, &query).await?;

        let title = resp["entities"][item]["sitelinks"][WIKI_SITE]["title"].as_str();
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
}
