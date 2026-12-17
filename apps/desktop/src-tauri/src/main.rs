//! Desktop app layer: Tauri commands and events over `player-core`.
//!
//!   Svelte UI ──invoke("album", {id})──► commands.rs ──► Core services
//!   Svelte UI ◄──event "player-state"─── forwarder   ◄── PlaybackService::state()

// No console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod media;

use commands::AppState;
use tauri::{Manager, RunEvent};

fn main() {
    env_logger::init();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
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
            commands::search,
            commands::save,
            commands::remove,
            commands::play_album,
            commands::play_track,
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
