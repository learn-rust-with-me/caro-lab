//! Linux-only Git review handoff. A fixed plumbing workflow creates one local
//! experimental ref in an explicitly trusted bare repository. No checkout,
//! network, push, merge, signing, arbitrary Git command or generated code run.
use crate::{
    evolution::{Session, Stage},
    sandbox::{self, staging::Tree},
    snapshot,
    spec::{Implementation, PlanBundle},
    FilePatch,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const GIT: &str = "/usr/bin/git";
const MAX_OUTPUT: usize = 16 * 1024 * 1024;
const ZERO: &str = "0000000000000000000000000000000000000000";
type Entries = BTreeMap<String, (String, String)>;
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Json(serde_json::Error),
    Invalid(&'static str),
    GitFailed,
    Timeout,
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;
fn check(b: bool, s: &'static str) -> Result<()> {
    if b {
        Ok(())
    } else {
        Err(Error::Invalid(s))
    }
}
fn oid(s: &str) -> bool {
    s.len() == 40
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn reference(slug: &str) -> Result<String> {
    check(
        !slug.is_empty()
            && slug.len() <= 48
            && slug.as_bytes()[0].is_ascii_alphanumeric()
            && slug
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
        "experiment_name",
    )?;
    Ok(format!("refs/heads/seaf/experiment/{slug}"))
}

fn git(repo: &Path, index: Option<&Path>, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>> {
    let mut c = Command::new(GIT);
    c.env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LANG", "C")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_AUTHOR_NAME", "SEAF Experiment")
        .env("GIT_AUTHOR_EMAIL", "seaf@localhost")
        .env("GIT_COMMITTER_NAME", "SEAF Experiment")
        .env("GIT_COMMITTER_EMAIL", "seaf@localhost")
        .current_dir("/")
        .arg("--git-dir")
        .arg(repo)
        .args([
            "--no-pager",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "commit.gpgSign=false",
            "-c",
            "protocol.allow=never",
            "-c",
            "gc.auto=0",
            "-c",
            "maintenance.auto=false",
        ])
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        });
    if let Some(index) = index {
        c.env("GIT_INDEX_FILE", index);
    }
    let mut child = c.spawn()?;
    let stdout = child.stdout.take().expect("piped");
    let reader = thread::spawn(move || -> io::Result<Vec<u8>> {
        let mut data = Vec::new();
        stdout.take(MAX_OUTPUT as u64 + 1).read_to_end(&mut data)?;
        Ok(data)
    });
    let writer = input.map(|bytes| {
        let mut stdin = child.stdin.take().expect("piped");
        let data = bytes.to_vec();
        thread::spawn(move || stdin.write_all(&data))
    });
    let deadline = Instant::now() + Duration::from_secs(60);
    let outcome = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Ok(s),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(Error::Timeout);
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(e.into());
            }
        }
    };
    let data = reader.join().map_err(|_| Error::GitFailed)??;
    if let Some(w) = writer {
        w.join().map_err(|_| Error::GitFailed)??;
    }
    if !outcome?.success() {
        return Err(Error::GitFailed);
    }
    check(data.len() <= MAX_OUTPUT, "git_output_limit")?;
    Ok(data)
}
fn git_text(
    repo: &Path,
    index: Option<&Path>,
    args: &[&str],
    input: Option<&[u8]>,
) -> Result<String> {
    String::from_utf8(git(repo, index, args, input)?)
        .map(|s| s.trim().to_owned())
        .map_err(|_| Error::Invalid("git_output_utf8"))
}
fn git_oid(
    repo: &Path,
    index: Option<&Path>,
    args: &[&str],
    input: Option<&[u8]>,
) -> Result<String> {
    let s = git_text(repo, index, args, input)?;
    check(oid(&s), "git_object_id")?;
    Ok(s)
}
fn parse_entries(bytes: &[u8]) -> Result<Entries> {
    let mut entries = Entries::new();
    check(
        bytes.is_empty() || bytes.last() == Some(&0),
        "git_tree_termination",
    )?;
    for line in bytes.split(|b| *b == 0).filter(|s| !s.is_empty()) {
        let s = std::str::from_utf8(line).map_err(|_| Error::Invalid("git_tree_utf8"))?;
        let (header, path) = s
            .split_once('\t')
            .ok_or(Error::Invalid("git_tree_record"))?;
        let p: Vec<_> = header.split(' ').collect();
        check(
            p.len() == 3
                && matches!(p[0], "100644" | "100755")
                && p[1] == "blob"
                && oid(p[2])
                && !path.is_empty()
                && path.len() <= 512
                && entries.len() < 20_000,
            "git_tree_entry",
        )?;
        check(
            entries
                .insert(path.into(), (p[0].into(), p[2].into()))
                .is_none(),
            "duplicate_git_path",
        )?;
    }
    Ok(entries)
}
fn entries(repo: &Path, object: &str) -> Result<Entries> {
    check(oid(object), "git_tree_object")?;
    parse_entries(&git(
        repo,
        None,
        &["ls-tree", "-r", "--full-tree", "-z", object],
        None,
    )?)
}
fn validate_repo(repo: &Path) -> Result<PathBuf> {
    check(fs::symlink_metadata(repo)?.is_dir(), "bare_repo_directory")?;
    let repo = fs::canonicalize(repo)?;
    check(
        git_text(&repo, None, &["rev-parse", "--is-bare-repository"], None)? == "true"
            && git_text(&repo, None, &["rev-parse", "--show-object-format"], None)? == "sha1",
        "trusted_bare_sha1_required",
    )?;
    check(
        git_text(&repo, None, &["rev-parse", "--show-ref-format"], None)? == "files",
        "files_ref_backend_required",
    )?;
    // A dedicated complete repository must not use alternate object stores,
    // grafts, shallow history or partial-clone lazy fetch.
    for p in [
        "objects/info/alternates",
        "objects/info/http-alternates",
        "info/grafts",
        "shallow",
    ] {
        match fs::symlink_metadata(repo.join(p)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Ok(_) => return Err(Error::Invalid("unsupported_git_object_store")),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(repo)
}
struct Review {
    repo: PathBuf,
    reference: String,
    base: String,
    baseline: Entries,
    candidate: Entries,
    patches: Vec<FilePatch>,
    ticket: Value,
}
fn prepare(session: &Path, export: &Path, repo: &Path, slug: &str) -> Result<Review> {
    let s = Session::open(session).map_err(|_| Error::Invalid("session"))?;
    check(s.stage() == Stage::Handoff, "handoff_required")?;
    let status = s.status();
    let p = PlanBundle::from_json(
        &s.artifact("plan")
            .map_err(|_| Error::Invalid("plan"))?
            .to_string(),
    )
    .map_err(|_| Error::Invalid("plan"))?;
    let i = Implementation::from_json(
        &s.artifact("implementation")
            .map_err(|_| Error::Invalid("implementation"))?
            .to_string(),
    )
    .map_err(|_| Error::Invalid("implementation"))?;
    let h = s
        .artifact("handoff")
        .map_err(|_| Error::Invalid("handoff"))?;
    let report = s
        .artifact("sandbox")
        .map_err(|_| Error::Invalid("sandbox_report"))?;
    let plan_sha = p.digest().map_err(|_| Error::Invalid("plan_digest"))?;
    let impl_sha = i
        .digest()
        .map_err(|_| Error::Invalid("implementation_digest"))?;
    let tree = Tree::capture(export).map_err(|_| Error::Invalid("export"))?;
    tree.validate(&p, &i, &plan_sha, &impl_sha)
        .map_err(|_| Error::Invalid("patch_binding"))?;
    let next = tree
        .candidate(&i)
        .map_err(|_| Error::Invalid("candidate"))?;
    let baseline_sha = tree.digest();
    let candidate_sha = next.digest();
    check(
        status["baseline_sha256"] == baseline_sha
            && report["inspection"]["baseline_sha256"] == baseline_sha
            && report["inspection"]["candidate_sha256"] == candidate_sha
            && h["candidate_sha256"] == candidate_sha
            && h["release_eligible"] == false
            && h["production_changed"] == false
            && h["plan_sha256"] == plan_sha
            && h["implementation_sha256"] == impl_sha,
        "handoff_binding",
    )?;
    let repo = validate_repo(repo)?;
    let export = fs::canonicalize(export)?;
    let session = fs::canonicalize(session)?;
    check(
        !repo.starts_with(&export)
            && !export.starts_with(&repo)
            && !repo.starts_with(&session)
            && !session.starts_with(&repo),
        "repository_must_be_separate",
    )?;
    let base = p.revision().to_owned();
    check(
        oid(&base)
            && git_oid(
                &repo,
                None,
                &["rev-parse", "--verify", &format!("{base}^{{commit}}")],
                None,
            )? == base,
        "base_commit",
    )?;
    let baseline = tree.git_entries();
    check(
        entries(&repo, &base)? == baseline,
        "git_base_tree_differs_from_reviewed_export",
    )?;
    let candidate = next.git_entries();
    let reference = reference(slug)?;
    let repo_label = repo
        .to_str()
        .ok_or(Error::Invalid("repository_path_utf8"))?;
    let ticket = json!({"schema":"seaf-git-ticket/1","repository":repo_label,
        "application":status["application"],"session_head_sha256":s.head_sha256(),
        "reference":reference,"base_commit":base,
        "base_tree":git_oid(&repo,None,&["rev-parse","--verify",&format!("{base}^{{tree}}")],None)?,
        "baseline_sha256":baseline_sha,"candidate_sha256":candidate_sha,
        "plan_sha256":plan_sha,"implementation_sha256":impl_sha,
        "scope":"local_experimental_ref_only","release_eligible":false});
    Ok(Review {
        repo,
        reference,
        base,
        baseline,
        candidate,
        patches: i.patches,
        ticket,
    })
}
fn envelope(ticket: &Value) -> Value {
    json!({"ticket_sha256":snapshot::hash(&ticket.to_string()),"ticket":ticket})
}
/// Read-only ticket for an already handed-off session.
pub fn ticket(session: &Path, export: &Path, repo: &Path, slug: &str) -> Result<Value> {
    Ok(envelope(&prepare(session, export, repo, slug)?.ticket))
}

fn write_blob(
    repo: &Path,
    index: &Path,
    path: &str,
    mode: &str,
    expected: &str,
    content: &[u8],
) -> Result<()> {
    let blob = git_oid(
        repo,
        Some(index),
        &["hash-object", "-w", "--stdin", "--no-filters"],
        Some(content),
    )?;
    check(blob == expected, "candidate_blob_mismatch")?;
    git(
        repo,
        Some(index),
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("{mode},{blob},{path}"),
        ],
        None,
    )?;
    Ok(())
}
fn create_objects(
    repo: &Path,
    index: &Path,
    base: &str,
    baseline: &Entries,
    candidate: &Entries,
    patches: &[FilePatch],
) -> Result<(String, String)> {
    check(
        oid(base) && entries(repo, base)? == *baseline,
        "base_tree_changed",
    )?;
    check(
        !index.exists() && baseline.len() == candidate.len(),
        "temporary_index_or_scope",
    )?;
    git(repo, Some(index), &["read-tree", base], None)?;
    for p in patches {
        check(snapshot::allowed_path(&p.path), "patch_scope")?;
        let (mode, blob) = candidate
            .get(&p.path)
            .ok_or(Error::Invalid("candidate_path"))?;
        check(
            baseline.get(&p.path).is_some_and(|(m, _)| m == mode),
            "file_mode_changed",
        )?;
        write_blob(repo, index, &p.path, mode, blob, p.replacement.as_bytes())?;
    }
    let tree = git_oid(repo, Some(index), &["write-tree"], None)?;
    check(
        entries(repo, &tree)? == *candidate,
        "candidate_git_tree_mismatch",
    )?;
    let commit = git_oid(
        repo,
        Some(index),
        &[
            "commit-tree",
            &tree,
            "-p",
            base,
            "-m",
            "SEAF: reviewed experimental candidate",
        ],
        None,
    )?;
    check(
        git_oid(
            repo,
            None,
            &["rev-parse", "--verify", &format!("{commit}^{{tree}}")],
            None,
        )? == tree
            && git_text(
                repo,
                None,
                &["rev-list", "--parents", "-n", "1", &commit],
                None,
            )? == format!("{commit} {base}"),
        "created_commit_binding",
    )?;
    Ok((tree, commit))
}
fn create_ref(repo: &Path, refname: &str, commit: &str) -> Result<()> {
    let slug = refname
        .strip_prefix("refs/heads/seaf/experiment/")
        .ok_or(Error::Invalid("ref_scope"))?;
    check(reference(slug)? == refname && oid(commit), "ref_scope")?;
    // The dedicated trusted repository uses ordinary files-backed refs.
    // Reject any existing loose ref (including dangling symbolic refs) and
    // any symlink/non-directory component, before compare-and-create.
    let mut current = repo.to_path_buf();
    let mut parts = refname.split('/').peekable();
    while let Some(part) = parts.next() {
        current.push(part);
        match fs::symlink_metadata(&current) {
            Ok(m) if parts.peek().is_some() && m.is_dir() => {}
            Ok(_) => return Err(Error::Invalid("existing_or_unsafe_ref")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    // Atomic compare-and-create. Never update an existing ref, even when it
    // already points to the same object. No branch/HEAD is checked out.
    git(
        repo,
        None,
        &["update-ref", "--no-deref", refname, commit, ZERO],
        None,
    )?;
    check(
        git_oid(
            repo,
            None,
            &["show-ref", "--verify", "--hash", refname],
            None,
        )? == commit,
        "ref_verification",
    )
}
fn write_json(path: &Path, v: &Value) -> Result<()> {
    let mut o = OpenOptions::new();
    o.create_new(true).write(true);
    use std::os::unix::fs::OpenOptionsExt;
    o.mode(0o600);
    let mut f = o.open(path)?;
    f.write_all(&serde_json::to_vec_pretty(v)?)?;
    f.sync_all()?;
    File::open(path.parent().ok_or(Error::Invalid("evidence_parent"))?)?.sync_all()?;
    Ok(())
}
/// Explicit operator-confirmed local review commit, not a release. A partial
/// output directory is an investigation record; do not auto-delete or retry.
pub fn commit(
    session: &Path,
    export: &Path,
    repo: &Path,
    slug: &str,
    confirmed: &str,
    output: &Path,
) -> Result<Value> {
    let r = prepare(session, export, repo, slug)?;
    let e = envelope(&r.ticket);
    check(e["ticket_sha256"] == confirmed, "ticket_digest_mismatch")?;
    let parent = fs::canonicalize(
        output
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?;
    let out = parent.join(output.file_name().ok_or(Error::Invalid("output_path"))?);
    check(
        !out.starts_with(&r.repo)
            && !out.starts_with(fs::canonicalize(export)?)
            && !out.starts_with(fs::canonicalize(session)?),
        "output_must_be_separate",
    )?;
    sandbox::private_dir(&out).map_err(|_| Error::Invalid("new_evidence_directory"))?;
    File::open(&parent)?.sync_all()?;
    write_json(&out.join("intent.json"), &e)?;
    let (tree, commit) = create_objects(
        &r.repo,
        &out.join("index"),
        &r.base,
        &r.baseline,
        &r.candidate,
        &r.patches,
    )?;
    let result = json!({"schema":"seaf-git-handoff/1","ticket_sha256":confirmed,
        "reference":r.reference,"parent_commit":r.base,"candidate_tree":tree,"candidate_commit":commit,
        "session_head_sha256":r.ticket["session_head_sha256"],"candidate_sha256":r.ticket["candidate_sha256"],
        "production_changed":false,"pushed":false,"merged":false,"release_eligible":false});
    write_json(&out.join("objects.json"), &result)?;
    create_ref(&r.repo, &r.reference, &commit)?;
    write_json(&out.join("receipt.json"), &result)?;
    Ok(result)
}

/// Bind the independent evaluator to the actual local experimental commit,
/// not a candidate-supplied receipt or an unverified model claim.
pub fn quality_binding(
    session: &Path,
    export: &Path,
    repo: &Path,
    slug: &str,
    candidate_commit: &str,
) -> Result<crate::quality::Binding> {
    let r = prepare(session, export, repo, slug)?;
    check(oid(candidate_commit), "candidate_commit")?;
    check(
        git_oid(
            &r.repo,
            None,
            &["show-ref", "--verify", "--hash", &r.reference],
            None,
        )? == candidate_commit,
        "candidate_ref_mismatch",
    )?;
    check(
        git_text(
            &r.repo,
            None,
            &["rev-list", "--parents", "-n", "1", candidate_commit],
            None,
        )? == format!("{candidate_commit} {}", r.base),
        "candidate_parent_mismatch",
    )?;
    check(
        entries(&r.repo, candidate_commit)? == r.candidate,
        "candidate_tree_mismatch",
    )?;
    let tree = git_oid(
        &r.repo,
        None,
        &[
            "rev-parse",
            "--verify",
            &format!("{candidate_commit}^{{tree}}"),
        ],
        None,
    )?;
    let field = |key: &str| {
        r.ticket[key]
            .as_str()
            .map(str::to_owned)
            .ok_or(Error::Invalid("ticket_binding"))
    };
    let binding = crate::quality::Binding {
        application: field("application")?,
        base_commit: r.base.clone(),
        candidate_commit: candidate_commit.into(),
        candidate_tree: tree,
        baseline_sha256: field("baseline_sha256")?,
        candidate_sha256: field("candidate_sha256")?,
        plan_sha256: field("plan_sha256")?,
        implementation_sha256: field("implementation_sha256")?,
        session_head_sha256: field("session_head_sha256")?,
    };
    binding
        .validate()
        .map_err(|_| Error::Invalid("quality_binding_scope"))?;
    Ok(binding)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fixture, tests::TempDir};
    #[test]
    fn local_git_plumbing_creates_only_new_experimental_ref() {
        let d = TempDir::new();
        let repo = d.0.join("review.git");
        let status = Command::new(GIT)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args(["init", "--bare", "--object-format=sha1"])
            .arg(&repo)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success());
        let repo = validate_repo(&repo).unwrap();
        let export = d.0.join("export");
        fs::create_dir(&export).unwrap();
        fs::create_dir(export.join("src")).unwrap();
        let files = [
            ("Cargo.toml", "[workspace]\n"),
            ("Cargo.lock", "version = 4\n"),
            (fixture::PATH, fixture::SOURCE),
        ];
        for (p, s) in files {
            fs::write(export.join(p), s).unwrap();
        }
        let old = Tree::capture(&export).unwrap().git_entries();
        let index = d.0.join("initial-index");
        for (p, s) in files {
            let (mode, blob) = &old[p];
            write_blob(&repo, &index, p, mode, blob, s.as_bytes()).unwrap();
        }
        let tree = git_oid(&repo, Some(&index), &["write-tree"], None).unwrap();
        let base = git_oid(
            &repo,
            Some(&index),
            &["commit-tree", &tree, "-m", "trusted fixture"],
            None,
        )
        .unwrap();
        git(
            &repo,
            None,
            &["update-ref", "refs/heads/master", &base, ZERO],
            None,
        )
        .unwrap();
        assert_eq!(entries(&repo, &base).unwrap(), old);
        let replacement = fixture::SOURCE.replace("value + 1", "value.saturating_add(1)");
        fs::write(export.join(fixture::PATH), &replacement).unwrap();
        let new = Tree::capture(&export).unwrap().git_entries();
        let patch = FilePatch {
            path: fixture::PATH.into(),
            base_sha256: snapshot::hash(fixture::SOURCE),
            result_sha256: snapshot::hash(&replacement),
            original: fixture::SOURCE.into(),
            replacement,
        };
        let (_, commit) = create_objects(
            &repo,
            &d.0.join("candidate-index"),
            &base,
            &old,
            &new,
            &[patch],
        )
        .unwrap();
        let reference = reference("fixture").unwrap();
        create_ref(&repo, &reference, &commit).unwrap();
        assert!(create_ref(&repo, &reference, &base).is_err());
        assert!(create_ref(&repo, "refs/heads/master", &commit).is_err());
        let dangling = "refs/heads/seaf/experiment/dangling";
        git(
            &repo,
            None,
            &["symbolic-ref", dangling, "refs/heads/not-created"],
            None,
        )
        .unwrap();
        assert!(create_ref(&repo, dangling, &commit).is_err());
        assert_eq!(
            git_text(&repo, None, &["symbolic-ref", dangling], None).unwrap(),
            "refs/heads/not-created"
        );
        assert!(!repo.join("refs/heads/not-created").exists());
        assert_eq!(
            git_oid(
                &repo,
                None,
                &["show-ref", "--verify", "--hash", "refs/heads/master"],
                None
            )
            .unwrap(),
            base
        );
        assert_eq!(entries(&repo, &commit).unwrap(), new);
        assert_eq!(
            git_oid(
                &repo,
                None,
                &["show-ref", "--verify", "--hash", &reference],
                None
            )
            .unwrap(),
            commit
        );
    }
    #[test]
    fn invalid_tree_and_ref_scope_are_rejected() {
        for name in ["../master", "x/y", "master.lock", "-option", "UPPER", ""] {
            assert!(reference(name).is_err());
        }
        assert!(parse_entries(
            b"120000 blob aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\tsrc/link.rs\0"
        )
        .is_err());
        assert!(
            parse_entries(b"100644 blob aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\tsrc/a.rs")
                .is_err()
        );
        let d = TempDir::new();
        fs::create_dir(d.0.join("src")).unwrap();
        fs::write(d.0.join("Cargo.toml"), "[workspace]").unwrap();
        fs::write(d.0.join("Cargo.lock"), "version = 4").unwrap();
        fs::write(d.0.join(fixture::PATH), fixture::SOURCE).unwrap();
        // Session and export must be separate; build a separate export.
        let e = d.0.join("export");
        fs::create_dir(&e).unwrap();
        fs::create_dir(e.join("src")).unwrap();
        for p in ["Cargo.toml", "Cargo.lock", fixture::PATH] {
            fs::copy(d.0.join(p), e.join(p)).unwrap();
        }
        let s = d.0.join("session");
        Session::create(
            &s,
            &e,
            "fixture",
            fixture::REV,
            fixture::OBJECTIVE,
            &[fixture::PATH.into()],
        )
        .unwrap();
        assert!(matches!(
            ticket(&s, &e, &d.0.join("nonexistent"), "x"),
            Err(Error::Invalid("handoff_required"))
        ));
    }
}
