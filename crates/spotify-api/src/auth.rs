//! PKCE login against the user's own Spotify app (developer dashboard client ID).

use std::time::{Duration, Instant};

use librespot_oauth::{OAuthClient, OAuthClientBuilder, OAuthToken};

use crate::error::ApiError;

/// Library + follow read/write, starting playback on a device (album from a track),
/// and listening history.
const SCOPES: &[&str] = &[
    "user-library-read",
    "user-library-modify",
    "user-follow-read",
    "user-follow-modify",
    "user-read-playback-state",
    "user-modify-playback-state",
    "user-read-recently-played",
];

/// Refresh this long before expiry so in-flight requests don't hit a dead token.
const EXPIRY_MARGIN: Duration = Duration::from_secs(60);

const LOGIN_DONE_PAGE: &str = "Logged in. You can close this tab.";

/// Access token + the refresh token that outlives it.
#[derive(Debug, Clone)]
pub struct Token {
    access: String,
    refresh: String,
    expires_at: Instant,
    scopes: Vec<String>,
}

impl Token {
    pub fn refresh_token(&self) -> &str {
        &self.refresh
    }

    /// False when the grant predates a newly required scope: log in again.
    pub fn has_all_scopes(&self) -> bool {
        SCOPES.iter().all(|s| self.scopes.iter().any(|g| g == s))
    }

    pub(crate) fn access_token(&self) -> &str {
        &self.access
    }

    pub(crate) fn is_fresh(&self) -> bool {
        Instant::now() + EXPIRY_MARGIN < self.expires_at
    }

    /// Spotify may omit the refresh token on refresh: keep the previous one then.
    fn from_oauth(t: OAuthToken, previous_refresh: Option<&str>) -> Self {
        let refresh = match (t.refresh_token.is_empty(), previous_refresh) {
            (true, Some(prev)) => prev.to_string(),
            _ => t.refresh_token,
        };

        Self {
            access: t.access_token,
            refresh,
            expires_at: t.expires_at,
            scopes: t.scopes,
        }
    }
}

pub struct Authenticator {
    client: OAuthClient,
}

impl Authenticator {
    /// `redirect_uri` must be registered in the app's dashboard, e.g. `http://127.0.0.1:8888/callback`.
    pub fn new(client_id: &str, redirect_uri: &str) -> Result<Self, ApiError> {
        let client = OAuthClientBuilder::new(client_id, redirect_uri, SCOPES.to_vec())
            .open_in_browser()
            .with_custom_message(LOGIN_DONE_PAGE)
            .build()
            .map_err(|e| ApiError::Auth(e.to_string()))?;

        Ok(Self { client })
    }

    /// Opens the browser and waits for the loopback redirect.
    pub async fn login(&self) -> Result<Token, ApiError> {
        let t = self
            .client
            .get_access_token_async()
            .await
            .map_err(|e| ApiError::Auth(e.to_string()))?;

        Ok(Token::from_oauth(t, None))
    }

    pub async fn refresh(&self, refresh_token: &str) -> Result<Token, ApiError> {
        let t = self
            .client
            .refresh_token_async(refresh_token)
            .await
            .map_err(|e| ApiError::Auth(e.to_string()))?;

        Ok(Token::from_oauth(t, Some(refresh_token)))
    }
}
