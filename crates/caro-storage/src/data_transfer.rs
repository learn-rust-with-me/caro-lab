//! Common bounded I/O and non-overwriting publication for maintenance tools.
use ring::digest::{Context, SHA256};
use serde_json::Value;
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

pub(crate) const INCOMPLETE: &str = ".caro-transfer-incomplete";
pub(crate) fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}
pub(crate) fn plain(meta: &Metadata) -> io::Result<()> {
    if meta.file_type().is_symlink() || !(meta.is_dir() || meta.is_file()) {
        return Err(invalid(
            "Links and special files are unsupported in maintenance",
        ));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(invalid(
                "Windows reparse points are unsupported in maintenance",
            ));
        }
    }
    Ok(())
}
pub(crate) fn directory(path: &Path) -> io::Result<PathBuf> {
    let m = fs::symlink_metadata(path)?;
    plain(&m)?;
    if !m.is_dir() {
        return Err(invalid("Expected directory"));
    }
    path.canonicalize()
}
pub(crate) fn regular(path: &Path) -> io::Result<File> {
    let m = fs::symlink_metadata(path)?;
    plain(&m)?;
    if !m.is_file() {
        return Err(invalid("Expected regular file"));
    }
    File::open(path)
}
pub(crate) fn new_file(path: &Path) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}
pub(crate) fn sync_dir(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}
pub(crate) fn ensure_complete(dir: &Path) -> io::Result<()> {
    match fs::symlink_metadata(dir.join(INCOMPLETE)) {
        Ok(_) => Err(invalid(
            "Incomplete maintenance directory; do not use as data",
        )),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}
pub(crate) fn lock_source(dir: &Path) -> io::Result<File> {
    ensure_complete(dir)?;
    match fs::symlink_metadata(dir.join(".caro.lock")) {
        Ok(m) => {
            plain(&m)?;
            if !m.is_file() {
                return Err(invalid("Invalid project lock file"));
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    super::lock_project(dir)
}
pub(crate) struct OutputDir {
    pub(crate) path: PathBuf,
}
impl OutputDir {
    /// Reserve the destination using create_dir, not a potentially clobbering
    /// rename. A failed copy is retained with an incomplete marker.
    pub(crate) fn new(source: &Path, dest: &Path) -> io::Result<Self> {
        let name = dest
            .file_name()
            .ok_or_else(|| invalid("Invalid destination name"))?;
        let parent = dest
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()?;
        let path = parent.join(name);
        if path.starts_with(source) {
            return Err(invalid("Destination must be outside source"));
        }
        fs::create_dir(&path)?;
        let mut marker = new_file(&path.join(INCOMPLETE))?;
        marker.write_all(b"CARO LAB incomplete maintenance output; do not use.\n")?;
        marker.sync_all()?;
        sync_dir(&path)?;
        sync_dir(&parent)?;
        Ok(Self { path })
    }
    pub(crate) fn finish(&self) -> io::Result<()> {
        sync_dir(&self.path)?;
        #[cfg(test)]
        crate::test_process::hit("transfer-before-publish");
        fs::remove_file(self.path.join(INCOMPLETE))?;
        sync_dir(&self.path)?;
        if let Some(parent) = self.path.parent() {
            sync_dir(parent)?;
        }
        Ok(())
    }
}
pub(crate) fn line(w: &mut impl Write, v: &Value) -> io::Result<()> {
    serde_json::to_writer(&mut *w, v).map_err(io::Error::other)?;
    w.write_all(b"\n")
}
pub(crate) fn json_file(path: &Path, v: &Value) -> io::Result<()> {
    let mut f = new_file(path)?;
    serde_json::to_writer_pretty(&mut f, v).map_err(io::Error::other)?;
    f.write_all(b"\n")?;
    f.sync_all()
}
/// Stream one file; optionally copy to a new file. No unbounded allocations.
pub(crate) fn hash_file(path: &Path, dest: Option<&Path>) -> io::Result<(u64, String)> {
    let mut src = regular(path)?;
    let mut out = dest.map(new_file).transpose()?;
    let mut context = Context::new(&SHA256);
    let mut bytes = 0u64;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = src.read(&mut buf)?;
        if n == 0 {
            break;
        }
        bytes = bytes
            .checked_add(n as u64)
            .ok_or_else(|| invalid("File size overflow"))?;
        context.update(&buf[..n]);
        if let Some(f) = &mut out {
            f.write_all(&buf[..n])?;
        }
    }
    if let Some(f) = &out {
        f.sync_all()?;
    }
    let hash = context
        .finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    Ok((bytes, hash))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sha256_known_vector_and_copy() {
        let d = std::env::temp_dir().join(crate::test_id());
        fs::create_dir(&d).unwrap();
        let p = d.join("source");
        let q = d.join("copy");
        fs::write(&p, b"abc").unwrap();
        let (n, h) = hash_file(&p, Some(&q)).unwrap();
        assert_eq!(n, 3);
        assert_eq!(
            h,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(hash_file(&q, None).unwrap(), (n, h));
        assert!(hash_file(&p, Some(&q)).is_err());
        fs::remove_dir_all(d).unwrap();
    }
}
