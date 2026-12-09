//! Bounded whole-tree export capture. The caller supplies a trusted immutable
//! Git export, never a live checkout or an untrusted archive to extract.
use super::{Error, Result};
use crate::{
    spec::{Implementation, PlanBundle},
    Snapshot,
};
use ring::digest::{Context, SHA256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    path::Path,
};
#[cfg(target_os = "linux")]
use std::{fs::OpenOptions, io::Write};

const MAX_FILES: usize = 20_000;
const MAX_BYTES: usize = 128 * 1024 * 1024;
const MAX_FILE: usize = 16 * 1024 * 1024;
const MAX_DEPTH: usize = 24;

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut result = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        write!(&mut result, "{b:02x}").expect("String write");
    }
    result
}

#[derive(Clone)]
struct Entry {
    bytes: Vec<u8>,
    executable: bool,
}

pub(crate) struct Tree {
    files: BTreeMap<String, Entry>,
}

fn component(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name != "."
        && name != ".."
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && !matches!(
            name.to_ascii_lowercase().as_str(),
            ".git" | "target" | ".ssh" | ".aws" | ".gnupg"
        )
        && (!name.to_ascii_lowercase().starts_with(".env") || name == ".env.example")
        && !name.ends_with(".pem")
        && !name.ends_with(".key")
}

#[cfg(unix)]
fn executable(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}
#[cfg(not(unix))]
fn executable(_: &fs::Metadata) -> bool {
    false
}

#[cfg(unix)]
fn single_link(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    meta.nlink() == 1
}
#[cfg(not(unix))]
fn single_link(_: &fs::Metadata) -> bool {
    true
}

fn walk(
    root: &Path,
    relative: &str,
    depth: usize,
    tree: &mut Tree,
    total: &mut usize,
    count: &mut usize,
) -> Result<()> {
    if depth > MAX_DEPTH {
        return Err(Error::Invalid("tree_depth"));
    }
    for item in fs::read_dir(root.join(relative))? {
        let item = item?;
        let name = item
            .file_name()
            .into_string()
            .map_err(|_| Error::Invalid("non_utf8_path"))?;
        if !component(&name) {
            return Err(Error::Invalid("unsafe_export_path"));
        }
        let path = if relative.is_empty() {
            name
        } else {
            format!("{relative}/{name}")
        };
        *count += 1;
        if *count > MAX_FILES || path.len() > 512 {
            return Err(Error::Invalid("tree_entry_limit"));
        }
        let meta = fs::symlink_metadata(item.path())?;
        if meta.is_dir() {
            walk(root, &path, depth + 1, tree, total, count)?;
        } else if meta.is_file() && single_link(&meta) {
            if meta.len() > MAX_FILE as u64 {
                return Err(Error::Invalid("file_size_limit"));
            }
            let file = File::open(item.path())?;
            let opened = file.metadata()?;
            if !opened.is_file() || !single_link(&opened) {
                return Err(Error::Invalid("not_regular_single_link"));
            }
            let mut bytes = Vec::new();
            file.take((MAX_FILE + 1) as u64).read_to_end(&mut bytes)?;
            *total += bytes.len();
            if bytes.len() > MAX_FILE || *total > MAX_BYTES {
                return Err(Error::Invalid("tree_size_limit"));
            }
            tree.files.insert(
                path,
                Entry {
                    bytes,
                    executable: executable(&opened),
                },
            );
        } else {
            return Err(Error::Invalid("symlink_hardlink_or_special_file"));
        }
    }
    Ok(())
}

impl Tree {
    pub(crate) fn capture(root: &Path) -> Result<Self> {
        if !fs::symlink_metadata(root)?.is_dir() {
            return Err(Error::Invalid("export_root"));
        }
        let mut tree = Self {
            files: BTreeMap::new(),
        };
        let mut bytes = 0;
        let mut entries = 0;
        walk(root, "", 0, &mut tree, &mut bytes, &mut entries)?;
        if !tree.files.contains_key("Cargo.toml") || !tree.files.contains_key("Cargo.lock") {
            return Err(Error::Invalid("cargo_export_required"));
        }
        Ok(tree)
    }

    pub(crate) fn digest(&self) -> String {
        let mut digest = Context::new(&SHA256);
        digest.update(b"seaf-tree-v1\0");
        for (path, entry) in &self.files {
            digest.update(&(path.len() as u64).to_be_bytes());
            digest.update(path.as_bytes());
            digest.update(&[u8::from(entry.executable)]);
            digest.update(&(entry.bytes.len() as u64).to_be_bytes());
            digest.update(&entry.bytes);
        }
        hex(digest.finish().as_ref())
    }

    pub(crate) fn validate(
        &self,
        plan: &PlanBundle,
        implementation: &Implementation,
        plan_digest: &str,
        implementation_digest: &str,
    ) -> Result<()> {
        let mut sources = Vec::new();
        for path in plan.paths() {
            let e = self
                .files
                .get(&path)
                .ok_or(Error::Invalid("observed_file_missing"))?;
            let text =
                String::from_utf8(e.bytes.clone()).map_err(|_| Error::Invalid("source_utf8"))?;
            sources.push((path, text));
        }
        let snapshot = Snapshot::from_files(plan.revision(), sources)
            .map_err(|_| Error::Invalid("snapshot"))?;
        implementation
            .validate_for_sandbox(plan, &snapshot, plan_digest, implementation_digest)
            .map_err(|_| Error::Invalid("plan_or_implementation_binding"))
    }

    pub(crate) fn candidate(&self, implementation: &Implementation) -> Result<Self> {
        let mut files = self.files.clone();
        for p in &implementation.patches {
            let e = files
                .get_mut(&p.path)
                .ok_or(Error::Invalid("patch_target"))?;
            if e.bytes != p.original.as_bytes() {
                return Err(Error::Invalid("stale_patch"));
            }
            e.bytes = p.replacement.as_bytes().to_vec();
        }
        Ok(Self { files })
    }

    /// Git's legacy SHA-1 object IDs are used only for compatibility with
    /// SHA-1 Git repositories, not authentication. The reviewed export and
    /// sandbox remain bound separately with SHA-256.
    #[cfg(target_os = "linux")]
    pub(crate) fn git_entries(&self) -> BTreeMap<String, (String, String)> {
        self.files
            .iter()
            .map(|(path, e)| {
                let mut d = Context::new(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY);
                d.update(format!("blob {}\0", e.bytes.len()).as_bytes());
                d.update(&e.bytes);
                (
                    path.clone(),
                    (
                        (if e.executable { "100755" } else { "100644" }).into(),
                        hex(d.finish().as_ref()),
                    ),
                )
            })
            .collect()
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn write(&self, dest: &Path) -> Result<()> {
        super::private_dir(dest)?;
        for (path, entry) in &self.files {
            let file = dest.join(path);
            fs::create_dir_all(file.parent().ok_or(Error::Invalid("file_parent"))?)?;
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(if entry.executable { 0o700 } else { 0o600 });
            }
            let mut f = options.open(file)?;
            f.write_all(&entry.bytes)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_export_digests_include_every_file() {
        let dir = crate::tests::TempDir::new();
        fs::write(dir.0.join("Cargo.toml"), "[workspace]").unwrap();
        fs::write(dir.0.join("Cargo.lock"), "version = 4").unwrap();
        fs::create_dir(dir.0.join("src")).unwrap();
        fs::write(dir.0.join("src/a.rs"), "fn a() {}").unwrap();
        let a = Tree::capture(&dir.0).unwrap().digest();
        fs::write(dir.0.join("Cargo.lock"), "version = 3").unwrap();
        assert_ne!(Tree::capture(&dir.0).unwrap().digest(), a);
        fs::create_dir(dir.0.join(".git")).unwrap();
        assert!(Tree::capture(&dir.0).is_err());
    }
    #[cfg(unix)]
    #[test]
    fn rejects_linked_export_entries() {
        let dir = crate::tests::TempDir::new();
        fs::write(dir.0.join("Cargo.toml"), "x").unwrap();
        fs::write(dir.0.join("Cargo.lock"), "x").unwrap();
        std::os::unix::fs::symlink("Cargo.toml", dir.0.join("link")).unwrap();
        assert!(Tree::capture(&dir.0).is_err());
        fs::remove_file(dir.0.join("link")).unwrap();
        fs::hard_link(dir.0.join("Cargo.toml"), dir.0.join("hard")).unwrap();
        assert!(Tree::capture(&dir.0).is_err());
    }
}
