//! Remembers the device volume between Soloist runs (Soloist itself always starts at its default).

use std::path::Path;

/// Ours, next to Soloist's own files in its data dir.
const VOLUME_FILE: &str = "last_volume";

/// Used until the user changes the volume once.
const DEFAULT_VOLUME: u8 = 100;

const VOLUME_MAX: u8 = 100;

pub(crate) fn load(data_dir: &Path) -> u8 {
    std::fs::read_to_string(data_dir.join(VOLUME_FILE))
        .ok()
        .and_then(|s| s.trim().parse::<u8>().ok())
        .map(|v| v.min(VOLUME_MAX))
        .unwrap_or(DEFAULT_VOLUME)
}

pub(crate) fn save(data_dir: &Path, percent: u8) {
    if let Err(e) = std::fs::write(data_dir.join(VOLUME_FILE), percent.to_string()) {
        log::warn!("could not save volume: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_defaults() {
        let dir = std::env::temp_dir().join(format!("engine-volume-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(load(&dir), DEFAULT_VOLUME);

        save(&dir, 35);
        assert_eq!(load(&dir), 35);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
