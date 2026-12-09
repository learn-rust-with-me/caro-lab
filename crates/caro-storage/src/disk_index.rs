//! Rebuildable, private SQLite scratch index. JSONL remains authoritative.
use super::bounded_io;
use rusqlite::{params, Connection, OptionalExtension};
use std::{cell::Cell, io, path::Path};
fn err(e: rusqlite::Error) -> io::Error {
    io::Error::other(e)
}
pub struct DiskIndex {
    db: Connection,
    writes: Cell<u32>,
}
impl DiskIndex {
    pub fn open(path: &Path) -> io::Result<Self> {
        super::path_guard::prepare_sqlite(path)?;
        let db = Connection::open(path).map_err(err)?;
        db.execute_batch("PRAGMA cache_size=-4096; PRAGMA temp_store=FILE; CREATE TABLE IF NOT EXISTS keys (scope TEXT NOT NULL, key TEXT NOT NULL, PRIMARY KEY(scope,key)) WITHOUT ROWID; DELETE FROM keys; CREATE TABLE IF NOT EXISTS event_payloads (scope TEXT NOT NULL, key TEXT NOT NULL, location TEXT NOT NULL, payload TEXT NOT NULL, conflict INTEGER NOT NULL DEFAULT 0, PRIMARY KEY(scope,key)) WITHOUT ROWID; DELETE FROM event_payloads; BEGIN IMMEDIATE;").map_err(err)?;
        Ok(Self {
            db,
            writes: Cell::new(0),
        })
    }
    pub fn insert(&self, scope: &str, key: &str) -> io::Result<bool> {
        let added = self
            .db
            .execute(
                "INSERT OR IGNORE INTO keys(scope,key) VALUES (?1,?2)",
                params![scope, key],
            )
            .map_err(err)?
            == 1;
        self.writes.set(self.writes.get() + 1);
        if self.writes.get() >= 1024 {
            self.flush()?;
        }
        Ok(added)
    }
    pub fn contains(&self, scope: &str, key: &str) -> io::Result<bool> {
        self.db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM keys WHERE scope=?1 AND key=?2)",
                params![scope, key],
                |r| r.get(0),
            )
            .map_err(err)
    }
    /// Retain the first payload and flag repeated physical records.
    pub fn remember_payload(
        &self,
        scope: &str,
        key: &str,
        location: &str,
        payload: &str,
    ) -> io::Result<()> {
        if payload.len() >= crate::MAX_JSONL_BYTES || location.len() > crate::MAX_JSONL_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Oversized scratch index payload",
            ));
        }
        self.db.execute("INSERT INTO event_payloads(scope,key,location,payload) VALUES (?1,?2,?3,?4) ON CONFLICT(scope,key) DO UPDATE SET conflict=1", params![scope,key,location,payload]).map_err(err)?;
        self.writes.set(self.writes.get() + 1);
        if self.writes.get() >= 1024 {
            self.flush()?;
        }
        Ok(())
    }
    pub fn payload(&self, scope: &str, key: &str) -> io::Result<Option<(String, String, bool)>> {
        self.db
            .query_row(
                "SELECT location,payload,conflict FROM event_payloads WHERE scope=?1 AND key=?2",
                params![scope, key],
                |r| {
                    Ok((
                        bounded_io::sqlite_text(r, 0, crate::MAX_JSONL_BYTES)?,
                        bounded_io::sqlite_text(r, 1, crate::MAX_JSONL_BYTES - 1)?,
                        r.get(2)?,
                    ))
                },
            )
            .optional()
            .map_err(err)
    }
    pub fn flush(&self) -> io::Result<()> {
        self.db
            .execute_batch("COMMIT; BEGIN IMMEDIATE;")
            .map_err(err)?;
        self.writes.set(0);
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scratch_index_rejects_oversized_payloads_before_and_after_insertion() {
        let dir = std::env::temp_dir().join(crate::test_id());
        let path = dir.join("index.sqlite");
        let d = DiskIndex::open(&path).unwrap();
        let huge = "x".repeat(crate::MAX_JSONL_BYTES);
        assert!(d.remember_payload("a", "x", "day", &huge).is_err());
        assert!(d.payload("a", "x").unwrap().is_none());
        d.remember_payload("a", "x", "day", "{}").unwrap();
        d.db
            .execute("UPDATE event_payloads SET payload=?1", [&huge])
            .unwrap();
        assert!(d.payload("a", "x").is_err());
        drop(d);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn scopes_and_rebuild() {
        let dir = std::env::temp_dir().join(crate::test_id());
        let path = dir.join("index.sqlite");
        {
            let d = DiskIndex::open(&path).unwrap();
            assert!(d.insert("a", "x").unwrap());
            assert!(!d.insert("a", "x").unwrap());
            assert!(d.insert("b", "x").unwrap());
            assert!(d.contains("a", "x").unwrap());
            d.flush().unwrap();
        }
        {
            let d = DiskIndex::open(&path).unwrap();
            assert!(!d.contains("a", "x").unwrap());
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
