//! Thin mapping from UI calls to core services. Errors cross the bridge as strings.

use std::{
    fmt::Display,
    sync::atomic::{AtomicBool, Ordering},
};

use player_core::{
    Album, AlbumDetail, Artist, ArtistDetail, Bio, Core, CoreConfig, DEVICE_NAME, Features,
    HistoryItem, PlayerKind, PlayerState, SearchResults, Track, WEB_REDIRECT_URI,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::OnceCell;

const PLAYER_STATE_EVENT: &str = "player-state";

type CmdResult<T> = Result<T, String>;

/// Core starts lazily from `init`, because the first run waits on browser logins.
#[derive(Default)]
pub struct AppState {
    core: OnceCell<Core>,
    /// Set once `init` runs: a running or pending Core holds the old client ID.
    started: AtomicBool,
}

impl AppState {
    /// The started Core, for app-side integrations (media keys).
    pub(crate) fn core(&self) -> Option<&Core> {
        self.core.get()
    }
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
    state.started.store(true, Ordering::SeqCst);
    state
        .core
        .get_or_try_init(|| async {
            let core = Core::start(CoreConfig::load()?, Features::Full).await?;
            forward_player_state(&app, &core)?;
            crate::media::start(&app, &core)?;
            Ok::<_, player_core::CoreError>(core)
        })
        .await
        .map_err(err)?;
    Ok(())
}

/// What the setup screen shows: current client ID (null on first run), the URI to register,
/// the selected player, and whether the Soloist API key is saved (the key never goes back).
#[derive(Serialize)]
pub struct SpotifyApp {
    client_id: Option<String>,
    redirect_uri: &'static str,
    player: PlayerKind,
    soloist_supported: bool,
    player_key_set: bool,
    device_name: &'static str,
}

#[tauri::command]
pub fn spotify_app() -> CmdResult<SpotifyApp> {
    Ok(SpotifyApp {
        client_id: CoreConfig::client_id().map_err(err)?,
        redirect_uri: WEB_REDIRECT_URI,
        player: CoreConfig::player().map_err(err)?,
        soloist_supported: CoreConfig::soloist_supported(),
        player_key_set: CoreConfig::has_player_key().map_err(err)?,
        device_name: DEVICE_NAME,
    })
}

/// Saves client ID and player and, when given, the Soloist key (first save downloads Soloist).
/// Restarts the app if a Core already started with the old settings.
#[tauri::command]
pub async fn save_setup(
    app: AppHandle,
    state: State<'_, AppState>,
    client_id: String,
    player: PlayerKind,
    player_key: Option<String>,
) -> CmdResult<()> {
    CoreConfig::save(&client_id, player).map_err(err)?;
    if let Some(key) = player_key.filter(|k| !k.trim().is_empty()) {
        CoreConfig::save_player_key(&key).await.map_err(err)?;
    }

    if !state.started.load(Ordering::SeqCst) {
        return Ok(());
    }
    stop_player(&state);
    app.restart()
}

/// Stops the Soloist child process. Process exit skips destructors, so call this first.
pub fn stop_player(state: &AppState) {
    let Some(core) = state.core.get() else { return };
    let Ok(playback) = core.playback() else {
        return;
    };

    if let Err(e) = playback.shutdown() {
        log::warn!("stopping player: {e}");
    }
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
pub async fn album_bio(
    state: State<'_, AppState>,
    id: String,
    name: String,
    artist_id: Option<String>,
) -> CmdResult<Option<Bio>> {
    let catalog = core(&state)?.catalog();
    catalog
        .album_bio(&id, &name, artist_id.as_deref())
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn artist_bio(state: State<'_, AppState>, id: String) -> CmdResult<Option<Bio>> {
    core(&state)?.catalog().artist_bio(&id).await.map_err(err)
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
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn play_track(state: State<'_, AppState>, track: Track) -> CmdResult<()> {
    core(&state)?
        .playback()
        .map_err(err)?
        .play_track(&track)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn play_here(state: State<'_, AppState>) -> CmdResult<()> {
    core(&state)?
        .playback()
        .map_err(err)?
        .play_here()
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn toggle(state: State<'_, AppState>) -> CmdResult<()> {
    core(&state)?
        .playback()
        .map_err(err)?
        .toggle()
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn next(state: State<'_, AppState>) -> CmdResult<()> {
    core(&state)?
        .playback()
        .map_err(err)?
        .next()
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn prev(state: State<'_, AppState>) -> CmdResult<()> {
    core(&state)?
        .playback()
        .map_err(err)?
        .prev()
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn seek(state: State<'_, AppState>, position_ms: u32) -> CmdResult<()> {
    core(&state)?
        .playback()
        .map_err(err)?
        .seek(position_ms)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn set_volume(state: State<'_, AppState>, percent: u8) -> CmdResult<()> {
    core(&state)?
        .playback()
        .map_err(err)?
        .set_volume(percent)
        .await
        .map_err(err)
}

/// Last 50 played tracks on any device, newest first.
#[tauri::command]
pub async fn history(state: State<'_, AppState>) -> CmdResult<Vec<HistoryItem>> {
    core(&state)?
        .playback()
        .map_err(err)?
        .history()
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn player_state(state: State<'_, AppState>) -> CmdResult<PlayerState> {
    let playback = core(&state)?.playback().map_err(err)?;
    Ok(playback.state().borrow().clone())
}
