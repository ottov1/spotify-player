//! Local playback through Spotify Soloist (engine crate), folded into `PlayerState`.
//!
//!   EngineEvent stream ──fold──► watch<PlayerState>
//!
//! Starting an album at a given track goes through the Web API (Soloist's `play` has no offset).
//! So does restoring the last session after a fresh Soloist start (a transfer, paused).

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use engine::{Engine, EngineEvent, EntityRef, QueuedTrack, Startup, Status, TrackInfo};
use spotify_api::{AfterTransfer, WebApi};
use tokio::sync::{broadcast::error::RecvError, watch};

use super::{Player, resume_point::ResumePoint};
use crate::{
    domain::{
        DeviceStatus, ItemKind, NowPlaying, PlayStatus, PlayerState, PlayingRef, QueueItem,
        QueueSource, now_ms,
    },
    error::CoreError,
    library::{id_of, kind_of},
};

/// A freshly logged-in device can take a moment to show up in the Web API device list.
const DEVICE_LOOKUP_TRIES: u32 = 5;
const DEVICE_LOOKUP_DELAY: Duration = Duration::from_secs(1);

/// Upper bound on restoring the last session, so the controls never stay disabled.
const RESTORE_TIMEOUT: Duration = Duration::from_secs(10);

/// How long to wait for a restored track to start before giving up on the position seek.
const RESTORE_SEEK_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) struct SoloistPlayer {
    engine: Arc<Engine>,
    api: Arc<WebApi>,
    device_name: String,
    state: watch::Receiver<PlayerState>,
    /// Fresh Soloist restores its session paused, but a bare `play` restarts the track at 0:00.
    /// Set until the first resume, which then seeks back to the restored position.
    restored: AtomicBool,
    /// Written on quit, read on the next start.
    resume_file: PathBuf,
}

impl SoloistPlayer {
    pub(crate) fn new(
        engine: Engine,
        api: Arc<WebApi>,
        device_name: String,
        resume_file: PathBuf,
    ) -> Result<Self, CoreError> {
        // A reattached Soloist is still playing; only a fresh one starts empty.
        let fresh = engine.startup() == Startup::Fresh;
        let resume_point = ResumePoint::take(&resume_file).filter(|_| fresh);

        let initial = PlayerState {
            restoring: fresh,
            ..PlayerState::default()
        };
        let (tx, state) = watch::channel(initial);
        let tx = Arc::new(tx);
        track_state(engine.subscribe(), tx.clone(), resume_point);
        engine.request_state()?;

        if fresh {
            let (api, name, state) = (api.clone(), device_name.clone(), state.clone());
            tokio::spawn(async move {
                if let Err(e) = restore_session(&api, &name, state).await {
                    log::info!("previous session not restored: {e}");
                }
                tx.send_modify(|s| s.restoring = false);
            });
        }

        Ok(Self {
            engine: Arc::new(engine),
            api,
            device_name,
            state,
            restored: AtomicBool::new(fresh),
            resume_file,
        })
    }

    /// Resumes, then seeks back to where the restored session was paused.
    fn resume_restored(&self) -> Result<(), CoreError> {
        let position_ms = self.state.borrow().position_now();
        self.engine.resume()?;
        if position_ms == 0 {
            return Ok(());
        }

        let (engine, mut state) = (self.engine.clone(), self.state.clone());
        tokio::spawn(async move {
            let started = state.wait_for(|s| s.status == PlayStatus::Playing);
            if !matches!(
                tokio::time::timeout(RESTORE_SEEK_TIMEOUT, started).await,
                Ok(Ok(_))
            ) {
                log::info!("restored track did not start; position not restored");
                return;
            }

            if let Err(e) = engine.seek(position_ms) {
                log::info!("restored position not applied: {e}");
            }
        });
        Ok(())
    }
}

#[async_trait]
impl Player for SoloistPlayer {
    fn state(&self) -> watch::Receiver<PlayerState> {
        self.state.clone()
    }

    async fn play(&self, context_uri: &str, track_uri: Option<&str>) -> Result<(), CoreError> {
        self.restored.store(false, Ordering::Relaxed);
        let Some(track_uri) = track_uri else {
            return Ok(self.engine.play_uri(context_uri)?);
        };

        let device_id = find_device(&self.api, &self.device_name).await?;
        self.api
            .start_playback(Some(&device_id), context_uri, Some(track_uri))
            .await?;
        Ok(())
    }

    async fn play_here(&self) -> Result<(), CoreError> {
        self.restored.store(false, Ordering::Relaxed);
        let device_id = find_device(&self.api, &self.device_name).await?;
        self.api
            .transfer_playback(&device_id, AfterTransfer::Play)
            .await?;
        Ok(())
    }

    async fn resume(&self) -> Result<(), CoreError> {
        // Media keys aren't disabled like the UI's button: hold their press until it's safe.
        let _ = self.state().wait_for(|s| !s.restoring).await;

        if self.restored.swap(false, Ordering::Relaxed) {
            return self.resume_restored();
        }
        Ok(self.engine.resume()?)
    }

    async fn pause(&self) -> Result<(), CoreError> {
        Ok(self.engine.pause()?)
    }

    async fn next(&self) -> Result<(), CoreError> {
        self.restored.store(false, Ordering::Relaxed);
        Ok(self.engine.next()?)
    }

    async fn prev(&self) -> Result<(), CoreError> {
        self.restored.store(false, Ordering::Relaxed);
        Ok(self.engine.prev()?)
    }

    async fn seek(&self, position_ms: u32) -> Result<(), CoreError> {
        Ok(self.engine.seek(position_ms)?)
    }

    async fn set_volume(&self, percent: u8) -> Result<(), CoreError> {
        Ok(self.engine.set_volume(percent)?)
    }

    fn shutdown(&self) -> Result<(), CoreError> {
        // Before stopping Soloist, which resets the state.
        if let Some(point) = ResumePoint::of(&self.state.borrow())
            && let Err(e) = point.save(&self.resume_file)
        {
            log::warn!("could not save the resume point: {e}");
        }
        Ok(self.engine.shutdown()?)
    }
}

/// Our Soloist device's Web API id, found by name. Listed only once paired.
async fn find_device(api: &WebApi, name: &str) -> Result<String, CoreError> {
    for attempt in 1..=DEVICE_LOOKUP_TRIES {
        let devices = api.devices().await?;
        if let Some(id) = devices
            .into_iter()
            .find(|d| d.name == name)
            .and_then(|d| d.id)
        {
            return Ok(id);
        }

        if attempt < DEVICE_LOOKUP_TRIES {
            tokio::time::sleep(DEVICE_LOOKUP_DELAY).await;
        }
    }
    Err(CoreError::DeviceNotFound(name.to_string()))
}

/// After a real quit, the new Soloist starts empty: pull the last session over, paused.
/// Skipped when another device is playing right now (never steal a phone's playback).
async fn restore_session(
    api: &WebApi,
    device_name: &str,
    mut state: watch::Receiver<PlayerState>,
) -> Result<(), CoreError> {
    // Unpaired devices can't receive a transfer. The guard must not live across an await.
    let settled = |s: &PlayerState| matches!(s.device, DeviceStatus::Ready | DeviceStatus::Offline);
    let can_restore = match state.wait_for(settled).await {
        Ok(s) => s.device == DeviceStatus::Ready && s.track.is_none(),
        Err(_) => return Ok(()),
    };
    if !can_restore {
        return Ok(());
    }

    let transfer = transfer_session(api, device_name, state);
    match tokio::time::timeout(RESTORE_TIMEOUT, transfer).await {
        Ok(result) => result,
        Err(_) => {
            log::info!("restoring the previous session timed out");
            Ok(())
        }
    }
}

/// Done once Soloist is the active device, ready for commands.
async fn transfer_session(
    api: &WebApi,
    device_name: &str,
    mut state: watch::Receiver<PlayerState>,
) -> Result<(), CoreError> {
    let playing_elsewhere = api.playback().await?.is_some_and(|p| p.is_playing);
    if playing_elsewhere {
        return Ok(());
    }

    let device_id = find_device(api, device_name).await?;
    api.transfer_playback(&device_id, AfterTransfer::Pause)
        .await?;
    let _ = state.wait_for(|s| !s.elsewhere).await;
    Ok(())
}

/// Folds engine events into the watched state until the engine goes away.
/// `resume_point` corrects the restored position until playback starts.
fn track_state(
    mut events: tokio::sync::broadcast::Receiver<EngineEvent>,
    tx: Arc<watch::Sender<PlayerState>>,
    mut resume_point: Option<ResumePoint>,
) {
    tokio::spawn(async move {
        loop {
            let event = match events.recv().await {
                Ok(e) => e,
                // Missed a few events under load: the next ones resync the state.
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => break,
            };

            tx.send_modify(|state| {
                apply(state, event);
                if let Some(point) = &resume_point {
                    point.apply(state);
                }
            });

            let started = matches!(
                tx.borrow().status,
                PlayStatus::Playing | PlayStatus::Loading
            );
            if started {
                resume_point = None;
            }
        }
    });
}

fn apply(state: &mut PlayerState, event: EngineEvent) {
    match event {
        EngineEvent::Auth { logged_in } => {
            state.device = match logged_in {
                true => DeviceStatus::Ready,
                false => DeviceStatus::Unpaired,
            };
            // "requires authentication" errors are stale once paired.
            state.error = None;
        }
        EngineEvent::Active { is_active } => state.elsewhere = !is_active,
        EngineEvent::TrackChanged(t) => {
            state.position_ms = 0;
            state.position_at_ms = now_ms();
            state.track = Some(now_playing(t));
        }
        EngineEvent::Queue(entries) => state.queue = entries.into_iter().map(queue_item).collect(),
        EngineEvent::Status(status) => state.status = play_status(status),
        EngineEvent::Position {
            position_ms,
            timestamp_ms,
            speed,
        } => {
            // Keep Soloist's anchor as-is; readers extrapolate with `position_now`.
            state.position_ms = position_ms;
            state.position_at_ms = timestamp_ms;
            state.position_speed = speed;
        }
        EngineEvent::Volume { percent } => state.volume = percent,
        EngineEvent::CommandFailed { message } => {
            log::warn!("player rejected command: {message}");
            state.error = Some(message);
        }
        EngineEvent::Exited { reason } => {
            state.device = DeviceStatus::Offline;
            state.restoring = false;
            state.status = PlayStatus::Stopped;
            state.error = Some(reason);
        }
    }
}

fn now_playing(t: TrackInfo) -> NowPlaying {
    NowPlaying {
        artists: t
            .artists
            .iter()
            .map(|a| playing_ref(a, ItemKind::Artist))
            .collect(),
        album: t.album.as_ref().map(|a| playing_ref(a, ItemKind::Album)),
        uri: t.uri,
        name: t.name,
        image: t.cover_url,
        duration_ms: t.duration_ms,
    }
}

/// Unknown sources count as user-queued: shown, never mislabeled as autoplay.
fn queue_item(q: QueuedTrack) -> QueueItem {
    let source = match q.source {
        engine::QueueSource::Context => QueueSource::Context,
        engine::QueueSource::Autoplay => QueueSource::Autoplay,
        engine::QueueSource::Queue | engine::QueueSource::Unknown => QueueSource::Queue,
    };

    QueueItem {
        uid: q.uid,
        source,
        track: now_playing(q.track),
    }
}

/// Keeps the id only for the expected kind: `spotify:artist:abc` → `abc`.
fn playing_ref(entity: &EntityRef, kind: ItemKind) -> PlayingRef {
    let id = entity
        .uri
        .as_deref()
        .filter(|uri| kind_of(uri).is_ok_and(|k| k == kind))
        .map(|uri| id_of(uri).to_string());

    PlayingRef {
        id,
        name: entity.name.clone(),
    }
}

fn play_status(status: Status) -> PlayStatus {
    match status {
        Status::Playing => PlayStatus::Playing,
        Status::Paused => PlayStatus::Paused,
        Status::Buffering => PlayStatus::Loading,
        Status::Idle | Status::Unknown => PlayStatus::Stopped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_extrapolates_from_anchor() {
        let mut state = PlayerState::default();
        let anchor = EngineEvent::Position {
            position_ms: 45_000,
            timestamp_ms: now_ms() - 10_000,
            speed: 1.0,
        };
        apply(&mut state, anchor);
        assert!((55_000..56_000).contains(&state.position_now()));

        // Paused: speed 0, position stays put however old the anchor.
        state.position_speed = 0.0;
        assert_eq!(state.position_now(), 45_000);
    }

    #[test]
    fn pairing_moves_device_to_ready() {
        let mut state = PlayerState::default();
        apply(&mut state, EngineEvent::Auth { logged_in: false });
        assert_eq!(state.device, DeviceStatus::Unpaired);

        apply(&mut state, EngineEvent::Auth { logged_in: true });
        assert_eq!(state.device, DeviceStatus::Ready);
    }

    #[test]
    fn losing_the_active_device_marks_elsewhere() {
        let mut state = PlayerState::default();
        apply(&mut state, EngineEvent::Active { is_active: false });
        assert!(state.elsewhere);

        apply(&mut state, EngineEvent::Active { is_active: true });
        assert!(!state.elsewhere);
    }
}
