//! Rebuildable, private SQLite scratch index. JSONL remains authoritative.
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
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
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
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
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
