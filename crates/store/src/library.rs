//! Library cache: saved albums and followed artists, with FTS5 prefix search.
//!
//! Items are opaque to the store: `data` is JSON owned by the caller. The store only
//! indexes `name` + `subtitle` for search and orders by `sort_key`.

use std::{path::Path, sync::Mutex};

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::StoreError;

const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS items (
        uri      TEXT PRIMARY KEY,
        kind     TEXT NOT NULL,
        name     TEXT NOT NULL,
        subtitle TEXT NOT NULL,
        sort_key TEXT NOT NULL,
        data     TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS items_kind ON items(kind, sort_key);
    CREATE VIRTUAL TABLE IF NOT EXISTS items_fts USING fts5(
        uri UNINDEXED, name, subtitle, tokenize = 'unicode61 remove_diacritics 2'
    );
";

const COLUMNS: &str = "uri, kind, name, subtitle, sort_key, data";

/// Best FTS matches first (`rank` is bm25: lower is better).
const SEARCH_SQL: &str = "
    SELECT i.uri, i.kind, i.name, i.subtitle, i.sort_key, i.data
    FROM items_fts f JOIN items i ON i.uri = f.uri
    WHERE items_fts MATCH ?1
    ORDER BY f.rank
    LIMIT ?2
";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ItemKind {
    Album,
    Artist,
}

impl ItemKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Album => "album",
            Self::Artist => "artist",
        }
    }

    fn parse(s: &str) -> Self {
        match s {
            "artist" => Self::Artist,
            _ => Self::Album,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum SortOrder {
    Ascending,
    Descending,
}

#[derive(Debug, Clone)]
pub struct CachedItem {
    pub uri: String,
    pub kind: ItemKind,
    pub name: String,
    /// Searchable secondary text, e.g. album artists.
    pub subtitle: String,
    /// e.g. `added_at` for albums, lowercase name for artists.
    pub sort_key: String,
    /// Caller-owned JSON.
    pub data: String,
}

/// `rusqlite::Connection` isn't `Sync`; the mutex makes the store shareable across tasks.
pub struct LibraryDb {
    conn: Mutex<Connection>,
}

impl LibraryDb {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let conn = Connection::open(path)?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Replaces every item of `kind` in one transaction (full library sync).
    pub fn replace(&self, kind: ItemKind, items: &[CachedItem]) -> Result<(), StoreError> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;

        tx.execute(
            "DELETE FROM items_fts WHERE uri IN (SELECT uri FROM items WHERE kind = ?1)",
            [kind.as_str()],
        )?;
        tx.execute("DELETE FROM items WHERE kind = ?1", [kind.as_str()])?;
        for item in items {
            insert(&tx, item)?;
        }

        tx.commit()?;
        Ok(())
    }

    pub fn upsert(&self, item: &CachedItem) -> Result<(), StoreError> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;

        delete(&tx, &item.uri)?;
        insert(&tx, item)?;

        tx.commit()?;
        Ok(())
    }

    pub fn remove(&self, uri: &str) -> Result<(), StoreError> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;

        delete(&tx, uri)?;

        tx.commit()?;
        Ok(())
    }

    pub fn contains(&self, uri: &str) -> Result<bool, StoreError> {
        let found = self
            .lock()
            .query_row("SELECT 1 FROM items WHERE uri = ?1", [uri], |_| Ok(()))
            .optional()?;
        Ok(found.is_some())
    }

    pub fn list(&self, kind: ItemKind, order: SortOrder) -> Result<Vec<CachedItem>, StoreError> {
        let direction = match order {
            SortOrder::Ascending => "ASC",
            SortOrder::Descending => "DESC",
        };
        let sql =
            format!("SELECT {COLUMNS} FROM items WHERE kind = ?1 ORDER BY sort_key {direction}");

        let conn = self.lock();
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([kind.as_str()], row_to_item)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Prefix search over names and subtitles: "radio ok" matches "Radiohead – OK Computer".
    pub fn search(&self, query: &str, limit: u32) -> Result<Vec<CachedItem>, StoreError> {
        let Some(fts_query) = prefix_query(query) else {
            return Ok(Vec::new());
        };

        let conn = self.lock();
        let mut stmt = conn.prepare(SEARCH_SQL)?;
        let rows = stmt.query_map(params![fts_query, limit], row_to_item)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// A poisoned mutex only means another thread panicked mid-query; SQLite stays consistent.
    fn lock(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn insert(conn: &Connection, item: &CachedItem) -> rusqlite::Result<()> {
    conn.execute(
        &format!("INSERT INTO items ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6)"),
        params![
            item.uri,
            item.kind.as_str(),
            item.name,
            item.subtitle,
            item.sort_key,
            item.data
        ],
    )?;
    conn.execute(
        "INSERT INTO items_fts (uri, name, subtitle) VALUES (?1, ?2, ?3)",
        params![item.uri, item.name, item.subtitle],
    )?;
    Ok(())
}

fn delete(conn: &Connection, uri: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM items_fts WHERE uri = ?1", [uri])?;
    conn.execute("DELETE FROM items WHERE uri = ?1", [uri])?;
    Ok(())
}

fn row_to_item(row: &Row) -> rusqlite::Result<CachedItem> {
    Ok(CachedItem {
        uri: row.get(0)?,
        kind: ItemKind::parse(&row.get::<_, String>(1)?),
        name: row.get(2)?,
        subtitle: row.get(3)?,
        sort_key: row.get(4)?,
        data: row.get(5)?,
    })
}

/// `radio "ok` → `"radio"* """ok"*`: each word quoted (escaping quotes) and prefix-matched.
fn prefix_query(query: &str) -> Option<String> {
    let terms: Vec<String> = query
        .split_whitespace()
        .map(|w| format!("\"{}\"*", w.replace('"', "\"\"")))
        .collect();

    (!terms.is_empty()).then(|| terms.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn album(uri: &str, name: &str, artist: &str, added: &str) -> CachedItem {
        CachedItem {
            uri: uri.into(),
            kind: ItemKind::Album,
            name: name.into(),
            subtitle: artist.into(),
            sort_key: added.into(),
            data: "{}".into(),
        }
    }

    fn memory_db() -> LibraryDb {
        LibraryDb::open(Path::new(":memory:")).unwrap()
    }

    #[test]
    fn prefix_search_matches_name_and_subtitle() {
        let db = memory_db();
        db.replace(
            ItemKind::Album,
            &[
                album("a:1", "OK Computer", "Radiohead", "2024"),
                album("a:2", "Kid A", "Radiohead", "2025"),
                album("a:3", "Blue", "Joni Mitchell", "2023"),
            ],
        )
        .unwrap();

        let hits = db.search("radio ok", 10).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].uri, "a:1");

        assert_eq!(db.search("radiohead", 10).unwrap().len(), 2);
        assert!(db.search("   ", 10).unwrap().is_empty());
    }

    #[test]
    fn remove_drops_item_from_list_and_index() {
        let db = memory_db();
        db.upsert(&album("a:1", "Blue", "Joni Mitchell", "2023"))
            .unwrap();
        db.remove("a:1").unwrap();

        assert!(!db.contains("a:1").unwrap());
        assert!(db.search("blue", 10).unwrap().is_empty());
    }

    #[test]
    fn list_respects_sort_order() {
        let db = memory_db();
        db.replace(
            ItemKind::Album,
            &[
                album("a:1", "Old", "X", "2020"),
                album("a:2", "New", "X", "2025"),
            ],
        )
        .unwrap();

        let newest_first = db.list(ItemKind::Album, SortOrder::Descending).unwrap();
        assert_eq!(newest_first[0].uri, "a:2");
    }

    #[test]
    fn quotes_in_query_are_escaped() {
        assert_eq!(prefix_query(r#"say "hi"#).unwrap(), r#""say"* """hi"*"#);
    }
}
