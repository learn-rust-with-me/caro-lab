//! Validate exact replacement proposals without applying them to disk.
use crate::{
    snapshot::{hash, valid_text, Snapshot, MAX_FILES, MAX_FILE_BYTES},
    AgentError,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    path: String,
    before: String,
    after: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditSet {
    edits: Vec<Edit>,
}

/// A review-only structured patch, including exact full-file base and result.
/// There is intentionally no apply(), subprocess, or filesystem write API.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilePatch {
    pub path: String,
    pub base_sha256: String,
    pub result_sha256: String,
    pub original: String,
    pub replacement: String,
}

impl FilePatch {
    pub fn matches_base(&self, snapshot: &Snapshot) -> bool {
        snapshot
            .text(&self.path)
            .is_some_and(|s| s == self.original && hash(s) == self.base_sha256)
    }
}

pub(crate) fn validate(snapshot: &Snapshot, change: &str) -> Result<Vec<FilePatch>, AgentError> {
    if change.len() > 8192 {
        return Err(AgentError::InvalidPatch);
    }
    let edits: EditSet = serde_json::from_str(change).map_err(|_| AgentError::InvalidPatch)?;
    if edits.edits.is_empty() || edits.edits.len() > MAX_FILES {
        return Err(AgentError::InvalidPatch);
    }
    let mut used = BTreeSet::new();
    let mut patches = Vec::new();
    for edit in edits.edits {
        let base = snapshot.text(&edit.path).ok_or(AgentError::PathDenied)?;
        if !used.insert(edit.path.clone())
            || edit.before.is_empty()
            || edit.before.len() > 4096
            || edit.after.len() > 4096
            || edit.before == edit.after
            || !valid_text(&edit.before)
            || !valid_text(&edit.after)
        {
            return Err(AgentError::InvalidPatch);
        }
        let start = base.find(&edit.before).ok_or(AgentError::StalePatch)?;
        // rfind also catches overlapping occurrences that match_indices can miss.
        if base.rfind(&edit.before) != Some(start) {
            return Err(AgentError::AmbiguousPatch);
        }
        let mut result = base.to_owned();
        result.replace_range(start..start + edit.before.len(), &edit.after);
        if result.trim().is_empty() || result.len() > MAX_FILE_BYTES {
            return Err(AgentError::InvalidPatch);
        }
        patches.push(FilePatch {
            path: edit.path,
            base_sha256: hash(base),
            result_sha256: hash(&result),
            original: base.to_owned(),
            replacement: result,
        });
    }
    patches.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(patches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn fixture() -> Snapshot {
        Snapshot::from_files(
            crate::tests::REV,
            vec![(
                "src/math.rs".into(),
                "fn value() -> i32 { 1 }\n// aaa\n".into(),
            )],
        )
        .unwrap()
    }

    fn change(path: &str, before: &str, after: &str) -> String {
        json!({"edits":[{"path":path,"before":before,"after":after}]}).to_string()
    }

    #[test]
    fn exact_preview_and_stale_detection() {
        let snapshot = fixture();
        let patches = validate(&snapshot, &change("src/math.rs", "{ 1 }", "{ 2 }")).unwrap();
        assert!(patches[0].matches_base(&snapshot));
        assert_eq!(patches[0].replacement, "fn value() -> i32 { 2 }\n// aaa\n");
        assert_ne!(patches[0].result_sha256, patches[0].base_sha256);
        let newer = Snapshot::from_files(
            crate::tests::REV,
            vec![("src/math.rs".into(), "// changed".into())],
        )
        .unwrap();
        assert!(!patches[0].matches_base(&newer));
    }

    #[test]
    fn reject_unlisted_ambiguous_stale_or_multiple_edits() {
        let s = fixture();
        assert_eq!(
            validate(&s, &change("src/other.rs", "1", "2")).err(),
            Some(AgentError::PathDenied)
        );
        assert_eq!(
            validate(&s, &change("src/math.rs", "aa", "x")).err(),
            Some(AgentError::AmbiguousPatch)
        );
        assert_eq!(
            validate(&s, &change("src/math.rs", "missing", "x")).err(),
            Some(AgentError::StalePatch)
        );
        assert!(validate(&s, &change("src/math.rs", "1", "1")).is_err());
        assert!(validate(&s, &json!({"edits":[{"path":"src/math.rs","before":"1","after":"2"},{"path":"src/math.rs","before":"aaa","after":"b"}]}).to_string()).is_err());
        assert!(validate(
            &s,
            r#"{"edits":[{"path":"src/math.rs","before":"1","after":"2","execute":true}]}"#
        )
        .is_err());
    }
}
