//! Command-line front end for `player-core`. Handy for poking at the services without a UI.
//!
//!   spotify-cli albums | artists | sync
//!   spotify-cli album <id> | artist <id>
//!   spotify-cli search "ok computer" [--offset 10]
//!   spotify-cli save <uri> | remove <uri>
//!   spotify-cli play <album-uri> [--track <track-uri>]

mod print;

use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use player_core::{Core, CoreConfig, DeviceStatus, Features, PlaybackService, PlayerState};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    sync::watch,
};

const VOLUME_STEP: u8 = 10;

const PAIR_HINT: &str = "Soloist: pair once by picking this device in a Spotify app's device list (same network). Remote control: open Spotify on any device.";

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
    let mut state = playback.state();
    wait_paired(&mut state).await?;

    match track {
        Some(track_uri) => playback.play_album_from(album_uri, &track_uri).await?,
        None => playback.play_album(album_uri).await?,
    }

    println!("[enter/p] pause/play  [n] next  [b] back  [+/-] volume  [q] quit");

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
                    "" | "p" => playback.toggle().await?,
                    "n" => playback.next().await?,
                    "b" => playback.prev().await?,
                    "+" => playback.set_volume(volume.saturating_add(VOLUME_STEP)).await?,
                    "-" => playback.set_volume(volume.saturating_sub(VOLUME_STEP)).await?,
                    "q" => break,
                    other => println!("unknown command: {other}"),
                }
            }
        }
    }

    playback.shutdown()?;
    Ok(())
}

/// The player can't take commands until it is paired and logged in.
async fn wait_paired(state: &mut watch::Receiver<PlayerState>) -> Result<()> {
    let mut hinted = false;

    loop {
        let current = state.borrow_and_update().clone();
        match current.device {
            DeviceStatus::Ready => return Ok(()),
            DeviceStatus::Offline => bail!("player stopped: {}", current.error.unwrap_or_default()),
            DeviceStatus::Unpaired if !hinted => {
                println!("{PAIR_HINT}");
                hinted = true;
            }
            _ => {}
        }

        state.changed().await?;
    }
}
