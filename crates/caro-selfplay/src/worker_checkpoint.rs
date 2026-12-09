//! Per-match search prefix. Only the coordinator commits official match/move logs.
use crate::{engine, Rule, N};
use serde_json::{json, Value};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub(crate) type TimedMove = (usize, u64);
const MAX_FILE: u64 = caro_storage::MAX_JSONL_BYTES as u64;

fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}
fn path(dir: &Path, index: u32) -> PathBuf {
    dir.join(format!("{index}.jsonl"))
}
pub(crate) fn directory(root: &Path, run: &str) -> io::Result<PathBuf> {
    if run.is_empty() || run.len() > 128 || !run.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return Err(invalid("Invalid worker batch run ID"));
    }
    let checkpoints = root.join("checkpoints");
    let workers = checkpoints.join("workers");
    let dir = workers.join(run);
    for path in [
        root,
        checkpoints.as_path(),
        workers.as_path(),
        dir.as_path(),
    ] {
        crate::storage::check_data_directory(path)?;
    }
    Ok(dir)
}

pub(crate) struct Checkpoint {
    path: PathBuf,
}
impl Checkpoint {
    pub(crate) fn open(
        dir: &Path,
        seed: u64,
        index: u32,
        rule: Rule,
        nc: bool,
    ) -> io::Result<(Self, Vec<TimedMove>)> {
        let path = path(dir, index);
        let header = json!({
            "kind":"worker", "version":1, "engine":caro_engine::VERSION_FOR_CHECKPOINT,
            "seed":seed, "index":index, "rule":format!("{rule:?}"), "no_center":nc
        });
        match crate::storage::open_data_file(&path) {
            Ok(file) => {
                let m = file.metadata()?;
                drop(file);
                if m.len() > MAX_FILE {
                    return Err(invalid("Invalid worker checkpoint size"));
                }
                if m.len() == 0 {
                    crate::storage::append_jsonl(&path, &header)?;
                } else {
                    crate::journal::repair(&path)?;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                crate::storage::append_jsonl(&path, &header)?
            }
            Err(e) => return Err(e),
        }
        let mut rows = crate::journal::records(&path)?;
        if rows.next().transpose()?.as_ref() != Some(&header) {
            return Err(invalid("Incompatible worker checkpoint metadata"));
        }
        let mut board = [0; N * N];
        let mut moves = Vec::new();
        let mut terminal = false;
        for row in rows {
            let v: Value = row?;
            let ply = moves.len();
            let side = (ply % 2 + 1) as u8;
            let pos = v["pos"]
                .as_u64()
                .filter(|&p| p < (N * N) as u64)
                .ok_or_else(|| invalid("Invalid worker position"))? as usize;
            let elapsed = v["elapsed_ms"]
                .as_u64()
                .ok_or_else(|| invalid("Missing worker timing"))?;
            if terminal
                || ply >= N * N
                || v["kind"] != "ply"
                || v["ply"].as_u64() != Some(ply as u64 + 1)
                || !engine::legal_for(&board, pos, side, rule, nc)
            {
                return Err(invalid("Illegal worker checkpoint prefix"));
            }
            board[pos] = side;
            moves.push((pos, elapsed));
            terminal = engine::win(&board, pos, side, rule);
        }
        Ok((Self { path }, moves))
    }

    pub(crate) fn append(&self, ply: usize, pos: usize, elapsed_ms: u64) -> io::Result<()> {
        crate::storage::append_jsonl(
            &self.path,
            &json!({
                "kind":"ply","ply":ply,"pos":pos,"elapsed_ms":elapsed_ms
            }),
        )?;
        #[cfg(test)]
        crate::test_process::hit("worker-after-checkpoint");
        Ok(())
    }

    /// The durable batch journal is authoritative. A checkpoint may contain
    /// extra computed moves or may predate the committed prefix.
    /// Reject divergence rather than silently reusing the wrong game.
    pub(crate) fn reconcile(
        &self,
        cached: &mut Vec<TimedMove>,
        committed: &[usize],
        timings: &[u64],
    ) -> io::Result<()> {
        if committed.len() != timings.len() || committed.len() > N * N {
            return Err(invalid("Invalid committed move prefix"));
        }
        if cached.iter().zip(committed).any(|(a, b)| a.0 != *b) {
            return Err(invalid(
                "Worker prefix conflicts with durable batch journal",
            ));
        }
        for i in cached.len()..committed.len() {
            self.append(i + 1, committed[i], timings[i])?;
            cached.push((committed[i], timings[i]));
        }
        Ok(())
    }
}

/// Called only after the coordinator has committed and projected a match.
pub(crate) fn discard_committed(dir: &Path, index: u32) {
    if let Err(e) = fs::remove_file(path(dir, index)) {
        if e.kind() != io::ErrorKind::NotFound {
            eprintln!("Worker checkpoint cleanup: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp() -> PathBuf {
        std::env::temp_dir().join(crate::id())
    }

    #[test]
    fn prefix_roundtrip_and_metadata_rejection() {
        let d = temp();
        let (c, m) = Checkpoint::open(&d, 42, 0, Rule::Free, false).unwrap();
        assert!(m.is_empty());
        c.append(1, 112, 3).unwrap();
        c.append(2, 113, 7).unwrap();
        let (_, m) = Checkpoint::open(&d, 42, 0, Rule::Free, false).unwrap();
        assert_eq!(m, vec![(112, 3), (113, 7)]);
        assert!(Checkpoint::open(&d, 43, 0, Rule::Free, false).is_err());
        discard_committed(&d, 0);
        assert!(!path(&d, 0).exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn rejects_illegal_and_conflicting_prefix() {
        let d = temp();
        let (c, mut m) = Checkpoint::open(&d, 42, 0, Rule::Free, false).unwrap();
        c.reconcile(&mut m, &[112, 113], &[3, 7]).unwrap();
        assert_eq!(m, vec![(112, 3), (113, 7)]);
        assert!(c.reconcile(&mut m, &[114, 113], &[3, 7]).is_err());
        c.append(3, 112, 0).unwrap();
        assert!(Checkpoint::open(&d, 42, 0, Rule::Free, false).is_err());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn torn_tail_preserves_prefix_and_backup() {
        use std::io::Write;
        let d = temp();
        let (c, _) = Checkpoint::open(&d, 42, 0, Rule::Free, false).unwrap();
        c.append(1, 112, 3).unwrap();
        {
            let mut f = fs::OpenOptions::new()
                .append(true)
                .open(path(&d, 0))
                .unwrap();
            f.write_all(b"{broken").unwrap();
            f.sync_all().unwrap();
        }
        let (_, m) = Checkpoint::open(&d, 42, 0, Rule::Free, false).unwrap();
        assert_eq!(m, vec![(112, 3)]);
        assert!(path(&d, 0).with_extension("torn.bak").exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn oversized_worker_file_is_not_repaired() {
        let d = temp();
        fs::create_dir_all(&d).unwrap();
        let p = path(&d, 0);
        let original = vec![b'x'; MAX_FILE as usize + 1];
        fs::write(&p, &original).unwrap();
        assert!(Checkpoint::open(&d, 42, 0, Rule::Free, false).is_err());
        assert_eq!(fs::read(&p).unwrap(), original);
        assert!(!p.with_extension("torn.bak").exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn linked_worker_directory_and_file_are_rejected() {
        use std::os::unix::fs::symlink;
        let d = temp();
        fs::create_dir_all(d.join("checkpoints")).unwrap();
        let outside = d.join("outside");
        fs::create_dir(&outside).unwrap();
        symlink(&outside, d.join("checkpoints/workers")).unwrap();
        assert!(directory(&d, "123").is_err());
        let target = outside.join("sentinel.jsonl");
        fs::write(&target, b"{}\n{torn").unwrap();
        let p = path(&d, 0);
        symlink(&target, &p).unwrap();
        assert!(Checkpoint::open(&d, 42, 0, Rule::Free, false).is_err());
        assert_eq!(fs::read(target).unwrap(), b"{}\n{torn");
        assert!(!p.with_extension("torn.bak").exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn invalid_run_id_rejected() {
        assert!(directory(Path::new("."), "../elsewhere").is_err());
        assert!(directory(Path::new("."), "").is_err());
        assert!(directory(Path::new("."), "123-4-5").is_ok());
    }
}
