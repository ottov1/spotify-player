//! Plain-text rendering of domain types.

use player_core::{
    Album, AlbumDetail, Artist, ArtistDetail, ArtistRef, ItemKind, PlayStatus, PlayerState,
    SearchResults, Track,
};

const MS_PER_SEC: u32 = 1000;
const SECS_PER_MIN: u32 = 60;

pub fn albums(albums: &[Album]) {
    for a in albums {
        album_line(a);
    }
}

pub fn artists(artists: &[Artist]) {
    for a in artists {
        println!("{:<40} {}", a.name, a.uri);
    }
}

pub fn album(detail: &AlbumDetail) {
    let a = &detail.album;
    let saved = if detail.saved {
        "♥ saved"
    } else {
        "not saved"
    };
    println!("{} — {} ({})  [{saved}]", a.name, names(&a.artists), a.year);
    println!("{}\n", a.uri);

    for t in &detail.tracks {
        track_line(t);
    }
}

pub fn artist(detail: &ArtistDetail) {
    let a = &detail.artist;
    let followed = if detail.followed {
        "♥ following"
    } else {
        "not following"
    };
    println!("{}  [{followed}]", a.name);
    println!("{}\n", a.uri);

    albums(&detail.albums);
}

pub fn search(r: &SearchResults) {
    section("In your library", !r.library.is_empty());
    for hit in &r.library {
        let kind = match hit.kind {
            ItemKind::Album => "album ",
            ItemKind::Artist => "artist",
        };
        println!("  {kind} {:<40} {:<30} {}", hit.name, hit.subtitle, hit.uri);
    }

    section("Artists", !r.artists.is_empty());
    for a in &r.artists {
        println!("  {:<40} {}", a.name, a.uri);
    }

    section("Albums", !r.albums.is_empty());
    for a in &r.albums {
        print!("  ");
        album_line(a);
    }

    section("Songs", !r.tracks.is_empty());
    for t in &r.tracks {
        println!(
            "  {:<40} {:<30} {}  (album {})",
            t.name,
            names(&t.artists),
            t.uri,
            t.album.uri
        );
    }

    if let Some(next) = r.next_offset {
        println!("\nmore: --offset {next}");
    }
}

pub fn state(s: &PlayerState) {
    let Some(track) = &s.track else {
        println!("[stopped]");
        return;
    };

    let status = match s.status {
        PlayStatus::Playing => "▶",
        PlayStatus::Paused => "⏸",
        PlayStatus::Loading => "…",
        PlayStatus::Stopped => "■",
    };
    println!(
        "{status} {} — {}  {}/{}  vol {}%",
        track.name,
        track
            .artists
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        clock(s.position_now()),
        clock(track.duration_ms),
        s.volume
    );
}

fn section(title: &str, non_empty: bool) {
    if non_empty {
        println!("\n{title}");
    }
}

fn album_line(a: &Album) {
    println!(
        "{:<40} {:<30} {:<6} {}",
        a.name,
        names(&a.artists),
        a.year,
        a.uri
    );
}

fn track_line(t: &Track) {
    println!(
        "{:>3}. {:<45} {:>6}  {}",
        t.number,
        t.name,
        clock(t.duration_ms),
        t.uri
    );
}

fn names(artists: &[ArtistRef]) -> String {
    artists
        .iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// 215000 → "3:35"
fn clock(ms: u32) -> String {
    let secs = ms / MS_PER_SEC;
    format!("{}:{:02}", secs / SECS_PER_MIN, secs % SECS_PER_MIN)
}
