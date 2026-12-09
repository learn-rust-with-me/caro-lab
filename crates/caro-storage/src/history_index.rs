//! Rebuildable history catalog; callers hold the project lock during rebuild.
use super::{bounded_io, data_transfer, path_guard};
use rusqlite::{params, Connection};
use serde_json::Value;
use std::{io, path::Path};

const MAX_PAYLOAD: usize = crate::MAX_JSONL_BYTES - 1;
// GUI summary stores at most 64 complete match samples plus its counters.
const MAX_SUMMARY: usize = 65 * 1024 * 1024;

fn err(e: rusqlite::Error) -> io::Error {
    io::Error::other(e)
}
fn parse_record(payload: &str) -> io::Result<Value> {
    let value = serde_json::from_str(payload).map_err(io::Error::other)?;
    if !super::valid_record(&value) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid catalog record; rebuild from history",
        ));
    }
    Ok(value)
}

pub struct HistoryIndex {
    db: Connection,
}
impl HistoryIndex {
    pub fn rebuild(path: &Path, history: &Path) -> io::Result<Self> {
        Self::rebuild_checked(path, history, || Ok(()))
    }
    pub fn rebuild_checked(
        path: &Path,
        history: &Path,
        mut check: impl FnMut() -> io::Result<()>,
    ) -> io::Result<Self> {
        path_guard::directory(history)?;
        path_guard::prepare_sqlite(path)?;
        let mut db = Connection::open(path).map_err(err)?;
        db.execute_batch("PRAGMA cache_size=-4096; PRAGMA temp_store=FILE; CREATE TABLE IF NOT EXISTS records(seq INTEGER PRIMARY KEY, match_id TEXT UNIQUE, payload TEXT NOT NULL);").map_err(err)?;
        let tx = db.transaction().map_err(err)?;
        tx.execute("DELETE FROM records", []).map_err(err)?;
        tx.execute_batch("DROP TABLE IF EXISTS refresh_state; DROP TABLE IF EXISTS source_files; DROP TABLE IF EXISTS summary_cache;").map_err(err)?;
        // Deduplication is performed in SQLite, including IDs from older files.
        let mut visited = 0usize;
        super::visit_valid_indexed(
            history,
            |_| Ok(true),
            |v| {
                if visited.is_multiple_of(256) {
                    check()?;
                }
                visited += 1;
                let id = v["match_id"].as_str().filter(|s| !s.is_empty());
                let payload = bounded_io::encode_json(&v, MAX_PAYLOAD)?;
                tx.execute("INSERT INTO records(match_id,payload) VALUES (?1,?2) ON CONFLICT(match_id) DO NOTHING", params![id,payload]).map_err(err)?;
                Ok(())
            },
        )?;
        tx.commit().map_err(err)?;
        Ok(Self { db })
    }
    /// Incremental refresh for the application's append-only daily history.
    /// A changed older file, deletion, truncation or incomplete tail triggers a rebuild.
    pub fn refresh_checked(
        path: &Path,
        history: &Path,
        mut check: impl FnMut() -> io::Result<()>,
    ) -> io::Result<Self> {
        use std::fs;
        use std::io::{BufReader, Read, Seek, SeekFrom};
        check()?;
        path_guard::directory(history)?;
        path_guard::prepare_sqlite(path)?;
        let mut db = Connection::open(path).map_err(err)?;
        db.execute_batch("PRAGMA cache_size=-4096; PRAGMA temp_store=FILE; CREATE TABLE IF NOT EXISTS records(seq INTEGER PRIMARY KEY, match_id TEXT UNIQUE, payload TEXT NOT NULL); CREATE TABLE IF NOT EXISTS source_files(name TEXT PRIMARY KEY, bytes INTEGER NOT NULL, stamp TEXT NOT NULL, complete INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS refresh_state(version INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS summary_cache(name TEXT PRIMARY KEY, cursor INTEGER NOT NULL, payload TEXT NOT NULL);").map_err(err)?;
        let mut files = Vec::new();
        match fs::read_dir(history) {
            Ok(entries) => {
                for entry in entries {
                    let p = entry?.path();
                    if p.extension().and_then(|x| x.to_str()) != Some("jsonl") {
                        continue;
                    }
                    let name = p
                        .file_name()
                        .and_then(|x| x.to_str())
                        .ok_or_else(|| io::Error::other("Non-UTF8 history filename"))?
                        .to_owned();
                    let mut f = data_transfer::regular(&p)?;
                    let m = f.metadata()?;
                    let stamp = format!("{:?}", m.modified()?);
                    let len = i64::try_from(m.len()).map_err(io::Error::other)?;
                    let complete = if len == 0 {
                        true
                    } else {
                        f.seek(SeekFrom::End(-1))?;
                        let mut b = [0];
                        f.read_exact(&mut b)?;
                        b[0] == b'\n'
                    };
                    files.push((name, p, len, stamp, complete));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        files.sort_by(|a, b| a.0.cmp(&b.0));
        let old: Vec<(String, i64, String, bool)> = {
            let mut q = db
                .prepare("SELECT name,bytes,stamp,complete FROM source_files ORDER BY name")
                .map_err(err)?;
            let rows = q
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .map_err(err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(err)?
        };
        let initialized: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM refresh_state WHERE version=3)",
                [],
                |r| r.get(0),
            )
            .map_err(err)?;
        let incremental = initialized
            && old.len() <= files.len()
            && old.iter().enumerate().all(|(i, o)| {
                let n = &files[i];
                o.0 == n.0
                    && ((o.1 == n.2 && o.2 == n.3) || (i + 1 == old.len() && n.2 > o.1 && o.3))
            });
        let tx = db.transaction().map_err(err)?;
        if !incremental {
            tx.execute("DELETE FROM records", []).map_err(err)?;
            tx.execute("DELETE FROM summary_cache", []).map_err(err)?;
        }
        tx.execute("DELETE FROM source_files", []).map_err(err)?;
        let mut visited = 0usize;
        for (i, (name, p, len, stamp, complete)) in files.iter().enumerate() {
            check()?;
            let offset = if incremental {
                old.get(i).map_or(0, |o| o.1)
            } else {
                0
            };
            if offset < *len {
                let mut f = data_transfer::regular(p)?;
                f.seek(SeekFrom::Start(offset as u64))?;
                let mut reader = BufReader::new(f.take((*len - offset) as u64));
                let mut line = Vec::new();
                while bounded_io::line(&mut reader, &mut line)? {
                    if visited.is_multiple_of(256) {
                        check()?;
                    }
                    visited += 1;
                    if line.iter().all(|b| b.is_ascii_whitespace()) {
                        continue;
                    }
                    match serde_json::from_slice::<Value>(&line) {
                        Ok(v) if super::valid_record(&v) => {
                            let id = v["match_id"].as_str().filter(|s| !s.is_empty());
                            let payload = bounded_io::encode_json(&v, MAX_PAYLOAD)?;
                            tx.execute("INSERT INTO records(match_id,payload) VALUES (?1,?2) ON CONFLICT(match_id) DO NOTHING", params![id,payload]).map_err(err)?;
                        }
                        _ => eprintln!("Invalid history record preserved: {}", p.display()),
                    }
                }
            }
            path_guard::file(p)?;
            let m = fs::symlink_metadata(p)?;
            data_transfer::plain(&m)?;
            if m.len() != *len as u64 || format!("{:?}", m.modified()?) != *stamp {
                return Err(io::Error::other("History changed during refresh; retry"));
            }
            tx.execute(
                "INSERT INTO source_files VALUES (?1,?2,?3,?4)",
                params![name, len, stamp, complete],
            )
            .map_err(err)?;
        }
        check()?;
        tx.execute("DELETE FROM refresh_state", []).map_err(err)?;
        // v3 also revalidates canonical payload sizes before catalog publication.
        tx.execute("INSERT INTO refresh_state VALUES (3)", [])
            .map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(Self { db })
    }
    pub fn open(path: &Path) -> io::Result<Self> {
        path_guard::sqlite(path)?;
        let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(err)?;
        db.execute_batch("PRAGMA cache_size=-4096; PRAGMA temp_store=FILE;")
            .map_err(err)?;
        Ok(Self { db })
    }
    /// Fold only new rows. Cache and cursor are committed together; a full rebuild invalidates both.
    /// The caller must hold the project lock and use a new cache name when the fold changes.
    pub fn fold_cached<T: serde::Serialize + serde::de::DeserializeOwned>(
        &mut self,
        name: &str,
        initial: T,
        mut fold: impl FnMut(&mut T, Value) -> io::Result<()>,
    ) -> io::Result<T> {
        use rusqlite::OptionalExtension;
        self.db.execute_batch("CREATE TABLE IF NOT EXISTS summary_cache(name TEXT PRIMARY KEY, cursor INTEGER NOT NULL, payload TEXT NOT NULL);").map_err(err)?;
        let tx = self.db.transaction().map_err(err)?;
        let cached: Option<(i64, String)> = tx
            .query_row(
                "SELECT cursor,payload FROM summary_cache WHERE name=?1",
                [name],
                |r| Ok((r.get(0)?, bounded_io::sqlite_text(r, 1, MAX_SUMMARY)?)),
            )
            .optional()
            .map_err(err)?;
        let (mut cursor, mut state) = match cached {
            Some((c, p)) => (c, serde_json::from_str(&p).map_err(io::Error::other)?),
            None => (0, initial),
        };
        {
            let mut q = tx
                .prepare("SELECT seq,payload FROM records WHERE seq>?1 ORDER BY seq")
                .map_err(err)?;
            let mut rows = q.query([cursor]).map_err(err)?;
            while let Some(row) = rows.next().map_err(err)? {
                let seq: i64 = row.get(0).map_err(err)?;
                let payload = bounded_io::sqlite_text(row, 1, MAX_PAYLOAD).map_err(err)?;
                fold(&mut state, parse_record(&payload)?)?;
                cursor = seq;
            }
        }
        let payload = bounded_io::encode_json(&state, MAX_SUMMARY)?;
        tx.execute("INSERT INTO summary_cache(name,cursor,payload) VALUES (?1,?2,?3) ON CONFLICT(name) DO UPDATE SET cursor=excluded.cursor,payload=excluded.payload",params![name,cursor,payload]).map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(state)
    }
    pub fn visit(&self, mut f: impl FnMut(Value) -> io::Result<()>) -> io::Result<()> {
        let mut q = self
            .db
            .prepare("SELECT payload FROM records ORDER BY seq")
            .map_err(err)?;
        let mut rows = q.query([]).map_err(err)?;
        while let Some(row) = rows.next().map_err(err)? {
            let payload = bounded_io::sqlite_text(row, 0, MAX_PAYLOAD).map_err(err)?;
            f(parse_record(&payload)?)?;
        }
        Ok(())
    }
    /// The nearest newer records, returned newest first.
    pub fn previous(&self, after: i64, limit: usize) -> io::Result<Vec<(i64, Value)>> {
        let mut q = self
            .db
            .prepare("SELECT seq,payload FROM records WHERE seq > ?1 ORDER BY seq ASC LIMIT ?2")
            .map_err(err)?;
        let rows = q
            .query_map(params![after, limit.clamp(1, 100) as i64], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    bounded_io::sqlite_text(r, 1, MAX_PAYLOAD)?,
                ))
            })
            .map_err(err)?;
        let mut result: Vec<(i64, Value)> = rows
            .map(|row| {
                let (id, s) = row.map_err(err)?;
                Ok((id, parse_record(&s)?))
            })
            .collect::<io::Result<_>>()?;
        result.reverse();
        Ok(result)
    }
    pub fn count(&self) -> io::Result<u64> {
        let count: i64 = self
            .db
            .query_row("SELECT count(*) FROM records", [], |row| row.get(0))
            .map_err(err)?;
        u64::try_from(count).map_err(io::Error::other)
    }
    /// Keyset pagination. Return newest first, with exclusive cursor for next page.
    pub fn page(&self, before: Option<i64>, limit: usize) -> io::Result<Vec<(i64, Value)>> {
        let mut q = self
            .db
            .prepare("SELECT seq,payload FROM records WHERE seq < ?1 ORDER BY seq DESC LIMIT ?2")
            .map_err(err)?;
        let rows = q
            .query_map(
                params![before.unwrap_or(i64::MAX), limit.clamp(1, 100) as i64],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        bounded_io::sqlite_text(r, 1, MAX_PAYLOAD)?,
                    ))
                },
            )
            .map_err(err)?;
        rows.map(|row| {
            let (id, s) = row.map_err(err)?;
            Ok((id, parse_record(&s)?))
        })
        .collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pages_and_duplicates() {
        let dir = std::env::temp_dir().join(crate::test_id());
        let history = dir.join("history");
        for id in ["a", "b", "a", "c"] {
            crate::append(&history.join("2026-12-08.jsonl"), &serde_json::json!({"schema_version":1,"rule":"Free","winner":1,"reason":"board","moves":[0,30,1,32,2,34,3,36,4],"match_id":id})).unwrap();
        }
        let index = HistoryIndex::rebuild(&dir.join("catalog.sqlite"), &history).unwrap();
        assert_eq!(index.count().unwrap(), 3);
        let page = index.page(None, 2).unwrap();
        assert_eq!(page[0].1["match_id"], "c");
        assert_eq!(page[1].1["match_id"], "b");
        assert_eq!(
            index.page(Some(page[1].0), 2).unwrap()[0].1["match_id"],
            "a"
        );
        assert_eq!(index.previous(1, 2).unwrap()[0].1["match_id"], "c");
        drop(index);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn incremental_append_and_rebuild() {
        let dir = std::env::temp_dir().join(crate::test_id());
        let history = dir.join("history");
        let path = dir.join("catalog.sqlite");
        let daily = history.join("2026-12-08.jsonl");
        let record = |id: &str| serde_json::json!({"schema_version":1,"rule":"Free","winner":1,"reason":"board","moves":[0,30,1,32,2,34,3,36,4],"match_id":id});
        crate::append(&daily, &record("a")).unwrap();
        drop(HistoryIndex::refresh_checked(&path, &history, || Ok(())).unwrap());
        crate::append(&daily, &record("b")).unwrap();
        crate::append(&daily, &record("a")).unwrap();
        let idx = HistoryIndex::refresh_checked(&path, &history, || Ok(())).unwrap();
        assert_eq!(idx.count().unwrap(), 2);
        assert_eq!(idx.page(None, 2).unwrap()[0].1["match_id"], "b");
        drop(idx);
        std::fs::remove_file(&daily).unwrap();
        crate::append(&daily, &record("c")).unwrap();
        let idx = HistoryIndex::refresh_checked(&path, &history, || Ok(())).unwrap();
        assert_eq!(idx.count().unwrap(), 1);
        assert_eq!(idx.page(None, 1).unwrap()[0].1["match_id"], "c");
        drop(idx);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn cached_fold_append_rollback_and_rebuild() {
        let dir = std::env::temp_dir().join(crate::test_id());
        let history = dir.join("history");
        let path = dir.join("catalog.sqlite");
        let daily = history.join("2026-12-08.jsonl");
        let record = |id: &str| serde_json::json!({"schema_version":1,"rule":"Free","winner":1,"reason":"board","moves":[0,30,1,32,2,34,3,36,4],"match_id":id});
        crate::append(&daily, &record("a")).unwrap();
        let mut idx = HistoryIndex::refresh_checked(&path, &history, || Ok(())).unwrap();
        assert_eq!(
            idx.fold_cached("test", 0u64, |n, _| {
                *n += 1;
                Ok(())
            })
            .unwrap(),
            1
        );
        assert_eq!(
            idx.fold_cached("test", 0u64, |_, _| panic!("no new rows"))
                .unwrap(),
            1
        );
        drop(idx);
        crate::append(&daily, &record("b")).unwrap();
        let mut idx = HistoryIndex::refresh_checked(&path, &history, || Ok(())).unwrap();
        assert!(idx
            .fold_cached("test", 0u64, |n, _| {
                *n += 1;
                Err(io::Error::other("cancelled"))
            })
            .is_err());
        assert_eq!(
            idx.fold_cached("test", 0u64, |n, _| {
                *n += 1;
                Ok(())
            })
            .unwrap(),
            2
        );
        drop(idx);
        std::fs::remove_file(&daily).unwrap();
        let mut idx = HistoryIndex::refresh_checked(&path, &history, || Ok(())).unwrap();
        assert_eq!(
            idx.fold_cached("test", 0u64, |n, _| {
                *n += 1;
                Ok(())
            })
            .unwrap(),
            0
        );
        drop(idx);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn oversized_line_rolls_back_incremental_refresh_and_rebuild() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(crate::test_id());
        let history = dir.join("history");
        let path = dir.join("catalog.sqlite");
        let daily = history.join("2026-12-08.jsonl");
        let record = |id: &str| serde_json::json!({"schema_version":1,"rule":"Free","winner":1,"reason":"board","moves":[0,30,1,32,2,34,3,36,4],"match_id":id});
        crate::append(&daily, &record("a")).unwrap();
        drop(HistoryIndex::refresh_checked(&path, &history, || Ok(())).unwrap());
        crate::append(&daily, &record("b")).unwrap();
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&daily)
            .unwrap();
        file.write_all(&vec![b'x'; crate::MAX_JSONL_BYTES + 1])
            .unwrap();
        file.write_all(b"\n").unwrap();
        drop(file);
        let before = std::fs::read(&daily).unwrap();
        assert!(HistoryIndex::refresh_checked(&path, &history, || Ok(())).is_err());
        assert!(HistoryIndex::rebuild(&path, &history).is_err());
        let old = HistoryIndex::open(&path).unwrap();
        assert_eq!(old.count().unwrap(), 1);
        assert_eq!(old.page(None, 2).unwrap()[0].1["match_id"], "a");
        drop(old);
        assert_eq!(std::fs::read(&daily).unwrap(), before);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn corrupt_catalog_payload_fails_all_record_readers() {
        let dir = std::env::temp_dir().join(crate::test_id());
        let path = dir.join("catalog.sqlite");
        let history = dir.join("history");
        let mut index = HistoryIndex::rebuild(&path, &history).unwrap();
        for payload in ["x".repeat(crate::MAX_JSONL_BYTES + 1), "{}".to_owned()] {
            index.db.execute("DELETE FROM records", []).unwrap();
            index
                .db
                .execute("INSERT INTO records(payload) VALUES (?1)", [&payload])
                .unwrap();
            assert!(index.page(None, 1).is_err());
            assert!(index.previous(0, 1).is_err());
            assert!(index.visit(|_| Ok(())).is_err());
            assert!(index.fold_cached("test", 0u64, |_, _| Ok(())).is_err());
            assert_eq!(index.count().unwrap(), 1);
        }
        drop(index);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn malformed_summary_cache_is_not_silently_overwritten() {
        let dir = std::env::temp_dir().join(crate::test_id());
        let path = dir.join("catalog.sqlite");
        let history = dir.join("history");
        let mut index = HistoryIndex::rebuild(&path, &history).unwrap();
        assert_eq!(index.fold_cached("test", 7u64, |_, _| Ok(())).unwrap(), 7);
        index
            .db
            .execute("UPDATE summary_cache SET payload=X'7B7D'", [])
            .unwrap();
        assert!(index.fold_cached("test", 0u64, |_, _| Ok(())).is_err());
        let kind: String = index
            .db
            .query_row("SELECT typeof(payload) FROM summary_cache", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(kind, "blob");
        drop(index);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn aborted_rebuild_preserves_catalog() {
        let dir = std::env::temp_dir().join(crate::test_id());
        let history = dir.join("history");
        let path = dir.join("catalog.sqlite");
        crate::append(&history.join("2026-12-08.jsonl"), &serde_json::json!({"schema_version":1,"rule":"Free","winner":1,"reason":"board","moves":[0,30,1,32,2,34,3,36,4],"match_id":"a"})).unwrap();
        drop(HistoryIndex::rebuild(&path, &history).unwrap());
        assert!(
            HistoryIndex::rebuild_checked(&path, &history, || Err(io::Error::other("cancelled")))
                .is_err()
        );
        let old = HistoryIndex::open(&path).unwrap();
        assert_eq!(old.count().unwrap(), 1);
        drop(old);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
