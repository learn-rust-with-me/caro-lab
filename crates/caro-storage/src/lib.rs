//! Daily JSONL history validation. Invalid records stay on disk for recovery.
pub mod backup;
#[cfg(test)]
mod crash_tests;
mod data_transfer;
pub mod dataset_audit;
pub mod dataset_export;
pub mod disk_index;
pub mod history_index;
mod path_guard;
pub mod runtime_paths;
#[cfg(test)]
#[path = "../../../tests/support/process_crash.rs"]
mod test_process;
use caro_core::{self as engine, N};
use serde_json::Value;
use std::{
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::Path,
};

pub fn valid_record(v: &Value) -> bool {
    if v.get("schema_version")
        .is_some_and(|x| x.as_u64() != Some(1))
    {
        return false;
    }
    let Some(r) = caro_core::parse_rule(v["rule"].as_str().unwrap_or("")) else {
        return false;
    };
    let Some(moves) = v["moves"].as_array() else {
        return false;
    };
    let Some(winner) = v["winner"].as_u64().filter(|&w| w <= 2) else {
        return false;
    };
    if moves.len() > N * N {
        return false;
    }
    let nc = v["no_center"].as_bool().unwrap_or(false);
    let mut b = [0; N * N];
    let mut won = 0;
    for (i, m) in moves.iter().enumerate() {
        let s = (i % 2 + 1) as u8;
        let Some(p) = m
            .as_u64()
            .and_then(|p| usize::try_from(p).ok())
            .filter(|&p| engine::legal_for(&b, p, s, r, nc))
        else {
            return false;
        };
        if won != 0 {
            return false;
        }
        b[p] = s;
        if engine::win(&b, p, s, r) {
            won = s as u64;
        }
    }
    match v["reason"].as_str() {
        Some("board") => {
            if won != 0 {
                winner == won
            } else {
                winner == 0 && moves.len() == N * N
            }
        }
        Some("timeout") => won == 0 && winner != 0,
        Some("cancelled" | "no_legal_move") => false,
        _ => v.get("schema_version").is_none() && (won == 0 || won == winner),
    }
}

pub fn visit_valid(dir: &Path, visit: impl FnMut(Value) -> io::Result<()>) -> io::Result<()> {
    let mut seen = std::collections::HashSet::new();
    visit_valid_indexed(dir, |id| Ok(seen.insert(id.to_owned())), visit)
}

/// Caller supplies the deduplication backend.
pub fn visit_valid_indexed(
    dir: &Path,
    mut unique: impl FnMut(&str) -> io::Result<bool>,
    mut visit: impl FnMut(Value) -> io::Result<()>,
) -> io::Result<()> {
    path_guard::directory(dir)?;
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let mut files = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
            files.push(path);
        }
    }
    files.sort();
    for p in files {
        let file = data_transfer::regular(&p)?;
        for (i, line) in BufReader::new(file).split(b'\n').enumerate() {
            let line = line?;
            if line.iter().all(|b| b.is_ascii_whitespace()) {
                continue;
            }
            match serde_json::from_slice::<Value>(&line) {
                Ok(v) if valid_record(&v) => {
                    if let Some(id) = v["match_id"].as_str().filter(|s| !s.is_empty()) {
                        if !unique(id)? {
                            eprintln!("Duplicate match ID: {}:{}", p.display(), i + 1);
                            continue;
                        }
                    }
                    visit(v)?;
                }
                _ => eprintln!(
                    "Invalid history record preserved: {}:{}",
                    p.display(),
                    i + 1
                ),
            }
        }
    }
    Ok(())
}
pub fn load(dir: &Path) -> Vec<Value> {
    let mut out = Vec::new();
    if let Err(e) = visit_valid(dir, |v| {
        out.push(v);
        Ok(())
    }) {
        eprintln!("History scan: {e}");
    }
    out
}
/// Exclusive project-wide lock. Keep the returned file open for the process lifetime.
/// Never delete the lock file: another process could be holding its inode.
pub fn lock_project(dir: &Path) -> io::Result<std::fs::File> {
    path_guard::directory(dir)?;
    std::fs::create_dir_all(dir)?;
    path_guard::directory(dir)?;
    // Never open an interrupted restore as live data.
    data_transfer::ensure_complete(dir)?;
    path_guard::managed_root(dir)?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join(".caro.lock"))?;
    fs2::FileExt::try_lock_exclusive(&file)?;
    Ok(file)
}
/// Single application writer; repair missing final newline without modifying old bytes.
pub fn append(path: &Path, v: &Value) -> io::Result<()> {
    if !valid_record(v) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid completed match",
        ));
    }
    append_jsonl(path, v)
}
/// Also used for self-play move and incomplete-match logs.
pub fn append_jsonl(path: &Path, v: &Value) -> io::Result<()> {
    path_guard::prepare_file(path)?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(path)?;
    let len = f.metadata()?.len();
    let mut bytes = Vec::new();
    if len > 0 {
        f.seek(SeekFrom::End(-1))?;
        let mut last = [0];
        f.read_exact(&mut last)?;
        if last[0] != b'\n' {
            bytes.push(b'\n');
        }
    }
    serde_json::to_writer(&mut bytes, v).map_err(io::Error::other)?;
    bytes.push(b'\n');
    f.write_all(&bytes)?;
    f.sync_data()
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn valid() -> Value {
        json!({"schema_version":1,"rule":"Free","winner":1,"reason":"board","moves":[0,30,1,32,2,34,3,36,4],"match_id":"a"})
    }
    #[test]
    fn validates_terminal() {
        let mut v = valid();
        assert!(valid_record(&v));
        v["winner"] = json!(2);
        assert!(!valid_record(&v));
        v["winner"] = json!(1);
        v["moves"].as_array_mut().unwrap().push(json!(37));
        assert!(!valid_record(&v));
    }
    #[test]
    fn preserves_corrupt_tail_and_deduplicates() {
        let d = std::env::temp_dir().join(test_id());
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("2026-12-08.jsonl");
        std::fs::write(&p, b"{broken").unwrap();
        append(&p, &valid()).unwrap();
        append(&p, &valid()).unwrap();
        assert_eq!(load(&d).len(), 1);
        assert!(std::fs::read_to_string(&p)
            .unwrap()
            .starts_with("{broken\n"));
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[cfg(test)]
mod lock_tests {
    use super::*;
    #[test]
    fn exclusive_lock_released_on_close() {
        let d = std::env::temp_dir().join(test_id());
        let a = lock_project(&d).unwrap();
        assert!(lock_project(&d).is_err());
        drop(a);
        let b = lock_project(&d).unwrap();
        drop(b);
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[cfg(test)]
fn test_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    format!(
        "caro-storage-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    )
}

mod transaction;
pub use transaction::{commit_history, recover_history, HistoryStore, StoreStatus};

#[cfg(test)]
mod visitor_tests {
    use super::*;
    #[test]
    fn visitor_can_stop_scan() {
        let d = std::env::temp_dir().join(test_id());
        let p = d.join("2026-12-08.jsonl");
        for id in ["a", "b"] {
            append(&p,&serde_json::json!({"schema_version":1,"rule":"Free","winner":1,"reason":"board","moves":[0,30,1,32,2,34,3,36,4],"match_id":id})).unwrap();
        }
        let mut count = 0;
        let result = visit_valid(&d, |_| {
            count += 1;
            Err(io::Error::new(io::ErrorKind::Interrupted, "stop"))
        });
        assert_eq!(count, 1);
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Interrupted);
        std::fs::remove_dir_all(d).unwrap();
    }
}

/// Authoritative lookup for session recovery; never relies on the paginated GUI cache.
pub fn history_contains(dir: &Path, id: &str) -> io::Result<bool> {
    let mut found = false;
    visit_valid_indexed(
        dir,
        |_| Ok(true),
        |v| {
            if v["match_id"].as_str() == Some(id) {
                found = true;
            }
            Ok(())
        },
    )?;
    Ok(found)
}
