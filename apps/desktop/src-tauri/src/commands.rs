//! Thin mapping from UI calls to core services. Errors cross the bridge as strings.

use std::fmt::Display;

use player_core::{
    Album, AlbumDetail, Artist, ArtistDetail, Core, CoreConfig, Features, PlayerState,
    SearchResults, Track,
};
use tauri::{AppHandle, Emitter, State};
use tokio::sync::OnceCell;

const PLAYER_STATE_EVENT: &str = "player-state";

type CmdResult<T> = Result<T, String>;

/// Core starts lazily from `init`, because the first run waits on browser logins.
#[derive(Default)]
pub struct AppState {
    core: OnceCell<Core>,
}

fn core<'a>(state: &'a State<'_, AppState>) -> CmdResult<&'a Core> {
    state
        .core
        .get()
        .ok_or_else(|| "not started: call init first".to_string())
}

fn err(e: impl Display) -> String {
    e.to_string()
}

/// Logs in (browser on first run), starts the player, and begins streaming player state.
#[tauri::command]
pub async fn init(app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    state
        .core
        .get_or_try_init(|| async {
            let core = Core::start(CoreConfig::load()?, Features::Full).await?;
            forward_player_state(&app, &core)?;
            Ok::<_, player_core::CoreError>(core)
        })
        .await
        .map_err(err)?;
    Ok(())
}

/// Pushes every PlayerState change to the UI as a `player-state` event.
fn forward_player_state(app: &AppHandle, core: &Core) -> Result<(), player_core::CoreError> {
    let mut rx = core.playback()?.state();
    let app = app.clone();

    tauri::async_runtime::spawn(async move {
        while rx.changed().await.is_ok() {
            let snapshot = rx.borrow_and_update().clone();
            if let Err(e) = app.emit(PLAYER_STATE_EVENT, snapshot) {
                log::warn!("emit {PLAYER_STATE_EVENT}: {e}");
            }
        }
    });
    Ok(())
}

#[tauri::command]
pub async fn library_albums(state: State<'_, AppState>) -> CmdResult<Vec<Album>> {
    core(&state)?.library().albums().await.map_err(err)
}

#[tauri::command]
pub async fn library_artists(state: State<'_, AppState>) -> CmdResult<Vec<Artist>> {
    core(&state)?.library().artists().await.map_err(err)
}

#[tauri::command]
pub async fn library_sync(state: State<'_, AppState>) -> CmdResult<()> {
    core(&state)?.library().sync().await.map_err(err)
}

#[tauri::command]
pub async fn album(state: State<'_, AppState>, id: String) -> CmdResult<AlbumDetail> {
    core(&state)?.catalog().album(&id).await.map_err(err)
}

#[tauri::command]
pub async fn artist(state: State<'_, AppState>, id: String) -> CmdResult<ArtistDetail> {
    core(&state)?.catalog().artist(&id).await.map_err(err)
}

#[tauri::command]
pub async fn search(
    state: State<'_, AppState>,
    query: String,
    offset: u32,
) -> CmdResult<SearchResults> {
    core(&state)?
        .search()
        .search(&query, offset)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn save(state: State<'_, AppState>, uri: String) -> CmdResult<()> {
    core(&state)?.library().save(&uri).await.map_err(err)
}

#[tauri::command]
pub async fn remove(state: State<'_, AppState>, uri: String) -> CmdResult<()> {
    core(&state)?.library().remove(&uri).await.map_err(err)
}

#[tauri::command]
pub async fn play_album(state: State<'_, AppState>, uri: String) -> CmdResult<()> {
    core(&state)?
        .playback()
        .map_err(err)?
        .play_album(&uri)
        .map_err(err)
}

#[tauri::command]
pub async fn play_track(state: State<'_, AppState>, track: Track) -> CmdResult<()> {
    core(&state)?
        .playback()
        .map_err(err)?
        .play_track(&track)
        .map_err(err)
}

#[tauri::command]
pub async fn toggle(state: State<'_, AppState>) -> CmdResult<()> {
    core(&state)?.playback().map_err(err)?.toggle().map_err(err)
}

#[tauri::command]
pub async fn next(state: State<'_, AppState>) -> CmdResult<()> {
    core(&state)?.playback().map_err(err)?.next().map_err(err)
}

#[tauri::command]
pub async fn prev(state: State<'_, AppState>) -> CmdResult<()> {
    core(&state)?.playback().map_err(err)?.prev().map_err(err)
}

#[tauri::command]
pub async fn seek(state: State<'_, AppState>, position_ms: u32) -> CmdResult<()> {
    core(&state)?
        .playback()
        .map_err(err)?
        .seek(position_ms)
        .map_err(err)
}

#[tauri::command]
pub async fn set_volume(state: State<'_, AppState>, percent: u8) -> CmdResult<()> {
    core(&state)?
        .playback()
        .map_err(err)?
        .set_volume(percent)
        .map_err(err)
}

#[tauri::command]
pub async fn player_state(state: State<'_, AppState>) -> CmdResult<PlayerState> {
    let playback = core(&state)?.playback().map_err(err)?;
    Ok(playback.state().borrow().clone())
}
