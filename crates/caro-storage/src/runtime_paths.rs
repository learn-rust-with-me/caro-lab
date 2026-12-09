//! Resolve data paths on the installed machine, never on the build runner.
use std::{
    ffi::OsStr,
    io,
    path::{Component, Path, PathBuf},
};

/// Absolute explicit override, conventional Cargo workspace layout, or a
/// portable executable's adjacent data directory. No implicit migration.
pub fn resolve(executable: &Path, configured: Option<&OsStr>) -> io::Result<PathBuf> {
    if let Some(value) = configured {
        let path = PathBuf::from(value);
        if !path.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "CARO_DATA_DIR must be an absolute path",
            ));
        }
        if path.components().any(|part| part == Component::ParentDir) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "CARO_DATA_DIR must not contain parent traversal",
            ));
        }
        return Ok(path);
    }
    let dir = executable
        .parent()
        .filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::other("Cannot determine executable directory"))?;
    let profile = if dir.file_name() == Some(OsStr::new("examples")) {
        dir.parent().unwrap_or(dir)
    } else {
        dir
    };
    Ok(workspace_data(profile).unwrap_or_else(|| dir.join("data")))
}

fn workspace_data(profile: &Path) -> Option<PathBuf> {
    if !matches!(
        profile.file_name().and_then(OsStr::to_str),
        Some("debug" | "release")
    ) {
        return None;
    }
    let target = profile.parent()?;
    if target.file_name() != Some(OsStr::new("target")) {
        return None;
    }
    let workspace = target.parent()?;
    (workspace.join("Cargo.toml").is_file()
        && workspace.join("crates/caro-storage/Cargo.toml").is_file())
    .then(|| workspace.join("data"))
}

pub fn data_dir() -> io::Result<PathBuf> {
    resolve(
        &std::env::current_exe()?,
        std::env::var_os("CARO_DATA_DIR").as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn portable_and_explicit_paths() {
        let temp = std::env::temp_dir();
        let exe = temp.join("portable/caro-lab");
        assert_eq!(resolve(&exe, None).unwrap(), temp.join("portable/data"));
        let custom = temp.join("custom-data");
        assert_eq!(resolve(&exe, Some(custom.as_os_str())).unwrap(), custom);
        assert!(resolve(&exe, Some(OsStr::new("relative"))).is_err());
        assert!(resolve(&exe, Some(OsStr::new(""))).is_err());
    }

    #[test]
    fn explicit_override_rejects_parent_traversal() {
        let temp = std::env::temp_dir();
        let exe = temp.join("portable/caro-lab");
        let ambiguous = temp.join("outside/../data");
        assert_eq!(
            resolve(&exe, Some(ambiguous.as_os_str()))
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
    }

    #[test]
    fn cargo_layout_preserves_existing_project_data() {
        let root = std::env::temp_dir().join(crate::test_id());
        fs::create_dir_all(root.join("crates/caro-storage")).unwrap();
        fs::write(root.join("Cargo.toml"), b"fixture").unwrap();
        fs::write(root.join("crates/caro-storage/Cargo.toml"), b"fixture").unwrap();
        for profile in ["debug", "release"] {
            let dir = root.join("target").join(profile);
            assert_eq!(
                resolve(&dir.join("caro-lab"), None).unwrap(),
                root.join("data")
            );
            assert_eq!(
                resolve(&dir.join("examples/backup"), None).unwrap(),
                root.join("data")
            );
        }
        fs::remove_dir_all(root).unwrap();
    }
}
