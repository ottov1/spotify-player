//! Search: local library hits (instant, FTS) merged above Spotify catalog results.

use std::{collections::HashSet, sync::Arc};

use spotify_api::{SEARCH_MAX_RESULTS, SEARCH_PAGE_SIZE, WebApi};
use store::{CachedItem, LibraryDb};

use crate::{
    domain::{Album, Artist, ArtistRef, ItemKind, LibraryHit, SearchResults, SearchSection, Track},
    error::CoreError,
    mapping,
};

/// Library matches shown above catalog results.
const LIBRARY_HITS: u32 = 6;

/// Top results per section compared against the query when ordering sections.
const SECTION_SAMPLE: usize = 5;

/// Between artist and title in pasted queries: "Ledmotiv – The Ghost of Carrion".
const TITLE_SEPARATORS: [&str; 3] = [" – ", " — ", " - "];

/// Display order when sections match equally well.
const DEFAULT_SECTIONS: [SearchSection; 3] = [
    SearchSection::Albums,
    SearchSection::Tracks,
    SearchSection::Artists,
];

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

        let resp = self.api.search(catalog_query(query), offset).await?;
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

        let albums: Vec<Album> = albums.iter().map(mapping::album).collect();
        let artists: Vec<Artist> = artists.iter().map(mapping::artist).collect();
        let tracks: Vec<Track> = tracks
            .iter()
            .map(|t| mapping::track(&t.track, &mapping::album_ref(&t.album)))
            .collect();

        Ok(SearchResults {
            library,
            sections: rank_sections(query, &tracks, &artists, &albums),
            albums,
            artists,
            tracks,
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
        sections: DEFAULT_SECTIONS.to_vec(),
        next_offset: None,
    }
}

/// Self-titled albums: "Graviton – Graviton" → "Graviton". Spotify misses the album when the
/// name is doubled. Names without a separator stay as typed, e.g. "Duran Duran".
fn catalog_query(query: &str) -> &str {
    let halves = TITLE_SEPARATORS.iter().find_map(|s| query.split_once(s));
    let Some((artist, title)) = halves else {
        return query;
    };

    let (artist, title) = (artist.trim(), title.trim());
    match artist.to_lowercase() == title.to_lowercase() {
        true => artist,
        false => query,
    }
}

/// Orders sections by their best match: Spotify ranks within a category, not across.
/// e.g. "Ledmotiv – The Ghost of Carrion" puts albums first.
fn rank_sections(
    query: &str,
    tracks: &[Track],
    artists: &[Artist],
    albums: &[Album],
) -> Vec<SearchSection> {
    let query = words(query);
    let mut scored = DEFAULT_SECTIONS.map(|section| {
        let score = match section {
            SearchSection::Tracks => best(
                tracks
                    .iter()
                    .map(|t| work_match(&query, &t.name, &t.artists)),
            ),
            SearchSection::Artists => {
                best(artists.iter().map(|a| similarity(&query, &words(&a.name))))
            }
            SearchSection::Albums => best(
                albums
                    .iter()
                    .map(|a| work_match(&query, &a.name, &a.artists)),
            ),
        };
        (section, score)
    });

    // Stable sort: ties keep the default order.
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    scored.map(|(section, _)| section).to_vec()
}

fn best(scores: impl Iterator<Item = f32>) -> f32 {
    scores.take(SECTION_SAMPLE).fold(0.0, f32::max)
}

/// A song or album matches by its title alone, or title plus artists.
/// e.g. "the ghost of carrion" and "ledmotiv the ghost of carrion" both match fully.
fn work_match(query: &HashSet<String>, title: &str, artists: &[ArtistRef]) -> f32 {
    let title = words(title);
    let mut credited = title.clone();
    for artist in artists {
        credited.extend(words(&artist.name));
    }

    similarity(query, &title).max(similarity(query, &credited))
}

/// Shared words over all words: 1.0 for the same words in any order.
fn similarity(a: &HashSet<String>, b: &HashSet<String>) -> f32 {
    let union = a.union(b).count();
    if union == 0 {
        return 0.0;
    }

    a.intersection(b).count() as f32 / union as f32
}

/// Lowercase words, punctuation dropped: "Ledmotiv – The Ghost" → {ledmotiv, the, ghost}.
fn words(text: &str) -> HashSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::AlbumRef;

    fn artist_ref(name: &str) -> ArtistRef {
        ArtistRef {
            id: String::new(),
            uri: String::new(),
            name: name.into(),
        }
    }

    fn album(name: &str, artist: &str) -> Album {
        Album {
            id: String::new(),
            uri: String::new(),
            name: name.into(),
            artists: vec![artist_ref(artist)],
            year: String::new(),
            image: None,
            total_tracks: 0,
            album_type: String::new(),
        }
    }

    fn track(name: &str, artist: &str) -> Track {
        Track {
            id: String::new(),
            uri: String::new(),
            name: name.into(),
            artists: vec![artist_ref(artist)],
            duration_ms: 0,
            number: 0,
            disc: 0,
            album: AlbumRef {
                id: String::new(),
                uri: String::new(),
                name: String::new(),
                image: None,
            },
        }
    }

    fn artist(name: &str) -> Artist {
        Artist {
            id: String::new(),
            uri: String::new(),
            name: name.into(),
            image: None,
            genres: Vec::new(),
        }
    }

    #[test]
    fn self_titled_query_is_sent_once() {
        assert_eq!(catalog_query("Graviton – Graviton"), "Graviton");
        assert_eq!(catalog_query("graviton - Graviton"), "graviton");

        for unchanged in ["Duran Duran", "Ledmotiv – The Ghost of Carrion", "A-ha"] {
            assert_eq!(catalog_query(unchanged), unchanged);
        }
    }

    #[test]
    fn exact_album_ranks_first() {
        let tracks = [track("Come to the Light", "Ledmotiv")];
        let artists = [artist("Ledmotiv")];
        let albums = [album("The Ghost of Carrion", "Ledmotiv")];

        let sections = rank_sections(
            "Ledmotiv – The Ghost of Carrion",
            &tracks,
            &artists,
            &albums,
        );
        assert_eq!(sections[0], SearchSection::Albums);
    }

    #[test]
    fn ties_keep_default_order_empty_last() {
        let tracks = [track("Nero", "The Lefties")];
        let albums = [album("Nero", "The Lefties")];

        let sections = rank_sections("nero", &tracks, &[], &albums);
        let expected = [
            SearchSection::Albums,
            SearchSection::Tracks,
            SearchSection::Artists,
        ];
        assert_eq!(sections, expected);
    }
}
