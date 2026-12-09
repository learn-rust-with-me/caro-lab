//! Best-effort checks for local data paths, not a filesystem sandbox.
//! Callers still require an owned/trusted data root and project lock.
//! Metadata checks are not atomic with open; hostile concurrent replacement,
//! ancestor aliases and hard links are outside this slice's guarantees.
use crate::data_transfer;
use std::{fs, io, path::Path};

fn existing(path: &Path, want_directory: bool) -> io::Result<()> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    data_transfer::plain(&metadata)?;
    if (want_directory && !metadata.is_dir()) || (!want_directory && !metadata.is_file()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Unexpected data path type",
        ));
    }
    Ok(())
}

pub(crate) fn directory(path: &Path) -> io::Result<()> {
    existing(path, true)
}

pub(crate) fn file(path: &Path) -> io::Result<()> {
    existing(path, false)
}

pub(crate) fn prepare_file(path: &Path) -> io::Result<()> {
    file(path)?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        directory(parent)?;
        fs::create_dir_all(parent)?;
        directory(parent)?;
    }
    file(path)
}

pub(crate) fn sqlite(path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        directory(parent)?;
    }
    file(path)?;
    for suffix in ["-journal", "-wal", "-shm"] {
        let mut sidecar = path.as_os_str().to_os_string();
        sidecar.push(suffix);
        file(Path::new(&sidecar))?;
    }
    Ok(())
}

pub(crate) fn prepare_sqlite(path: &Path) -> io::Result<()> {
    sqlite(path)?;
    prepare_file(path)?;
    sqlite(path)
}

/// Check only managed names, never recursively walk arbitrary user data.
/// Existing analysis caches are intentionally not accessed or deleted.
pub(crate) fn managed_root(root: &Path) -> io::Result<()> {
    for name in [
        "history",
        "selfplay",
        "checkpoints",
        "session",
        "settings",
        "checkpoints/workers",
    ] {
        directory(&root.join(name))?;
    }
    for name in [
        ".caro.lock",
        "history-pending.json",
        "checkpoints/selfplay-active.jsonl",
        "session/slot0.json",
        "session/slot1.json",
        "settings/slot0.json",
        "settings/slot1.json",
    ] {
        file(&root.join(name))?;
    }
    for name in [
        "checkpoints/history-commits.sqlite",
        "checkpoints/gui-history.sqlite",
        "checkpoints/canonical-scratch.sqlite",
        "checkpoints/projection-scratch.sqlite",
    ] {
        sqlite(&root.join(name))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(crate::test_id());
            fs::create_dir_all(&root).unwrap();
            Self(root)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn ordinary_root_and_jsonl_remain_usable() {
        let fixture = Fixture::new();
        let root = fixture.0.join("data");
        let lock = crate::lock_project(&root).unwrap();
        assert!(!root.join("history").exists());
        let path = root.join("selfplay/log.jsonl");
        crate::append_jsonl(&path, &json!({"ply":1})).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap(), "{\"ply\":1}\n");
        drop(lock);
    }

    #[test]
    fn refuses_wrong_root_lock_and_managed_directory_types() {
        let fixture = Fixture::new();
        let root = fixture.0.join("data");
        fs::write(&root, b"unchanged").unwrap();
        assert!(crate::lock_project(&root).is_err());
        assert_eq!(fs::read(&root).unwrap(), b"unchanged");
        fs::remove_file(&root).unwrap();
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join(".caro.lock")).unwrap();
        assert!(crate::lock_project(&root).is_err());
        fs::remove_dir(root.join(".caro.lock")).unwrap();
        fs::write(root.join("history"), b"not a directory").unwrap();
        assert!(crate::lock_project(&root).is_err());
        assert!(!root.join(".caro.lock").exists());
    }

    #[test]
    fn rejects_wrong_sqlite_and_slot_types_without_creating_database() {
        let fixture = Fixture::new();
        let root = &fixture.0;
        fs::create_dir(root.join("session")).unwrap();
        fs::create_dir(root.join("session/slot0.json")).unwrap();
        assert!(crate::lock_project(root).is_err());
        fs::remove_dir(root.join("session/slot0.json")).unwrap();
        fs::create_dir(root.join("catalog.sqlite-wal")).unwrap();
        let db = root.join("catalog.sqlite");
        assert!(prepare_sqlite(&db).is_err());
        assert!(!db.exists());
    }

    #[cfg(unix)]
    #[test]
    fn refuses_root_and_lock_symlinks() {
        use std::os::unix::fs::symlink;
        let fixture = Fixture::new();
        let outside = fixture.0.join("outside");
        fs::create_dir(&outside).unwrap();
        let alias = fixture.0.join("alias");
        symlink(&outside, &alias).unwrap();
        assert!(crate::lock_project(&alias).is_err());
        assert!(!outside.join(".caro.lock").exists());
        let root = fixture.0.join("data");
        fs::create_dir(&root).unwrap();
        let sentinel = outside.join("sentinel");
        fs::write(&sentinel, b"unchanged").unwrap();
        symlink(&sentinel, root.join(".caro.lock")).unwrap();
        assert!(crate::lock_project(&root).is_err());
        assert_eq!(fs::read(&sentinel).unwrap(), b"unchanged");
        fs::remove_file(root.join(".caro.lock")).unwrap();
        fs::remove_file(alias).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn refuses_managed_directory_and_slot_symlinks() {
        use std::os::unix::fs::symlink;
        let fixture = Fixture::new();
        let outside = fixture.0.join("outside");
        let root = fixture.0.join("data");
        fs::create_dir(&outside).unwrap();
        fs::create_dir(&root).unwrap();
        symlink(&outside, root.join("history")).unwrap();
        assert!(crate::lock_project(&root).is_err());
        fs::remove_file(root.join("history")).unwrap();
        fs::create_dir(root.join("settings")).unwrap();
        let sentinel = outside.join("sentinel");
        fs::write(&sentinel, b"unchanged").unwrap();
        symlink(&sentinel, root.join("settings/slot0.json")).unwrap();
        assert!(crate::lock_project(&root).is_err());
        assert_eq!(fs::read(&sentinel).unwrap(), b"unchanged");
        assert!(!root.join(".caro.lock").exists());
    }

    #[cfg(unix)]
    #[test]
    fn refuses_linked_jsonl_reads_and_appends() {
        use std::os::unix::fs::symlink;
        let fixture = Fixture::new();
        let history = fixture.0.join("history");
        fs::create_dir(&history).unwrap();
        let sentinel = fixture.0.join("outside.jsonl");
        fs::write(&sentinel, b"unchanged").unwrap();
        let daily = history.join("2026-12-09.jsonl");
        symlink(&sentinel, &daily).unwrap();
        assert!(crate::visit_valid(&history, |_| Ok(())).is_err());
        assert!(crate::append_jsonl(&daily, &json!({"ply":1})).is_err());
        assert_eq!(fs::read(&sentinel).unwrap(), b"unchanged");
    }

    #[cfg(unix)]
    #[test]
    fn refuses_linked_sqlite_sidecar_before_database_open() {
        use std::os::unix::fs::symlink;
        let fixture = Fixture::new();
        let sentinel = fixture.0.join("outside");
        fs::write(&sentinel, b"unchanged").unwrap();
        let db = fixture.0.join("catalog.sqlite");
        symlink(&sentinel, fixture.0.join("catalog.sqlite-journal")).unwrap();
        assert!(crate::disk_index::DiskIndex::open(&db).is_err());
        assert!(!db.exists());
        assert_eq!(fs::read(&sentinel).unwrap(), b"unchanged");
    }
}
