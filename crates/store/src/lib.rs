//! Driver for local persistence: library cache (SQLite) and secrets (private file).

mod library;
mod secrets;

pub use library::{CachedItem, ItemKind, LibraryDb, SortOrder};
pub use secrets::Secrets;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("secret file: {0}")]
    Io(#[from] std::io::Error),
}
