//! Spotify Web API JSON → domain types.

use spotify_api as api;

use crate::domain::{
    Album, AlbumRef, Artist, ArtistRef, HistoryItem, NowPlaying, PlayingRef, Track,
};

/// Grid tiles render at ~300px; Spotify returns 640/300/64px variants, widest first.
const TARGET_IMAGE_WIDTH: u32 = 300;

/// Smallest image at least `TARGET_IMAGE_WIDTH` wide, else the largest available.
fn pick_image(images: &[api::Image]) -> Option<String> {
    let big_enough = images
        .iter()
        .filter(|i| i.width.unwrap_or(0) >= TARGET_IMAGE_WIDTH)
        .min_by_key(|i| i.width);

    big_enough.or_else(|| images.first()).map(|i| i.url.clone())
}

fn artist_ref(a: &api::ArtistRef) -> ArtistRef {
    ArtistRef {
        id: a.id.clone(),
        uri: a.uri.clone(),
        name: a.name.clone(),
    }
}

/// "1997-05-21" → "1997".
fn year(release_date: &str) -> String {
    release_date
        .split('-')
        .next()
        .unwrap_or_default()
        .to_string()
}

pub fn album(a: &api::SimpleAlbum) -> Album {
    Album {
        id: a.id.clone(),
        uri: a.uri.clone(),
        name: a.name.clone(),
        artists: a.artists.iter().map(artist_ref).collect(),
        year: year(&a.release_date),
        image: pick_image(&a.images),
        total_tracks: a.total_tracks,
        album_type: a.album_type.clone(),
    }
}

pub fn album_ref(a: &api::SimpleAlbum) -> AlbumRef {
    AlbumRef {
        id: a.id.clone(),
        uri: a.uri.clone(),
        name: a.name.clone(),
        image: pick_image(&a.images),
    }
}

pub fn artist(a: &api::Artist) -> Artist {
    Artist {
        id: a.id.clone(),
        uri: a.uri.clone(),
        name: a.name.clone(),
        image: pick_image(&a.images),
        genres: a.genres.clone(),
    }
}

pub fn history_item(h: &api::PlayHistory) -> HistoryItem {
    HistoryItem {
        played_at: h.played_at.clone(),
        track: now_playing(&h.track),
    }
}

/// A Web API track as the player shows it.
pub fn now_playing(t: &api::Track) -> NowPlaying {
    let artists = t
        .track
        .artists
        .iter()
        .map(|a| PlayingRef {
            id: Some(a.id.clone()),
            name: a.name.clone(),
        })
        .collect();
    let album = PlayingRef {
        id: Some(t.album.id.clone()),
        name: t.album.name.clone(),
    };

    NowPlaying {
        uri: t.track.uri.clone(),
        name: t.track.name.clone(),
        artists,
        album: Some(album),
        image: pick_image(&t.album.images),
        duration_ms: t.track.duration_ms,
    }
}

pub fn track(t: &api::SimpleTrack, album: &AlbumRef) -> Track {
    Track {
        id: t.id.clone(),
        uri: t.uri.clone(),
        name: t.name.clone(),
        artists: t.artists.iter().map(artist_ref).collect(),
        duration_ms: t.duration_ms,
        number: t.track_number,
        disc: t.disc_number,
        album: album.clone(),
    }
}

/// "Radiohead, Thom Yorke"
pub fn artist_names(artists: &[ArtistRef]) -> String {
    artists
        .iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: u32) -> api::Image {
        api::Image {
            url: format!("img{width}"),
            width: Some(width),
        }
    }

    #[test]
    fn picks_smallest_image_that_fills_a_tile() {
        let images = [image(640), image(300), image(64)];
        assert_eq!(pick_image(&images).as_deref(), Some("img300"));
    }

    #[test]
    fn falls_back_to_largest_when_all_are_small() {
        let images = [image(200), image(64)];
        assert_eq!(pick_image(&images).as_deref(), Some("img200"));
    }

    #[test]
    fn year_from_any_precision() {
        assert_eq!(year("1997-05-21"), "1997");
        assert_eq!(year("1997"), "1997");
    }
}
