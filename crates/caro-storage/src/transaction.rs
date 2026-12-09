//! Durable completed-match commit store and replayable JSONL projection.
//! Caller must hold the exclusive project lock. SQLite is authoritative for
//! new completed matches; daily JSONL remains the compatibility read model.
use super::{append, append_jsonl, bounded_io, data_transfer, path_guard, valid_record};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use std::{
    fs,
    io::{self, BufReader},
    path::{Path, PathBuf},
};

const MAX_RECORD: usize = bounded_io::MAX_JSONL_BYTES;

fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}
fn sql(e: rusqlite::Error) -> io::Error {
    io::Error::other(e)
}
fn db_path(root: &Path) -> PathBuf {
    root.join("checkpoints/history-commits.sqlite")
}
fn date(v: &Value) -> io::Result<&str> {
    let d = v["date"].as_str().ok_or_else(|| invalid("Missing date"))?;
    let b = d.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || b.iter()
            .enumerate()
            .any(|(i, c)| i != 4 && i != 7 && !c.is_ascii_digit())
    {
        return Err(invalid("Invalid date"));
    }
    Ok(d)
}
fn id(v: &Value) -> io::Result<&str> {
    v["match_id"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 512)
        .ok_or_else(|| invalid("Invalid match ID"))
}
fn encode(v: &Value) -> io::Result<String> {
    let s = serde_json::to_string(v).map_err(io::Error::other)?;
    if s.len() >= MAX_RECORD {
        return Err(invalid("Oversized match record"));
    }
    Ok(s)
}
fn decode(s: &str) -> io::Result<Value> {
    serde_json::from_str(s).map_err(io::Error::other)
}
fn validate(v: &Value) -> io::Result<()> {
    date(v)?;
    id(v)?;
    if !valid_record(v) {
        return Err(invalid("Invalid completed match"));
    }
    Ok(())
}
// Bounded streaming reader. Malformed legacy rows are preserved on disk.
fn scan(path: &Path, mut visit: impl FnMut(Value) -> io::Result<()>) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        path_guard::directory(parent)?;
    }
    let file = match data_transfer::regular(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let mut reader = BufReader::new(file);
    let mut line = Vec::new();
    while bounded_io::line(&mut reader, &mut line)? {
        if let Ok(v) = serde_json::from_slice::<Value>(&line) {
            visit(v)?;
        }
    }
    Ok(())
}
fn project_file(path: &Path, v: &Value, history: bool) -> io::Result<()> {
    let mut count = 0u32;
    scan(path, |old| {
        if old["match_id"] == v["match_id"] {
            if &old != v {
                return Err(invalid("Conflicting match ID in JSONL projection"));
            }
            count += 1;
        }
        Ok(())
    })?;
    if count > 1 {
        return Err(invalid("Duplicate match ID in JSONL projection"));
    }
    if count == 1 {
        fs::OpenOptions::new().write(true).open(path)?.sync_all()?;
    } else if history {
        append(path, v)?;
    } else {
        append_jsonl(path, v)?;
    }
    #[cfg(unix)]
    if let Some(parent) = path.parent() {
        fs::File::open(parent)?.sync_all()?;
        if let Some(grandparent) = parent.parent() {
            fs::File::open(grandparent)?.sync_all()?;
        }
    }
    Ok(())
}

pub struct HistoryStore {
    root: PathBuf,
    db: Connection,
}
#[derive(Debug, PartialEq, Eq)]
pub struct StoreStatus {
    pub schema: i64,
    pub committed: i64,
    pub pending: i64,
    pub legacy: i64,
    pub conflicts: i64,
}
impl HistoryStore {
    /// Register existing valid daily history rows in one migration transaction.
    /// Never rewrite legacy JSONL. Do not use older writers after migration.
    pub fn open(root: &Path) -> io::Result<Self> {
        path_guard::directory(root)?;
        path_guard::directory(&root.join("history"))?;
        let path = db_path(root);
        path_guard::prepare_sqlite(&path)?;
        let mut db = Connection::open(path).map_err(sql)?;
        db.busy_timeout(std::time::Duration::from_secs(3))
            .map_err(sql)?;
        db.execute_batch("PRAGMA synchronous=FULL; PRAGMA journal_mode=DELETE; PRAGMA cache_size=-4096; PRAGMA temp_store=FILE;").map_err(sql)?;
        let version: i64 = db
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(sql)?;
        if version == 0 {
            let tx = db.transaction().map_err(sql)?;
            tx.execute_batch("CREATE TABLE history_commits (id TEXT PRIMARY KEY, payload TEXT NOT NULL, day TEXT, projected INTEGER NOT NULL CHECK(projected IN (0,1)), conflict INTEGER NOT NULL DEFAULT 0 CHECK(conflict IN (0,1))); CREATE INDEX pending_history_commits ON history_commits(projected,id);").map_err(sql)?;
            let files = match fs::read_dir(root.join("history")) {
                Ok(e) => Some(e),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
            };
            for file in files.into_iter().flatten() {
                let p = file?.path();
                if p.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                    continue;
                }
                scan(&p, |v| {
                    if !valid_record(&v) {
                        return Ok(());
                    }
                    let Ok(key) = id(&v) else {
                        return Ok(());
                    };
                    let payload = encode(&v)?;
                    tx.execute("INSERT INTO history_commits(id,payload,day,projected) VALUES (?1,?2,NULL,1) ON CONFLICT(id) DO UPDATE SET conflict=1 WHERE payload<>excluded.payload", params![key,payload]).map_err(sql)?;
                    Ok(())
                })?;
            }
            tx.execute_batch("PRAGMA user_version=1;").map_err(sql)?;
            tx.commit().map_err(sql)?;
        } else if version != 1 {
            return Err(invalid(
                "Unsupported history commit schema; retain data and use compatible software",
            ));
        }
        Ok(Self {
            root: root.into(),
            db,
        })
    }
    fn stage(&self, v: &Value) -> io::Result<()> {
        validate(v)?;
        let (key, day, payload) = (id(v)?, date(v)?, encode(v)?);
        self.db.execute("INSERT INTO history_commits(id,payload,day,projected) VALUES (?1,?2,?3,0) ON CONFLICT(id) DO NOTHING", params![key,payload,day]).map_err(sql)?;
        let (old, conflict): (String, bool) = self
            .db
            .query_row(
                "SELECT payload,conflict FROM history_commits WHERE id=?1",
                [key],
                |r| Ok((bounded_io::sqlite_text(r, 0, MAX_RECORD - 1)?, r.get(1)?)),
            )
            .map_err(sql)?;
        if conflict || decode(&old)? != *v {
            return Err(invalid("Conflicting match ID (global history store)"));
        }
        Ok(())
    }
    fn project(&self, v: &Value) -> io::Result<()> {
        validate(v)?;
        let day = date(v)?;
        project_file(
            &self.root.join("history").join(format!("{day}.jsonl")),
            v,
            true,
        )?;
        #[cfg(test)]
        crate::test_process::hit("history-after-jsonl");
        // Watched matches share one durable commit. Batch logs have a separate
        // write-ahead journal and are replayed by the batch coordinator.
        if v["mode"] == "BotvBot" && v["batch_run"].is_null() {
            project_file(
                &self.root.join("selfplay").join(day).join("matches.jsonl"),
                v,
                false,
            )?;
            #[cfg(test)]
            crate::test_process::hit("history-after-watch");
        }
        self.db
            .execute(
                "UPDATE history_commits SET projected=1 WHERE id=?1",
                [id(v)?],
            )
            .map_err(sql)?;
        #[cfg(test)]
        crate::test_process::hit("history-after-ack");
        Ok(())
    }
    pub fn commit(&self, v: &Value) -> io::Result<()> {
        self.stage(v)?;
        #[cfg(test)]
        crate::test_process::hit("history-after-stage");
        let projected: bool = self
            .db
            .query_row(
                "SELECT projected FROM history_commits WHERE id=?1",
                [id(v)?],
                |r| r.get(0),
            )
            .map_err(sql)?;
        if !projected {
            self.project(v)?;
        }
        Ok(())
    }
    pub fn recover(&self) -> io::Result<()> {
        loop {
            let next: Option<String> = self
                .db
                .query_row(
                    "SELECT payload FROM history_commits WHERE projected=0 ORDER BY id LIMIT 1",
                    [],
                    |r| bounded_io::sqlite_text(r, 0, MAX_RECORD - 1),
                )
                .optional()
                .map_err(sql)?;
            match next {
                Some(payload) => self.project(&decode(&payload)?)?,
                None => return Ok(()),
            }
        }
    }
    pub fn integrity(&self) -> io::Result<StoreStatus> {
        let result: String = self
            .db
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .map_err(sql)?;
        if result != "ok" {
            return Err(invalid("SQLite integrity_check failed"));
        }
        self.db.query_row("SELECT 1, count(*) FILTER (WHERE day IS NOT NULL), count(*) FILTER (WHERE projected=0), count(*) FILTER (WHERE day IS NULL), count(*) FILTER (WHERE conflict=1) FROM history_commits", [], |r| Ok(StoreStatus {
            schema:r.get(0)?, committed:r.get(1)?, pending:r.get(2)?, legacy:r.get(3)?, conflicts:r.get(4)?
        })).map_err(sql)
    }
}

pub fn recover_history(root: &Path) -> io::Result<()> {
    let store = HistoryStore::open(root)?;
    store.recover()?;
    // Upgrade the previous pending file only after the projection is durable.
    let pending = root.join("history-pending.json");
    let bytes = match bounded_io::read_bounded_file(&pending, MAX_RECORD) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let v: Value = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
    store.commit(&v)?;
    fs::remove_file(pending)
}
pub fn commit_history(root: &Path, v: &Value) -> io::Result<()> {
    validate(v)?;
    if root.join("history-pending.json").exists() {
        recover_history(root)?;
    }
    let store = HistoryStore::open(root)?;
    store.recover()?;
    store.commit(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Value {
        serde_json::json!({"date":"2026-12-08","match_id":"a","schema_version":1,"rule":"Free","winner":1,"reason":"board","moves":[0,30,1,32,2,34,3,36,4]})
    }
    fn root() -> PathBuf {
        std::env::temp_dir().join(crate::test_id())
    }
    #[test]
    fn replay_is_idempotent() {
        let d = root();
        let v = sample();
        commit_history(&d, &v).unwrap();
        fs::write(
            d.join("history-pending.json"),
            serde_json::to_vec(&v).unwrap(),
        )
        .unwrap();
        recover_history(&d).unwrap();
        assert_eq!(crate::load(&d.join("history")), vec![v]);
        assert_eq!(
            fs::read_to_string(d.join("history/2026-12-08.jsonl"))
                .unwrap()
                .lines()
                .count(),
            1
        );
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn durable_stage_recovered_without_projection() {
        let d = root();
        let v = sample();
        {
            let s = HistoryStore::open(&d).unwrap();
            s.stage(&v).unwrap();
        }
        assert!(!d.join("history/2026-12-08.jsonl").exists());
        recover_history(&d).unwrap();
        assert_eq!(crate::load(&d.join("history")), vec![v]);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn rejects_newer_schema() {
        let d = root();
        {
            let s = HistoryStore::open(&d).unwrap();
            s.db.execute_batch("PRAGMA user_version=99;").unwrap();
        }
        assert!(HistoryStore::open(&d).is_err());
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn oversized_staged_payload_is_retained_without_projection() {
        let d = root();
        let s = HistoryStore::open(&d).unwrap();
        s.stage(&sample()).unwrap();
        let payload = "x".repeat(MAX_RECORD);
        s.db.execute("UPDATE history_commits SET payload=?1", [&payload])
            .unwrap();
        assert!(s.recover().is_err());
        assert!(s.stage(&sample()).is_err());
        assert_eq!(s.integrity().unwrap().pending, 1);
        assert!(!d.join("history/2026-12-08.jsonl").exists());
        let stored: i64 =
            s.db.query_row("SELECT length(payload) FROM history_commits", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(stored, MAX_RECORD as i64);
        drop(s);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn crash_after_projection_before_ack() {
        let d = root();
        let v = sample();
        {
            let s = HistoryStore::open(&d).unwrap();
            s.stage(&v).unwrap();
            assert_eq!(s.integrity().unwrap().pending, 1);
        }
        append(&d.join("history/2026-12-08.jsonl"), &v).unwrap();
        recover_history(&d).unwrap();
        recover_history(&d).unwrap();
        assert_eq!(
            fs::read_to_string(d.join("history/2026-12-08.jsonl"))
                .unwrap()
                .lines()
                .count(),
            1
        );
        {
            let s = HistoryStore::open(&d).unwrap();
            assert_eq!(s.integrity().unwrap().pending, 0);
        }
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn projection_io_failure_retains_commit() {
        let d = root();
        let mut v = sample();
        v["mode"] = serde_json::json!("BotvBot");
        {
            let s = HistoryStore::open(&d).unwrap();
            fs::write(d.join("selfplay"), b"not a directory").unwrap();
            assert!(s.commit(&v).is_err());
            assert_eq!(s.integrity().unwrap().pending, 1);
        }
        fs::remove_file(d.join("selfplay")).unwrap();
        recover_history(&d).unwrap();
        for name in [
            "history/2026-12-08.jsonl",
            "selfplay/2026-12-08/matches.jsonl",
        ] {
            assert_eq!(fs::read_to_string(d.join(name)).unwrap().lines().count(), 1);
        }
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn migration_and_global_conflict() {
        let d = root();
        let mut v = sample();
        append(&d.join("history/2026-12-08.jsonl"), &v).unwrap();
        {
            let s = HistoryStore::open(&d).unwrap();
            assert_eq!(s.integrity().unwrap().legacy, 1);
            s.commit(&v).unwrap();
            v["date"] = serde_json::json!("2026-12-09");
            assert!(s.commit(&v).is_err());
        }
        assert!(!d.join("history/2026-12-09.jsonl").exists());
        fs::remove_dir_all(d).unwrap();
    }
}

#[cfg(test)]
mod quota_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn sqlite_full_retains_prior_commit_and_allows_retry() {
        let t = crate::test_process::Temp::new();
        let root = t.0.join("data");
        let _lock = crate::lock_project(&root).unwrap();
        let s = HistoryStore::open(&root).unwrap();
        let mut v = json!({"date":"2026-12-08","match_id":"first","schema_version":1,"rule":"Free",
            "winner":1,"reason":"board","moves":[0,30,1,32,2,34,3,36,4]});
        s.commit(&v).unwrap();
        let pages: i64 =
            s.db.query_row("PRAGMA page_count", [], |r| r.get(0))
                .unwrap();
        let quota: i64 =
            s.db.query_row(&format!("PRAGMA max_page_count={pages}"), [], |r| r.get(0))
                .unwrap();
        assert_eq!(quota, pages);
        v["match_id"] = json!("second");
        v["fixture_padding"] = json!("x".repeat(512 * 1024));
        let e = s.commit(&v).expect_err("SQLite quota must reject growth");
        let err = e
            .get_ref()
            .and_then(|e| e.downcast_ref::<rusqlite::Error>());
        assert!(
            matches!(err,Some(rusqlite::Error::SqliteFailure(e,_)) if e.code==rusqlite::ErrorCode::DiskFull),
            "{e:?}"
        );
        let status = s.integrity().unwrap();
        assert_eq!((status.committed, status.pending), (1, 0));
        assert_eq!(crate::load(&root.join("history")).len(), 1);
        let raised: i64 =
            s.db.query_row(
                &format!("PRAGMA max_page_count={}", pages + 1024),
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(raised > pages);
        s.commit(&v).unwrap();
        s.recover().unwrap();
        assert_eq!(s.integrity().unwrap().committed, 2);
        assert_eq!(crate::load(&root.join("history")).len(), 2);
    }
}
