//! Player endpoints: only what the local engine can't do itself (start a context at a track).

use serde::Serialize;

use crate::{
    client::WebApi,
    error::ApiError,
    model::{CursorPage, Device, Devices, PlayHistory, Playback},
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
        device_id: &str,
        context_uri: &str,
        track_uri: Option<&str>,
    ) -> Result<(), ApiError> {
        let body = PlayBody {
            context_uri,
            offset: track_uri.map(|uri| Offset { uri }),
        };
        let query = [("device_id", device_id.to_string())];
        self.put_json("/me/player/play", &query, &body).await
    }
}
