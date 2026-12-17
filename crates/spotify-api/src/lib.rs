//! Driver for the Spotify Web API: auth, HTTP, and raw response types.
//!
//! Exposes Spotify's JSON shapes as-is. Mapping to domain types happens in `player-core`.

mod auth;
mod catalog;
mod client;
mod error;
mod library;
mod model;
mod player;

pub use auth::{Authenticator, Token};
pub use catalog::{ARTIST_ALBUMS_PAGE_SIZE, SEARCH_MAX_RESULTS, SEARCH_PAGE_SIZE};
pub use client::{TokenCallback, WebApi};
pub use error::ApiError;
pub use model::*;
pub use player::AfterTransfer;
