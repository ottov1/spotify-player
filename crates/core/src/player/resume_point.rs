//! Where playback stopped at quit, kept by us: after a restart Soloist restores the right track
//! but reports its position as ~0.
//!
//!   quit ──save──► resume_point.json ──take──► next start ──apply──► paused `PlayerState`

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::domain::{DeviceStatus, PlayStatus, PlayerState};

/// Restored positions below this are Soloist's bogus ones, e.g. 216 ms for a track left at 1:29.
const LOST_POSITION_MAX_MS: u32 = 1_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct ResumePoint {
    track_uri: String,
    position_ms: u32,
}

impl ResumePoint {
    /// None when there is nothing of ours to resume: no track, or another device has playback.
    pub(super) fn of(state: &PlayerState) -> Option<Self> {
        if state.device != DeviceStatus::Ready || state.elsewhere {
            return None;
        }

        let track = state.track.as_ref()?;
        Some(Self {
            track_uri: track.uri.clone(),
            position_ms: state.position_now(),
        })
    }

    pub(super) fn save(&self, path: &Path) -> std::io::Result<()> {
        std::fs::write(path, serde_json::to_string(self)?)
    }

    /// Reads and deletes the file: a point is good for one start only.
    pub(super) fn take(path: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(path).ok()?;
        if let Err(e) = std::fs::remove_file(path) {
            log::warn!("could not remove the resume point: {e}");
        }
        serde_json::from_str(&text).ok()
    }

    /// Corrects a restored, still paused track. A real position (e.g. moved on by a phone) wins.
    pub(super) fn apply(&self, state: &mut PlayerState) {
        let same_track = state
            .track
            .as_ref()
            .is_some_and(|t| t.uri == self.track_uri);
        let lost = state.position_ms < LOST_POSITION_MAX_MS;
        if state.status == PlayStatus::Paused && same_track && lost {
            state.position_ms = self.position_ms;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::NowPlaying;

    const LEFT_AT_MS: u32 = 89_000;

    fn paused(uri: &str, position_ms: u32) -> PlayerState {
        PlayerState {
            device: DeviceStatus::Ready,
            status: PlayStatus::Paused,
            position_ms,
            track: Some(NowPlaying {
                uri: uri.into(),
                name: String::new(),
                artists: Vec::new(),
                album: None,
                image: None,
                duration_ms: 347_000,
            }),
            ..PlayerState::default()
        }
    }

    #[test]
    fn fills_in_only_a_lost_position() {
        let point = ResumePoint::of(&paused("t:1", LEFT_AT_MS)).unwrap();

        let mut lost = paused("t:1", 216);
        point.apply(&mut lost);
        assert_eq!(lost.position_ms, LEFT_AT_MS);

        for (uri, position_ms) in [("t:1", 120_000), ("t:2", 216)] {
            let mut untouched = paused(uri, position_ms);
            point.apply(&mut untouched);
            assert_eq!(untouched.position_ms, position_ms);
        }
    }

    #[test]
    fn other_devices_playback_is_not_saved() {
        let mut state = paused("t:1", LEFT_AT_MS);
        state.elsewhere = true;
        assert_eq!(ResumePoint::of(&state), None);
    }

    #[test]
    fn file_is_used_once() {
        let name = format!("core-resume-point-{}.json", std::process::id());
        let path = std::env::temp_dir().join(name);
        let point = ResumePoint::of(&paused("t:1", LEFT_AT_MS)).unwrap();

        point.save(&path).unwrap();
        assert_eq!(ResumePoint::take(&path), Some(point));
        assert_eq!(ResumePoint::take(&path), None);
    }
}
