//! Command-line front end for `player-core`. Handy for poking at the services without a UI.
//!
//!   spotify-cli albums | artists | sync
//!   spotify-cli album <id> | artist <id>
//!   spotify-cli search "ok computer" [--offset 10]
//!   spotify-cli save <uri> | remove <uri>
//!   spotify-cli play <album-uri> [--track <track-uri>]

mod print;

use anyhow::Result;
use clap::{Parser, Subcommand};
use player_core::{Core, CoreConfig, Features, PlaybackService};
use tokio::io::{AsyncBufReadExt, BufReader};

const VOLUME_STEP: u8 = 10;

#[derive(Parser)]
#[command(about = "Spotify library + player")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Saved albums, newest first
    Albums,
    /// Followed artists
    Artists,
    /// Re-download the library cache
    Sync,
    /// Album tracks, by ID
    Album { id: String },
    /// Artist discography, by ID
    Artist { id: String },
    /// Search library + catalog
    Search {
        query: String,
        #[arg(long, default_value_t = 0)]
        offset: u32,
    },
    /// Save an album or follow an artist, by URI
    Save { uri: String },
    /// Remove an album or unfollow an artist, by URI
    Remove { uri: String },
    /// Play an album, optionally from a track, then control it from stdin
    Play {
        album_uri: String,
        #[arg(long)]
        track: Option<String>,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    env_logger::init();
    let cli = Cli::parse();

    let features = match cli.command {
        Command::Play { .. } => Features::Full,
        _ => Features::LibraryOnly,
    };
    let core = Core::start(CoreConfig::load()?, features).await?;

    match cli.command {
        Command::Albums => print::albums(&core.library().albums().await?),
        Command::Artists => print::artists(&core.library().artists().await?),
        Command::Sync => core.library().sync().await?,
        Command::Album { id } => print::album(&core.catalog().album(&id).await?),
        Command::Artist { id } => print::artist(&core.catalog().artist(&id).await?),
        Command::Search { query, offset } => {
            print::search(&core.search().search(&query, offset).await?)
        }
        Command::Save { uri } => core.library().save(&uri).await?,
        Command::Remove { uri } => core.library().remove(&uri).await?,
        Command::Play { album_uri, track } => play(core.playback()?, &album_uri, track).await?,
    }

    Ok(())
}

/// Starts playback, prints state changes, and reads one-letter commands until `q`.
async fn play(playback: &PlaybackService, album_uri: &str, track: Option<String>) -> Result<()> {
    match track {
        Some(track_uri) => playback.play_album_from(album_uri, &track_uri)?,
        None => playback.play_album(album_uri)?,
    }

    println!("[enter/p] pause/play  [n] next  [b] back  [+/-] volume  [q] quit");

    let mut state = playback.state();
    let mut lines = BufReader::new(tokio::io::stdin()).lines();

    loop {
        tokio::select! {
            changed = state.changed() => {
                if changed.is_err() { break; }
                print::state(&state.borrow_and_update());
            }
            line = lines.next_line() => {
                let Some(line) = line? else { break };
                let volume = state.borrow().volume;

                match line.trim() {
                    "" | "p" => playback.toggle()?,
                    "n" => playback.next()?,
                    "b" => playback.prev()?,
                    "+" => playback.set_volume(volume.saturating_add(VOLUME_STEP))?,
                    "-" => playback.set_volume(volume.saturating_sub(VOLUME_STEP))?,
                    "q" => break,
                    other => println!("unknown command: {other}"),
                }
            }
        }
    }

    playback.shutdown()?;
    Ok(())
}
