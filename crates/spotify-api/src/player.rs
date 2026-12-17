//! Player endpoints: remote control of any Spotify Connect device, plus what the local
//! engine can't do itself (start a context at a track). `device_id: None` targets the
//! active device.

use reqwest::Method;
use serde::Serialize;

use crate::{
    client::WebApi,
    error::ApiError,
    model::{CursorPage, Device, Devices, PlayHistory, Playback, Queue},
};

/// Recently played returns at most 50 per request.
const RECENTLY_PLAYED_MAX: u32 = 50;

/// Whether a transferred session keeps playing on the new device.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AfterTransfer {
    Pause,
    Play,
}

#[derive(Serialize)]
struct TransferBody<'a> {
    device_ids: [&'a str; 1],
    play: bool,
}

#[derive(Serialize)]
struct PlayBody<'a> {
    context_uri: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    offset: Option<Offset<'a>>,
}

#[derive(Serialize)]
struct Offset<'a> {
    uri: &'a str,
}

impl WebApi {
    /// None when no device is active (Spotify answers 204).
    pub async fn playback(&self) -> Result<Option<Playback>, ApiError> {
        self.get_optional("/me/player", &[]).await
    }

    /// Moves the current session (track, position, queue) to `device_id`.
    pub async fn transfer_playback(
        &self,
        device_id: &str,
        after: AfterTransfer,
    ) -> Result<(), ApiError> {
        let body = TransferBody {
            device_ids: [device_id],
            play: after == AfterTransfer::Play,
        };
        self.put_json("/me/player", &[], &body).await
    }

    /// Newest first, across all devices. Spotify adds a track after ~30 s of play.
    pub async fn recently_played(&self) -> Result<Vec<PlayHistory>, ApiError> {
        let query = [("limit", RECENTLY_PLAYED_MAX.to_string())];
        let page: CursorPage<PlayHistory> = self.get("/me/player/recently-played", &query).await?;
        Ok(page.items)
    }

    pub async fn devices(&self) -> Result<Vec<Device>, ApiError> {
        let resp: Devices = self.get("/me/player/devices", &[]).await?;
        Ok(resp.devices)
    }

    /// Plays `context_uri` (album) on a device, from `track_uri` when given.
    pub async fn start_playback(
        &self,
        device_id: Option<&str>,
        context_uri: &str,
        track_uri: Option<&str>,
    ) -> Result<(), ApiError> {
        let body = PlayBody {
            context_uri,
            offset: track_uri.map(|uri| Offset { uri }),
        };
        self.put_json("/me/player/play", &device_query(device_id), &body)
            .await
    }

    /// Up next on the active device.
    pub async fn queue(&self) -> Result<Queue, ApiError> {
        self.get("/me/player/queue", &[]).await
    }

    /// Continues whatever the session was playing.
    pub async fn resume_playback(&self, device_id: Option<&str>) -> Result<(), ApiError> {
        let query = device_query(device_id);
        self.call(Method::PUT, "/me/player/play", &query).await
    }

    pub async fn pause_playback(&self, device_id: Option<&str>) -> Result<(), ApiError> {
        let query = device_query(device_id);
        self.call(Method::PUT, "/me/player/pause", &query).await
    }

    pub async fn skip_next(&self, device_id: Option<&str>) -> Result<(), ApiError> {
        let query = device_query(device_id);
        self.call(Method::POST, "/me/player/next", &query).await
    }

    pub async fn skip_previous(&self, device_id: Option<&str>) -> Result<(), ApiError> {
        let query = device_query(device_id);
        self.call(Method::POST, "/me/player/previous", &query).await
    }

    pub async fn seek_to(&self, position_ms: u32, device_id: Option<&str>) -> Result<(), ApiError> {
        let mut query = device_query(device_id);
        query.push(("position_ms", position_ms.to_string()));
        self.call(Method::PUT, "/me/player/seek", &query).await
    }

    /// 0–100.
    pub async fn set_volume(&self, percent: u8, device_id: Option<&str>) -> Result<(), ApiError> {
        let mut query = device_query(device_id);
        query.push(("volume_percent", percent.to_string()));
        self.call(Method::PUT, "/me/player/volume", &query).await
    }
}

/// `?device_id=…` when targeting a specific device, else nothing (the active one).
fn device_query(device_id: Option<&str>) -> Vec<(&'static str, String)> {
    device_id
        .map(|id| ("device_id", id.to_string()))
        .into_iter()
        .collect()
}
