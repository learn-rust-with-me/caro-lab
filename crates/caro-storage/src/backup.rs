//! Offline complete-data snapshots with a streamed SHA-256 manifest.
//! A backup is an envelope containing manifest.jsonl and data/.
//! A restore is a new standalone data directory, never an in-place overwrite.
use crate::data_transfer::{self as io_util, invalid, OutputDir, INCOMPLETE};
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, BufRead, BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
};

const MANIFEST: &str = "manifest.jsonl";
const MAX_LINE: u64 = 1024 * 1024;
const MAX_DIR_ENTRIES: usize = 100_000;
const MAX_DEPTH: usize = 64;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BackupStats {
    pub files: u64,
    pub directories: u64,
    pub bytes: u64,
}
impl BackupStats {
    fn trailer(&self) -> Value {
        json!({"kind":"end","files":self.files,"directories":self.directories,"bytes":self.bytes})
    }
}
fn header() -> Value {
    json!({"kind":"header","schema_version":1,"algorithm":"SHA-256"})
}

fn entries(dir: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let mut list = Vec::new();
    for entry in fs::read_dir(dir)? {
        if list.len() >= MAX_DIR_ENTRIES {
            return Err(invalid("Too many entries in one directory"));
        }
        let e = entry?;
        let name = e
            .file_name()
            .into_string()
            .map_err(|_| invalid("Non-UTF8 path cannot be backed up portably"))?;
        if name.contains('\\') || name.contains(':') {
            return Err(invalid("Non-portable filename"));
        }
        list.push((name, e.path()));
    }
    list.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(list)
}

fn walk(
    src: &Path,
    dest: Option<&Path>,
    prefix: &str,
    depth: usize,
    skip_lock: bool,
    stats: &mut BackupStats,
    visit: &mut impl FnMut(Value) -> io::Result<()>,
) -> io::Result<()> {
    if depth > MAX_DEPTH {
        return Err(invalid("Backup directory nesting too deep"));
    }
    for (name, path) in entries(src)? {
        if depth == 0 && skip_lock && name == ".caro.lock" {
            continue;
        }
        if depth == 0 && name == INCOMPLETE {
            return Err(invalid("Incomplete data directory"));
        }
        let relative = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        let target = dest.map(|d| d.join(&name));
        let meta = fs::symlink_metadata(&path)?;
        io_util::plain(&meta)?;
        if meta.is_dir() {
            if let Some(d) = &target {
                fs::create_dir(d)?;
            }
            stats.directories += 1;
            visit(json!({"kind":"directory","path":relative}))?;
            walk(
                &path,
                target.as_deref(),
                &relative,
                depth + 1,
                false,
                stats,
                visit,
            )?;
            if let Some(d) = &target {
                io_util::sync_dir(d)?;
            }
        } else {
            let (bytes, hash) = io_util::hash_file(&path, target.as_deref())?;
            stats.files += 1;
            stats.bytes = stats
                .bytes
                .checked_add(bytes)
                .ok_or_else(|| invalid("Backup size overflow"))?;
            visit(json!({"kind":"file","path":relative,"bytes":bytes,"sha256":hash}))?;
        }
    }
    Ok(())
}
fn read_row(reader: &mut impl BufRead) -> io::Result<Option<Value>> {
    let mut bytes = Vec::new();
    let n = (&mut *reader)
        .take(MAX_LINE + 1)
        .read_until(b'\n', &mut bytes)?;
    if n == 0 {
        return Ok(None);
    }
    if n as u64 > MAX_LINE {
        return Err(invalid("Oversized backup manifest record"));
    }
    if !bytes.ends_with(b"\n") {
        return Err(invalid("Incomplete manifest line"));
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(io::Error::other)
}
fn checked_walk(src: &Path, manifest: &Path, dest: Option<&Path>) -> io::Result<BackupStats> {
    let mut rows = BufReader::new(io_util::regular(manifest)?);
    if read_row(&mut rows)?.as_ref() != Some(&header()) {
        return Err(invalid("Unsupported backup manifest header"));
    }
    let mut stats = BackupStats::default();
    walk(src, dest, "", 0, false, &mut stats, &mut |actual| {
        if read_row(&mut rows)?.as_ref() != Some(&actual) {
            return Err(invalid(&format!(
                "Backup manifest mismatch: {}",
                actual["path"]
            )));
        }
        Ok(())
    })?;
    if read_row(&mut rows)?.as_ref() != Some(&stats.trailer()) || read_row(&mut rows)?.is_some() {
        return Err(invalid("Backup manifest count mismatch or extra records"));
    }
    Ok(stats)
}
fn envelope(root: &Path) -> io::Result<PathBuf> {
    let root = io_util::directory(root)?;
    io_util::ensure_complete(&root)?;
    let names = entries(&root)?.into_iter().map(|x| x.0).collect::<Vec<_>>();
    if names.len() != 2 || names[0] != "data" || names[1] != MANIFEST {
        return Err(invalid(
            "Expected backup envelope with data/ and manifest.jsonl",
        ));
    }
    let _ = io_util::directory(&root.join("data"))?;
    let _ = io_util::regular(&root.join(MANIFEST))?;
    Ok(root)
}

/// Requires an idle source project. Preserve all data, including corrupt rows,
/// active journals, settings and SQLite sidecars. Exclude only root lock file.
/// Integrity hashes verify copied bytes, not logical dataset health.
pub fn create_backup(source: &Path, destination: &Path) -> io::Result<BackupStats> {
    let source = io_util::directory(source)?;
    let _lock = io_util::lock_source(&source)?;
    let output = OutputDir::new(&source, destination)?;
    let data = output.path.join("data");
    fs::create_dir(&data)?;
    let manifest = output.path.join(MANIFEST);
    let mut writer = BufWriter::new(io_util::new_file(&manifest)?);
    io_util::line(&mut writer, &header())?;
    let mut stats = BackupStats::default();
    walk(
        &source,
        Some(&data),
        "",
        0,
        true,
        &mut stats,
        &mut |entry| io_util::line(&mut writer, &entry),
    )?;
    io_util::line(&mut writer, &stats.trailer())?;
    writer.flush()?;
    writer.get_ref().sync_all()?;
    drop(writer);
    io_util::sync_dir(&data)?;
    // Reread copied bytes before publishing the complete backup.
    let checked = checked_walk(&data, &manifest, None)?;
    if checked != stats {
        return Err(invalid("Copied backup differs from manifest"));
    }
    output.finish()?;
    Ok(stats)
}

/// Verify without creating a lock or mutating the backup. Backups must be
/// offline/immutable during inspection and restoration.
pub fn verify_backup(source: &Path) -> io::Result<BackupStats> {
    let root = envelope(source)?;
    checked_walk(&root.join("data"), &root.join(MANIFEST), None)
}

/// Verify first, reserve a new destination, copy and verify again. A failed
/// restoration retains the incomplete marker; never replace live data.
pub fn restore_backup(source: &Path, destination: &Path) -> io::Result<BackupStats> {
    let root = envelope(source)?;
    let manifest = root.join(MANIFEST);
    let payload = root.join("data");
    let expected = checked_walk(&payload, &manifest, None)?;
    let output = OutputDir::new(&root, destination)?;
    let copied = checked_walk(&payload, &manifest, Some(&output.path))?;
    if copied != expected {
        return Err(invalid("Backup changed during restoration"));
    }
    // Verify destination bytes while ignoring its temporary marker. The marker
    // is removed only after the source copy has been checked and flushed.
    let marker = output.path.join(INCOMPLETE);
    // Verify all files using the same manifest, in a separate pass that
    // ignores only our own marker at the destination root.
    let mut rows = BufReader::new(io_util::regular(&manifest)?);
    if read_row(&mut rows)?.as_ref() != Some(&header()) {
        return Err(invalid("Manifest changed"));
    }
    let mut checked = BackupStats::default();
    verify_restored(&output.path, &mut rows, &mut checked)?;
    if checked != expected
        || read_row(&mut rows)?.as_ref() != Some(&checked.trailer())
        || read_row(&mut rows)?.is_some()
        || !marker.is_file()
    {
        return Err(invalid("Restored bytes do not match manifest"));
    }
    output.finish()?;
    Ok(expected)
}
fn verify_restored(
    root: &Path,
    rows: &mut impl BufRead,
    stats: &mut BackupStats,
) -> io::Result<()> {
    // Keep the incomplete marker in place. Each root entry is inspected in
    // the same deterministic order as walk().
    for (name, path) in entries(root)? {
        if name == INCOMPLETE {
            continue;
        }
        let m = fs::symlink_metadata(&path)?;
        io_util::plain(&m)?;
        let mut compare = |entry: Value| -> io::Result<()> {
            if read_row(rows)?.as_ref() != Some(&entry) {
                return Err(invalid("Restored file differs from manifest"));
            }
            Ok(())
        };
        if m.is_dir() {
            stats.directories += 1;
            compare(json!({"kind":"directory","path":name}))?;
            walk(&path, None, &name, 1, false, stats, &mut compare)?;
        } else {
            let (bytes, hash) = io_util::hash_file(&path, None)?;
            stats.files += 1;
            stats.bytes = stats
                .bytes
                .checked_add(bytes)
                .ok_or_else(|| invalid("Backup size overflow"))?;
            compare(json!({"kind":"file","path":name,"bytes":bytes,"sha256":hash}))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let d = std::env::temp_dir().join(crate::test_id());
            fs::create_dir(&d).unwrap();
            Self(d)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn snapshot_roundtrip_with_pending_and_empty_directory() {
        let d = Temp::new();
        let src = d.0.join("src");
        fs::create_dir_all(src.join("checkpoints/workers")).unwrap();
        fs::write(src.join("history-pending.json"), b"pending").unwrap();
        fs::write(src.join("checkpoints/history-commits.sqlite"), b"opaque").unwrap();
        let backup = d.0.join("backup");
        let restored = d.0.join("restored");
        let stats = create_backup(&src, &backup).unwrap();
        assert_eq!(stats.files, 2);
        assert_eq!(stats.directories, 2);
        assert_eq!(stats, verify_backup(&backup).unwrap());
        assert_eq!(stats, restore_backup(&backup, &restored).unwrap());
        assert_eq!(
            fs::read(restored.join("history-pending.json")).unwrap(),
            b"pending"
        );
        assert_eq!(
            fs::read(restored.join("checkpoints/history-commits.sqlite")).unwrap(),
            b"opaque"
        );
        assert!(restored.join("checkpoints/workers").is_dir());
        assert!(!restored.join(".caro.lock").exists());
        assert!(!restored.join(INCOMPLETE).exists());
    }
    #[test]
    fn detects_changed_missing_extra_payload_before_restore() {
        let d = Temp::new();
        let src = d.0.join("src");
        fs::create_dir(&src).unwrap();
        fs::write(src.join("a"), b"abc").unwrap();
        let b = d.0.join("backup");
        create_backup(&src, &b).unwrap();
        let p = b.join("data/a");
        fs::write(&p, b"abd").unwrap();
        assert!(verify_backup(&b).is_err());
        assert!(restore_backup(&b, &d.0.join("restore")).is_err());
        assert!(!d.0.join("restore").exists());
        fs::remove_file(&p).unwrap();
        assert!(verify_backup(&b).is_err());
        fs::write(&p, b"abc").unwrap();
        fs::write(b.join("data/extra"), b"x").unwrap();
        assert!(verify_backup(&b).is_err());
    }
    #[test]
    fn refuses_existing_nested_and_busy_destinations() {
        let d = Temp::new();
        let src = d.0.join("src");
        fs::create_dir(&src).unwrap();
        let b = d.0.join("backup");
        fs::create_dir(&b).unwrap();
        fs::write(b.join("keep"), b"untouched").unwrap();
        assert!(create_backup(&src, &b).is_err());
        assert_eq!(fs::read(b.join("keep")).unwrap(), b"untouched");
        assert!(create_backup(&src, &src.join("nested")).is_err());
        let lock = crate::lock_project(&src).unwrap();
        assert!(create_backup(&src, &d.0.join("busy")).is_err());
        drop(lock);
        let good = d.0.join("good");
        create_backup(&src, &good).unwrap();
        assert!(restore_backup(&good, &b).is_err());
        assert!(restore_backup(&good, &good.join("nested")).is_err());
    }
    #[test]
    fn incomplete_or_truncated_manifest_is_rejected() {
        let d = Temp::new();
        let src = d.0.join("src");
        fs::create_dir(&src).unwrap();
        let b = d.0.join("backup");
        create_backup(&src, &b).unwrap();
        fs::write(b.join(INCOMPLETE), b"incomplete").unwrap();
        assert!(verify_backup(&b).is_err());
        assert!(crate::lock_project(&b).is_err());
        fs::remove_file(b.join(INCOMPLETE)).unwrap();
        fs::write(b.join(MANIFEST), b"{}").unwrap();
        assert!(verify_backup(&b).is_err());
    }
    #[cfg(unix)]
    #[test]
    fn refuses_symlink_and_preserves_failed_snapshot_marker() {
        let d = Temp::new();
        let src = d.0.join("src");
        fs::create_dir(&src).unwrap();
        fs::write(d.0.join("outside"), b"private").unwrap();
        std::os::unix::fs::symlink(d.0.join("outside"), src.join("link")).unwrap();
        let b = d.0.join("backup");
        assert!(create_backup(&src, &b).is_err());
        assert!(b.join(INCOMPLETE).is_file());
        assert!(!b.join("data/link").exists());
        assert!(verify_backup(&b).is_err());
    }
}
