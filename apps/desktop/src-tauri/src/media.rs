//! OS media integration: macOS Now Playing (Control Center, lock screen) and media keys.
//!
//!   PlayerState watch ──changed track/status/position──► MediaControls (main thread)
//!   media key / Control Center ──► MediaControlEvent ──► PlaybackService
//!
//! Soloist plays the audio in its own process and reports nothing to macOS, so the app does it.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use player_core::{Core, CoreError, PlayStatus, PlayerState};
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};
use tauri::{AppHandle, Manager};

use crate::commands::AppState;

/// Shown on Linux (MPRIS); macOS uses the app bundle's name.
const DISPLAY_NAME: &str = "Spotify Player";
const DBUS_NAME: &str = "spotify_player";

/// What macOS was last told, to skip redundant updates (volume changes, pairing, …).
#[derive(Default, PartialEq)]
struct Published {
    track_uri: Option<String>,
    status: Option<PlayStatus>,
    position_ms: u32,
}

/// Registers media controls and mirrors player state into them until the player goes away.
pub fn start(app: &AppHandle, core: &Core) -> Result<(), CoreError> {
    let config = PlatformConfig {
        display_name: DISPLAY_NAME,
        dbus_name: DBUS_NAME,
        hwnd: None,
    };
    let Ok(mut controls) = MediaControls::new(config) else {
        log::warn!("media controls unavailable");
        return Ok(());
    };

    let handler_app = app.clone();
    if let Err(e) = controls.attach(move |event| handle(&handler_app, event)) {
        log::warn!("media controls attach failed: {e}");
        return Ok(());
    }

    let controls = Arc::new(Mutex::new(controls));
    let mut rx = core.playback()?.state();
    let app = app.clone();

    tauri::async_runtime::spawn(async move {
        let mut published = Published::default();
        while rx.changed().await.is_ok() {
            let state = rx.borrow_and_update().clone();
            publish(&app, &controls, &mut published, state);
        }
    });
    Ok(())
}

/// Sends changes to macOS on the main thread, where AppKit-adjacent APIs belong.
fn publish(
    app: &AppHandle,
    controls: &Arc<Mutex<MediaControls>>,
    published: &mut Published,
    state: PlayerState,
) {
    let next = Published {
        track_uri: state.track.as_ref().map(|t| t.uri.clone()),
        status: Some(state.status),
        position_ms: state.position_ms,
    };
    if next == *published {
        return;
    }

    let track_changed = next.track_uri != published.track_uri;
    *published = next;

    let controls = controls.clone();
    let result = app.run_on_main_thread(move || {
        let mut controls = controls.lock().expect("not poisoned");
        if track_changed {
            set_metadata(&mut controls, &state);
        }
        if let Err(e) = controls.set_playback(playback(&state)) {
            log::warn!("now playing status: {e}");
        }
    });
    if let Err(e) = result {
        log::warn!("now playing update: {e}");
    }
}

fn set_metadata(controls: &mut MediaControls, state: &PlayerState) {
    let Some(track) = &state.track else {
        let _ = controls.set_metadata(MediaMetadata::default());
        return;
    };

    let artists = track
        .artists
        .iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let metadata = MediaMetadata {
        title: Some(&track.name),
        artist: Some(&artists),
        album: track.album.as_ref().map(|a| a.name.as_str()),
        cover_url: track.image.as_deref(),
        duration: Some(Duration::from_millis(track.duration_ms.into())),
    };
    if let Err(e) = controls.set_metadata(metadata) {
        log::warn!("now playing metadata: {e}");
    }
}

fn playback(state: &PlayerState) -> MediaPlayback {
    let progress = Some(MediaPosition(Duration::from_millis(
        state.position_now().into(),
    )));
    match state.status {
        PlayStatus::Playing => MediaPlayback::Playing { progress },
        PlayStatus::Paused | PlayStatus::Loading => MediaPlayback::Paused { progress },
        PlayStatus::Stopped => MediaPlayback::Stopped,
    }
}

/// Media key or Control Center button → player command. Commands may hit the network
/// (remote control), so they run off the main thread.
fn handle(app: &AppHandle, event: MediaControlEvent) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let Some(core) = state.core() else { return };
        let Ok(playback) = core.playback() else {
            return;
        };

        let result = match &event {
            MediaControlEvent::Play => playback.resume().await,
            MediaControlEvent::Pause | MediaControlEvent::Stop => playback.pause().await,
            MediaControlEvent::Toggle => playback.toggle().await,
            MediaControlEvent::Next => playback.next().await,
            MediaControlEvent::Previous => playback.prev().await,
            MediaControlEvent::SetPosition(MediaPosition(at)) => {
                playback.seek(at.as_millis() as u32).await
            }
            _ => Ok(()),
        };
        if let Err(e) = result {
            log::warn!("media control {event:?}: {e}");
        }
    });
}
