//! Authenticated HTTP client: token refresh, 401 retry, 429 back-off.
//!
//!   request ──► fresh token? ──no──► refresh ──► persist via callback
//!                    │
//!                    ▼
//!                  send ──► 429 ──► sleep(Retry-After) ──► send again
//!                    │
//!                    └────► 401 ──► force refresh ──► send again (once)

use std::time::Duration;

use reqwest::{Method, Response, StatusCode};
use serde::{Serialize, de::DeserializeOwned};
use tokio::sync::Mutex;

use crate::{
    auth::{Authenticator, Token},
    error::ApiError,
};

const BASE_URL: &str = "https://api.spotify.com/v1";

/// 429 retries before giving up.
const MAX_RATE_LIMIT_RETRIES: u32 = 3;

/// Used when a 429 arrives without a Retry-After header.
const DEFAULT_RETRY_AFTER: Duration = Duration::from_secs(2);

/// Called with the new refresh token whenever it changes, so callers can persist it.
pub type TokenCallback = Box<dyn Fn(&str) + Send + Sync>;

/// Query parameters as owned pairs: `[("limit", "50".into())]`.
pub(crate) type Query = [(&'static str, String)];

pub struct WebApi {
    http: reqwest::Client,
    auth: Authenticator,
    token: Mutex<Token>,
    on_token: TokenCallback,
}

/// Whether a stale-looking token is refreshed before sending.
#[derive(Clone, Copy, PartialEq)]
enum Refresh {
    IfExpired,
    Always,
}

impl WebApi {
    pub fn new(auth: Authenticator, token: Token, on_token: TokenCallback) -> Self {
        Self {
            http: reqwest::Client::new(),
            auth,
            token: Mutex::new(token),
            on_token,
        }
    }

    pub(crate) async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &Query,
    ) -> Result<T, ApiError> {
        let resp = self.send(Method::GET, path, query, None).await?;
        Ok(resp.json().await?)
    }

    /// For endpoints that answer 204 No Content when there's nothing (e.g. no active player).
    pub(crate) async fn get_optional<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &Query,
    ) -> Result<Option<T>, ApiError> {
        let resp = self.send(Method::GET, path, query, None).await?;
        if resp.status() == StatusCode::NO_CONTENT {
            return Ok(None);
        }
        Ok(Some(resp.json().await?))
    }

    /// For endpoints whose response body we ignore (PUT/DELETE on the library).
    pub(crate) async fn call(
        &self,
        method: Method,
        path: &str,
        query: &Query,
    ) -> Result<(), ApiError> {
        self.send(method, path, query, None).await.map(drop)
    }

    /// PUT with a JSON body, response ignored (player commands).
    pub(crate) async fn put_json(
        &self,
        path: &str,
        query: &Query,
        body: &impl Serialize,
    ) -> Result<(), ApiError> {
        let body = serde_json::to_value(body).expect("request bodies always serialize");
        self.send(Method::PUT, path, query, Some(&body))
            .await
            .map(drop)
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        query: &Query,
        body: Option<&serde_json::Value>,
    ) -> Result<Response, ApiError> {
        let url = format!("{BASE_URL}{path}");
        let mut refresh = Refresh::IfExpired;
        let mut rate_limit_hits = 0;

        loop {
            let token = self.access_token(refresh).await?;
            let mut request = self
                .http
                .request(method.clone(), &url)
                .query(query)
                .bearer_auth(&token);
            if let Some(body) = body {
                request = request.json(body);
            }
            let resp = request.send().await?;

            // Expired early or revoked: refresh once, then treat a second 401 as fatal.
            if resp.status() == StatusCode::UNAUTHORIZED && refresh == Refresh::IfExpired {
                refresh = Refresh::Always;
                continue;
            }

            if resp.status() == StatusCode::TOO_MANY_REQUESTS {
                rate_limit_hits += 1;
                if rate_limit_hits > MAX_RATE_LIMIT_RETRIES {
                    return Err(ApiError::RateLimited(MAX_RATE_LIMIT_RETRIES));
                }

                let wait = retry_after(&resp);
                log::warn!("429 on {path}, waiting {wait:?}");
                tokio::time::sleep(wait).await;
                continue;
            }

            if !resp.status().is_success() {
                let status = resp.status().as_u16();
                let body = resp.text().await.unwrap_or_default();
                return Err(ApiError::Status { status, body });
            }

            return Ok(resp);
        }
    }

    /// Returns a usable access token, refreshing (and persisting) it when needed.
    async fn access_token(&self, refresh: Refresh) -> Result<String, ApiError> {
        let mut token = self.token.lock().await;
        if refresh == Refresh::IfExpired && token.is_fresh() {
            return Ok(token.access_token().to_string());
        }

        let renewed = self.auth.refresh(token.refresh_token()).await?;
        if renewed.refresh_token() != token.refresh_token() {
            (self.on_token)(renewed.refresh_token());
        }

        *token = renewed;
        Ok(token.access_token().to_string())
    }
}

/// Retry-After is in seconds, e.g. `Retry-After: 5`.
fn retry_after(resp: &Response) -> Duration {
    resp.headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .map(Duration::from_secs)
        .unwrap_or(DEFAULT_RETRY_AFTER)
}
