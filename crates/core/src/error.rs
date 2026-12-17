use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("config: {0}")]
    Config(String),

    #[error(transparent)]
    Api(#[from] spotify_api::ApiError),

    #[error(transparent)]
    Engine(#[from] engine::EngineError),

    #[error(transparent)]
    Store(#[from] store::StoreError),

    #[error(transparent)]
    Wiki(#[from] wiki::WikiError),

    #[error("cache data corrupt: {0}")]
    Json(#[from] serde_json::Error),

    #[error("io: {0}")]
    Io(#[from] std::io::Error),

    #[error("not an album or artist URI: {0}")]
    InvalidUri(String),

    #[error("playback is disabled in this mode")]
    PlaybackDisabled,

    #[error("player not visible to Spotify yet: pick \"{0}\" once in a Spotify app's device list")]
    DeviceNotFound(String),

    #[error("no Spotify device is open: start Spotify on a phone, speaker or computer")]
    NoDevice,
}
