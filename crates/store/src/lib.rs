//! Driver for local persistence: library cache (SQLite) and secrets (macOS Keychain).

mod library;
mod secrets;

pub use library::{CachedItem, ItemKind, LibraryDb, SortOrder};
pub use secrets::Secrets;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("keychain: {0}")]
    Keychain(#[from] keyring::Error),
}
