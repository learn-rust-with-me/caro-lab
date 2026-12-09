//! Append-only self-play write-ahead journal. One active batch per project.
use crate::engine::Rule;
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, BufRead, BufReader, Read},
    path::{Path, PathBuf},
};
fn invalid(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}
fn active(root: &Path) -> PathBuf {
    root.join("checkpoints/selfplay-active.jsonl")
}
const MAX_RECORD: u64 = caro_storage::MAX_JSONL_BYTES as u64;

/// Bound allocations during actual recovery, not only during dataset audit.
/// Stop at the first invalid record; callers must investigate the source.
pub(crate) fn records(path: &Path) -> io::Result<impl Iterator<Item = io::Result<Value>>> {
    let mut reader = BufReader::new(crate::storage::open_data_file(path)?);
    let mut line = Vec::new();
    let mut finished = false;
    Ok(std::iter::from_fn(move || {
        if finished {
            return None;
        }
        loop {
            line.clear();
            let n = match (&mut reader)
                .take(MAX_RECORD + 1)
                .read_until(b'\n', &mut line)
            {
                Ok(n) => n,
                Err(e) => {
                    finished = true;
                    return Some(Err(e));
                }
            };
            if n == 0 {
                finished = true;
                return None;
            }
            if n as u64 > MAX_RECORD {
                finished = true;
                return Some(Err(invalid("Oversized journal record; source retained")));
            }
            if line.iter().all(|b| b.is_ascii_whitespace()) {
                continue;
            }
            return Some(match serde_json::from_slice(&line) {
                Ok(v) => Ok(v),
                Err(_) => {
                    finished = true;
                    Err(invalid("Corrupt journal record; source retained"))
                }
            });
        }
    }))
}
pub fn pending(root: &Path) -> bool {
    active(root).exists()
}

/// Never replace earlier crash evidence. Copy and flush before truncation.
fn preserve_torn_tail(path: &Path) -> io::Result<()> {
    let mut source = crate::storage::open_data_file(path)?;
    let first = path.with_extension("torn.bak");
    let mut dest = first;
    let mut output = match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&dest)
    {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            dest = path.with_extension(format!("torn-{}.bak", crate::id()));
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&dest)?
        }
        Err(e) => return Err(e),
    };
    io::copy(&mut source, &mut output)?;
    output.sync_all()?;
    #[cfg(unix)]
    if let Some(parent) = dest.parent() {
        fs::File::open(parent)?.sync_all()?;
    }
    Ok(())
}

/// Validate complete JSON records before repairing only a malformed,
/// unterminated tail. Oversized records are never truncated automatically.
pub(crate) fn repair(path: &Path) -> io::Result<()> {
    let mut reader = BufReader::new(crate::storage::open_data_file(path)?);
    let mut offset = 0u64;
    let mut line = Vec::new();
    loop {
        line.clear();
        let n = (&mut reader)
            .take(MAX_RECORD + 1)
            .read_until(b'\n', &mut line)?;
        if n == 0 {
            break;
        }
        if n as u64 > MAX_RECORD {
            return Err(invalid("Oversized journal record; source retained"));
        }
        if !line.iter().all(|b| b.is_ascii_whitespace())
            && serde_json::from_slice::<Value>(&line).is_err()
        {
            if line.ends_with(b"\n") || offset == 0 {
                return Err(invalid("Corrupt journal record; source retained"));
            }
            drop(reader);
            preserve_torn_tail(path)?;
            drop(crate::storage::open_data_file(path)?);
            let file = fs::OpenOptions::new().write(true).open(path)?;
            file.set_len(offset)?;
            file.sync_all()?;
            return Ok(());
        }
        offset = offset
            .checked_add(n as u64)
            .ok_or_else(|| invalid("Journal offset overflow"))?;
    }
    Ok(())
}
pub struct Journal {
    pub header: Value,
    path: PathBuf,
}
impl Journal {
    pub fn open(root: &Path, count: u32, r: Rule, nc: bool, resume: bool) -> io::Result<Self> {
        let path = active(root);
        if resume {
            if !path.exists() {
                return Err(invalid("No recoverable batch"));
            }
            repair(&path)?;
        } else {
            if path.exists() {
                return Err(invalid("Resume the existing batch first"));
            }
            if !(1..=10000).contains(&count) {
                return Err(invalid("Invalid batch count"));
            }
            let seed = std::env::var("CARO_SELFPLAY_SEED")
                .ok()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or_else(crate::diversity::fresh_seed);
            let h = json!({"kind":"header","version":1,"engine":caro_engine::VERSION_FOR_CHECKPOINT,"run":crate::id(),"count":count,"seed":seed,"rule":format!("{r:?}"),"nc":nc});
            crate::storage::append_jsonl(&path, &h)?;
        }
        let header = records(&path)?
            .next()
            .ok_or_else(|| invalid("Missing header"))??;
        if header["kind"] != "header"
            || header["version"] != 1
            || header["engine"] != caro_engine::VERSION_FOR_CHECKPOINT
            || header["count"]
                .as_u64()
                .filter(|n| (1..=10000).contains(n))
                .is_none()
            || header["seed"].as_u64().is_none()
        {
            return Err(invalid("Incompatible checkpoint"));
        }
        Ok(Self { header, path })
    }
    pub fn events(&self) -> io::Result<impl Iterator<Item = io::Result<Value>>> {
        Ok(records(&self.path)?.skip(1))
    }
    pub fn push(&self, event: &Value) -> io::Result<()> {
        crate::storage::append_jsonl(&self.path, event)?;
        #[cfg(test)]
        match event["kind"].as_str() {
            Some("move") => crate::test_process::hit("batch-after-move-journal"),
            Some("match") => crate::test_process::hit("batch-after-match-journal"),
            _ => {}
        }
        Ok(())
    }
    pub fn finish(self) -> io::Result<()> {
        let run = self.header["run"]
            .as_str()
            .ok_or_else(|| invalid("Missing run ID"))?;
        if !run.chars().all(|c| c.is_ascii_digit() || c == '-') {
            return Err(invalid("Invalid run ID"));
        }
        fs::rename(
            &self.path,
            self.path.with_file_name(format!("selfplay-{run}.jsonl")),
        )
    }
}
/// Global, idempotent projection of batch journal events into daily JSONL.
/// Only the coordinator writes; the scratch index can be rebuilt after crash.
pub struct Projection {
    root: PathBuf,
    history: caro_storage::HistoryStore,
    seen: caro_storage::disk_index::DiskIndex,
}
impl Projection {
    pub fn new(root: &Path) -> io::Result<Self> {
        caro_storage::recover_history(root)?;
        let history = caro_storage::HistoryStore::open(root)?;
        let seen = caro_storage::disk_index::DiskIndex::open(
            &root.join("checkpoints/projection-scratch.sqlite"),
        )?;
        crate::storage::check_data_directory(&root.join("selfplay"))?;
        let dirs = match fs::read_dir(root.join("selfplay")) {
            Ok(d) => Some(d),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        if let Some(dirs) = dirs {
            for dir in dirs {
                let dir = dir?;
                if !dir.file_type()?.is_dir() {
                    continue;
                }
                let name = dir.file_name();
                let Some(day) = name.to_str() else {
                    continue;
                };
                if chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").is_err() {
                    continue;
                }
                for (kind, file) in [("move", "moves.jsonl"), ("match", "matches.jsonl")] {
                    let path = dir.path().join(file);
                    let file = match crate::storage::open_data_file(&path) {
                        Ok(f) => f,
                        Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                        Err(e) => return Err(e),
                    };
                    let mut reader = BufReader::new(file);
                    let mut line = Vec::new();
                    loop {
                        line.clear();
                        let n = (&mut reader)
                            .take(MAX_RECORD + 1)
                            .read_until(b'\n', &mut line)?;
                        if n == 0 {
                            break;
                        }
                        if n as u64 > MAX_RECORD {
                            return Err(invalid("Oversized self-play projection line"));
                        }
                        if let Ok(v) = serde_json::from_slice::<Value>(&line) {
                            if let Some(key) = event_key(kind, &v) {
                                let payload =
                                    serde_json::to_string(&v).map_err(io::Error::other)?;
                                seen.remember_payload(kind, &key, day, &payload)?;
                            }
                        }
                    }
                }
            }
        }
        seen.flush()?;
        Ok(Self {
            root: root.into(),
            history,
            seen,
        })
    }
    fn write(&self, day: &str, kind: &str, file: &str, v: &Value, key: &str) -> io::Result<()> {
        let path = self.root.join("selfplay").join(day).join(file);
        let payload = serde_json::to_string(v).map_err(io::Error::other)?;
        if payload.len() >= caro_storage::MAX_JSONL_BYTES {
            return Err(invalid("Oversized self-play event"));
        }
        if let Some((old_day, old, conflict)) = self.seen.payload(kind, key)? {
            if conflict
                || old_day != day
                || serde_json::from_str::<Value>(&old).map_err(io::Error::other)? != *v
            {
                return Err(invalid(
                    "Conflicting global self-play event; journal retained",
                ));
            }
            fs::OpenOptions::new().write(true).open(&path)?.sync_all()?;
        } else {
            crate::storage::append_jsonl(&path, v)?;
            self.seen.remember_payload(kind, key, day, &payload)?;
        }
        Ok(())
    }
    pub fn apply(&mut self, e: &Value) -> io::Result<()> {
        let v = &e["record"];
        let day = e["date"]
            .as_str()
            .filter(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok())
            .ok_or_else(|| invalid("Invalid journal date"))?;
        let kind = e["kind"]
            .as_str()
            .ok_or_else(|| invalid("Missing journal event kind"))?;
        let key = event_key(kind, v).ok_or_else(|| invalid("Missing event key"))?;
        match kind {
            "move" => self.write(day, kind, "moves.jsonl", v, &key),
            "match" => {
                if v["date"].as_str() != Some(day) {
                    return Err(invalid("Match date differs from journal"));
                }
                self.write(day, kind, "matches.jsonl", v, &key)?;
                if v["reason"] == "board" {
                    self.history.commit(v)?;
                }
                #[cfg(test)]
                crate::test_process::hit("batch-after-match-projection");
                Ok(())
            }
            _ => Err(invalid("Unknown journal event")),
        }
    }
}
fn event_key(kind: &str, v: &Value) -> Option<String> {
    let id = v["match_id"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 512)?;
    match kind {
        "move" => Some(format!(
            "{}:{}",
            id,
            v["ply"].as_u64().filter(|&p| (1..=225).contains(&p))?
        )),
        "match" => Some(id.to_owned()),
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projection_is_idempotent() {
        let root = std::env::temp_dir().join(crate::id());
        let e = json!({"kind":"move","date":"2026-12-08","record":{"match_id":"a","ply":1}});
        Projection::new(&root).unwrap().apply(&e).unwrap();
        Projection::new(&root).unwrap().apply(&e).unwrap();
        assert_eq!(
            records(&root.join("selfplay/2026-12-08/moves.jsonl"))
                .unwrap()
                .count(),
            1
        );
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    #[test]
    fn torn_tail_repaired_without_losing_valid_records() {
        let dir = std::env::temp_dir().join(crate::id());
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.jsonl");
        let original = b"{\"a\":1}\n{\"b\":2}\n{broken";
        fs::write(&path, original).unwrap();
        repair(&path).unwrap();
        assert_eq!(
            records(&path)
                .unwrap()
                .collect::<io::Result<Vec<_>>>()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            fs::read(path.with_extension("torn.bak"))
                .unwrap()
                .as_slice(),
            original
        );
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn complete_corrupt_line_is_not_discarded() {
        let dir = std::env::temp_dir().join(crate::id());
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.jsonl");
        let original = b"{}\n{broken\n{}\n";
        fs::write(&path, original).unwrap();
        assert!(repair(&path).is_err());
        assert_eq!(fs::read(&path).unwrap().as_slice(), original);
        fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod global_projection_tests {
    use super::*;
    #[test]
    fn conflicting_payload_or_day_is_rejected() {
        let root = std::env::temp_dir().join(crate::id());
        let mut event = json!({"kind":"move","date":"2026-12-08","record":{"match_id":"global-a","ply":1,"pos":112}});
        Projection::new(&root).unwrap().apply(&event).unwrap();
        {
            let mut p = Projection::new(&root).unwrap();
            p.apply(&event).unwrap();
            event["record"]["pos"] = json!(113);
            assert!(p.apply(&event).is_err());
            event["record"]["pos"] = json!(112);
            event["date"] = json!("2026-12-09");
            assert!(p.apply(&event).is_err());
        }
        assert!(!root.join("selfplay/2026-12-09/moves.jsonl").exists());
        assert_eq!(
            records(&root.join("selfplay/2026-12-08/moves.jsonl"))
                .unwrap()
                .count(),
            1
        );
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod final_acceptance_tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn oversized_record_is_rejected_without_repair() {
        let t = crate::test_process::Temp::new();
        let path = t.0.join("journal.jsonl");
        let mut data = b"{}\n".to_vec();
        data.resize(data.len() + MAX_RECORD as usize + 1, b'x');
        fs::write(&path, &data).unwrap();
        assert!(repair(&path).is_err());
        let mut rows = records(&path).unwrap();
        assert_eq!(rows.next().unwrap().unwrap(), json!({}));
        assert!(rows.next().unwrap().is_err());
        assert!(rows.next().is_none());
        assert_eq!(fs::read(&path).unwrap(), data);
        assert!(!path.with_extension("torn.bak").exists());
    }

    #[test]
    fn second_torn_tail_preserves_first_backup() {
        let t = crate::test_process::Temp::new();
        let path = t.0.join("journal.jsonl");
        let first = b"{}\n{first";
        fs::write(&path, first).unwrap();
        repair(&path).unwrap();
        let backup = path.with_extension("torn.bak");
        assert_eq!(fs::read(&backup).unwrap(), first);
        let second = b"{}\n{second";
        {
            let mut f = fs::OpenOptions::new().append(true).open(&path).unwrap();
            f.write_all(b"{second").unwrap();
            f.sync_all().unwrap();
        }
        repair(&path).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), first);
        assert_eq!(fs::read(&path).unwrap(), b"{}\n");
        let mut retained = false;
        for entry in fs::read_dir(&t.0).unwrap() {
            let p = entry.unwrap().path();
            if p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("journal.torn-")
            {
                assert_eq!(fs::read(p).unwrap(), second);
                retained = true;
            }
        }
        assert!(retained, "Second recovery must retain independent evidence");
    }
}

#[cfg(all(test, unix))]
mod linked_journal_tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn linked_journal_cannot_be_read_or_repaired() {
        let temp = crate::test_process::Temp::new();
        let target = temp.0.join("outside.jsonl");
        let original = b"{}\n{torn";
        fs::write(&target, original).unwrap();
        let alias = temp.0.join("active.jsonl");
        symlink(&target, &alias).unwrap();
        assert!(records(&alias).is_err());
        assert!(repair(&alias).is_err());
        assert!(!alias.with_extension("torn.bak").exists());
        assert_eq!(fs::read(target).unwrap(), original);
    }
}
