//! Desktop app layer: Tauri commands and events over `player-core`.
//!
//!   Svelte UI ──invoke("album", {id})──► commands.rs ──► Core services
//!   Svelte UI ◄──event "player-state"─── forwarder   ◄── PlaybackService::state()

// No console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod media;
mod window;

use commands::AppState;
use tauri::{Manager, RunEvent};

/// Window label from tauri.conf.json.
const MAIN_WINDOW: &str = "main";

fn main() {
    env_logger::init();

    tauri::Builder::default()
        // First, so a second launch exits before touching Soloist or the login token.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let Some(main) = app.get_webview_window(MAIN_WINDOW) else {
                return;
            };
            if let Err(e) = window::bring_to_front(&main) {
                log::warn!("focusing the window: {e}");
            }
        }))
        .plugin(tauri_plugin_opener::init())
        // Remembers size, position and maximized state across runs.
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(window::SAVED_STATE)
                .build(),
        )
        .setup(|app| {
            // Restored state may not fit the current screens (e.g. external display unplugged).
            if let Some(main) = app.get_webview_window(MAIN_WINDOW) {
                window::fit_to_screen(&main)?;
            }
            Ok(())
        })
        .on_window_event(|w, event| window::save_on_change(w.app_handle(), event))
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::init,
            commands::spotify_app,
            commands::save_setup,
            commands::library_albums,
            commands::library_artists,
            commands::library_sync,
            commands::album,
            commands::artist,
            commands::artist_bio,
            commands::album_bio,
            commands::search,
            commands::save,
            commands::remove,
            commands::play_album,
            commands::play_track,
            commands::play_here,
            commands::toggle,
            commands::next,
            commands::prev,
            commands::seek,
            commands::set_volume,
            commands::player_state,
            commands::history,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build Tauri app")
        .run(|app, event| {
            // Don't leave Soloist running after quit.
            if let RunEvent::Exit = event {
                commands::stop_player(&app.state::<AppState>());
            }
        });
}
