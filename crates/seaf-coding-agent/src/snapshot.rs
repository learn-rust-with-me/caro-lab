//! Explicit, bounded source observation. Never scans the repository or writes files.
use crate::AgentError;
use ring::digest::{digest, SHA256};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

pub const MAX_FILES: usize = 4;
pub const MAX_FILE_BYTES: usize = 8192;
const MAX_TOTAL_BYTES: usize = 12_288;

pub(crate) fn hash(text: &str) -> String {
    let mut out = String::with_capacity(64);
    for b in digest(&SHA256, text.as_bytes()).as_ref() {
        write!(&mut out, "{b:02x}").expect("String writes cannot fail");
    }
    out
}

pub(crate) fn valid_text(s: &str) -> bool {
    !s.chars().any(|c| (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
}

fn valid_component(s: &str) -> bool {
    if s.is_empty()
        || s.len() > 64
        || !s
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    {
        return false;
    }
    // Reject Windows reserved device names on every platform.
    !matches!(s, "con" | "prn" | "aux" | "nul")
        && !(s.len() == 4
            && (s.starts_with("com") || s.starts_with("lpt"))
            && s.as_bytes()[3].is_ascii_digit())
}

fn sensitive_component(s: &str) -> bool {
    [
        "secret",
        "credential",
        "auth",
        "security",
        "policy",
        "token",
        "build",
        "signing",
        "release",
        "seaf",
    ]
    .iter()
    .any(|&word| s.contains(word))
}

fn single_link(meta: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.nlink() == 1
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        true
    }
}

pub(crate) fn allowed_path(path: &str) -> bool {
    if path.len() > 240 {
        return false;
    }
    let parts: Vec<_> = path.split('/').collect();
    let relative = match parts.as_slice() {
        ["src", tail @ ..] => tail,
        ["crates", name, "src", tail @ ..]
            if valid_component(name) && !sensitive_component(name) =>
        {
            tail
        }
        _ => return false,
    };
    let Some((file, dirs)) = relative.split_last() else {
        return false;
    };
    let Some(stem) = file.strip_suffix(".rs") else {
        return false;
    };
    if !valid_component(stem) || !dirs.iter().all(|s| valid_component(s)) {
        return false;
    }
    // Explicitly exclude common policy/credential/build-related components.
    // This is a narrow allowlist, not semantic secret detection.
    !dirs
        .iter()
        .copied()
        .chain(std::iter::once(stem))
        .any(sensitive_component)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub path: String,
    pub sha256: String,
    pub bytes: usize,
}

#[derive(Serialize)]
pub(crate) struct SourceFile {
    pub path: String,
    pub text: String,
}

/// A host-supplied snapshot. Source revision is an operator claim, not Git attestation.
pub struct Snapshot {
    pub(crate) revision: String,
    pub(crate) files: Vec<SourceFile>,
}

impl Snapshot {
    /// Lexical eligibility only; capture still validates actual file identity,
    /// contents, sizes and symlink components. This does not detect secrets.
    pub fn allows_path(path: &str) -> bool {
        allowed_path(path)
    }

    pub fn from_files(revision: &str, files: Vec<(String, String)>) -> Result<Self, AgentError> {
        if revision.len() != 40
            || !revision.bytes().all(|b| b.is_ascii_hexdigit())
            || files.is_empty()
            || files.len() > MAX_FILES
        {
            return Err(AgentError::InvalidSnapshot);
        }
        let mut seen = BTreeSet::new();
        let mut total = 0;
        let mut source = Vec::with_capacity(files.len());
        for (path, text) in files {
            if !allowed_path(&path) || !seen.insert(path.clone()) {
                return Err(AgentError::PathDenied);
            }
            if text.is_empty() || text.len() > MAX_FILE_BYTES || !valid_text(&text) {
                return Err(AgentError::InvalidSnapshot);
            }
            total += text.len();
            if total > MAX_TOTAL_BYTES {
                return Err(AgentError::InvalidSnapshot);
            }
            source.push(SourceFile { path, text });
        }
        source.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(Self {
            revision: revision.to_ascii_lowercase(),
            files: source,
        })
    }

    /// Read only explicitly selected regular UTF-8 Rust files in a trusted
    /// checkout. Reject symlink components and canonical escapes. Do not use
    /// a concurrently mutated or adversarial filesystem as a security sandbox.
    pub fn capture(root: &Path, revision: &str, paths: &[String]) -> Result<Self, AgentError> {
        if paths.is_empty()
            || paths.len() > MAX_FILES
            || revision.len() != 40
            || !revision.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(AgentError::InvalidSnapshot);
        }
        if !fs::symlink_metadata(root)
            .map_err(|_| AgentError::SourceRead)?
            .is_dir()
        {
            return Err(AgentError::PathDenied);
        }
        let root = fs::canonicalize(root).map_err(|_| AgentError::SourceRead)?;
        if !root.is_dir() {
            return Err(AgentError::SourceRead);
        }
        let mut files = Vec::new();
        let mut seen = BTreeSet::new();
        for path in paths {
            if !allowed_path(path) || !seen.insert(path) {
                return Err(AgentError::PathDenied);
            }
            let mut current = root.clone();
            let mut components = path.split('/').peekable();
            while let Some(part) = components.next() {
                current.push(part);
                let meta = fs::symlink_metadata(&current).map_err(|_| AgentError::SourceRead)?;
                if meta.file_type().is_symlink()
                    || (components.peek().is_some() && !meta.is_dir())
                    || (components.peek().is_none() && (!meta.is_file() || !single_link(&meta)))
                {
                    return Err(AgentError::PathDenied);
                }
            }
            let actual = fs::canonicalize(&current).map_err(|_| AgentError::SourceRead)?;
            if !actual.starts_with(&root) {
                return Err(AgentError::PathDenied);
            }
            let file = File::open(actual).map_err(|_| AgentError::SourceRead)?;
            let meta = file.metadata().map_err(|_| AgentError::SourceRead)?;
            if !meta.is_file() || !single_link(&meta) || meta.len() > MAX_FILE_BYTES as u64 {
                return Err(AgentError::InvalidSnapshot);
            }
            let mut bytes = Vec::new();
            file.take((MAX_FILE_BYTES + 1) as u64)
                .read_to_end(&mut bytes)
                .map_err(|_| AgentError::SourceRead)?;
            if bytes.len() > MAX_FILE_BYTES {
                return Err(AgentError::InvalidSnapshot);
            }
            let text = String::from_utf8(bytes).map_err(|_| AgentError::InvalidSnapshot)?;
            files.push((path.clone(), text));
        }
        Self::from_files(revision, files)
    }

    pub fn observations(&self) -> Vec<Observation> {
        self.files
            .iter()
            .map(|f| Observation {
                path: f.path.clone(),
                sha256: hash(&f.text),
                bytes: f.text.len(),
            })
            .collect()
    }

    pub(crate) fn text(&self, path: &str) -> Option<&str> {
        self.files
            .iter()
            .find(|f| f.path == path)
            .map(|f| f.text.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const REV: &str = "0123456789012345678901234567890123456789";

    #[test]
    fn portable_allowlist_rejects_escape_and_sensitive_paths() {
        for path in [
            "../src/a.rs",
            "/src/a.rs",
            "src/../a.rs",
            "src\\a.rs",
            "src/a.rs:stream",
            "src/con.rs",
            "src/lpt1.rs",
            "src/A.rs",
            "src/.hidden.rs",
            "src/credentials.rs",
            "src/security/policy.rs",
            "src/build.rs",
            "crates/seaf-core/src/lib.rs",
            "crates/security/src/lib.rs",
            "crates/auth-service/src/lib.rs",
            "crates/release-manager/src/lib.rs",
            ".github/workflows/ci.yml",
            "Cargo.toml",
            "crates/x/src/x.rs/extra",
        ] {
            assert!(!allowed_path(path), "{path}");
        }
        assert!(allowed_path("src/main.rs"));
        assert!(allowed_path("crates/caro-engine/src/engine/search.rs"));
    }

    #[test]
    fn hash_known_vector_and_snapshot_sorting() {
        assert_eq!(
            hash("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let s = Snapshot::from_files(
            REV,
            vec![
                ("src/z.rs".into(), "z".into()),
                ("src/a.rs".into(), "a".into()),
            ],
        )
        .unwrap();
        assert_eq!(s.observations()[0].path, "src/a.rs");
        assert!(Snapshot::from_files(
            REV,
            vec![
                ("src/a.rs".into(), "a".into()),
                ("src/a.rs".into(), "b".into())
            ]
        )
        .is_err());
    }

    #[test]
    fn reject_bidi_override_in_source() {
        let text = "fn value() {} // \u{202e} hidden";
        assert!(Snapshot::from_files(REV, vec![("src/math.rs".into(), text.into())]).is_err());
        assert!(valid_text("Tiếng Việt \n"));
    }

    #[cfg(unix)]
    #[test]
    fn reject_hard_link_and_root_alias() {
        use std::os::unix::fs::symlink;
        let root = crate::tests::TempDir::new();
        let export = root.0.join("export");
        fs::create_dir_all(export.join("src")).unwrap();
        fs::write(root.0.join("outside.rs"), "fn private() {}").unwrap();
        fs::hard_link(root.0.join("outside.rs"), export.join("src/copy.rs")).unwrap();
        assert!(matches!(
            Snapshot::capture(&export, REV, &["src/copy.rs".into()]),
            Err(AgentError::PathDenied)
        ));
        fs::write(export.join("src/ordinary.rs"), "fn ordinary() {}").unwrap();
        symlink(&export, root.0.join("alias")).unwrap();
        assert!(matches!(
            Snapshot::capture(&root.0.join("alias"), REV, &["src/ordinary.rs".into()]),
            Err(AgentError::PathDenied)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn reject_symlink_and_directory_escape() {
        use std::os::unix::fs::symlink;
        let root = crate::tests::TempDir::new();
        fs::create_dir(root.0.join("src")).unwrap();
        fs::write(root.0.join("outside.rs"), "private").unwrap();
        symlink(root.0.join("outside.rs"), root.0.join("src/link.rs")).unwrap();
        assert!(matches!(
            Snapshot::capture(&root.0, REV, &["src/link.rs".into()]),
            Err(AgentError::PathDenied)
        ));
    }
}
