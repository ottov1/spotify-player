use thiserror::Error;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("OAuth failed: {0}")]
    Auth(String),

    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("Spotify returned {status}: {body}")]
    Status { status: u16, body: String },

    #[error("rate limited, gave up after {0} retries")]
    RateLimited(u32),
}
