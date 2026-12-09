//! Offline signed release verification. Never installs or executes an artifact,
//! writes installation state, accesses a signing key or contacts a release API.
use ring::{
    digest::{Context, SHA256},
    signature::{UnparsedPublicKey, ED25519},
};
use serde::{Deserialize, Serialize};
use std::{
    fmt,
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

pub const SIGNING_PREFIX: &[u8] = b"SEAF-RELEASE-MANIFEST-v1\0";
const MAX_METADATA: usize = 2 * 1024 * 1024;
const MAX_ARTIFACT: u64 = 512 * 1024 * 1024;
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Json(serde_json::Error),
    Invalid(&'static str),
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
fn check(ok: bool, why: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(why))
    }
}
fn hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn hex_bytes(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        write!(&mut s, "{b:02x}").expect("String write");
    }
    s
}
fn decode<const N: usize>(text: &str) -> Result<[u8; N]> {
    check(hex(text, N * 2), "invalid_hex")?;
    let mut bytes = [0; N];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16)
            .map_err(|_| Error::Invalid("invalid_hex"))?;
    }
    Ok(bytes)
}
fn sha(bytes: &[u8]) -> String {
    crate::quality::sha256(bytes)
}
pub fn read_metadata(path: &Path) -> Result<Vec<u8>> {
    let m = fs::symlink_metadata(path)?;
    check(
        m.is_file() && m.len() <= MAX_METADATA as u64,
        "metadata_file",
    )?;
    let f = File::open(path)?;
    check(f.metadata()?.is_file(), "metadata_not_regular")?;
    let mut b = Vec::new();
    f.take(MAX_METADATA as u64 + 1).read_to_end(&mut b)?;
    check(!b.is_empty() && b.len() <= MAX_METADATA, "metadata_size")?;
    Ok(b)
}
fn bounded(raw: &[u8]) -> Result<()> {
    check(
        !raw.is_empty() && raw.len() <= MAX_METADATA,
        "metadata_size",
    )
}

/// Stable numeric versions only. Reject prereleases, build tags, leading
/// zeros, missing fields and overflow rather than guessing their ordering.
pub(crate) fn version(s: &str) -> Result<[u32; 3]> {
    check(s.len() <= 32, "version_length")?;
    let mut parts = s.split('.');
    let mut result = [0; 3];
    for v in &mut result {
        let n = parts.next().ok_or(Error::Invalid("version_format"))?;
        check(
            !n.is_empty()
                && n.bytes().all(|b| b.is_ascii_digit())
                && (n == "0" || !n.starts_with('0')),
            "version_format",
        )?;
        *v = n.parse().map_err(|_| Error::Invalid("version_format"))?;
    }
    check(parts.next().is_none(), "version_format")?;
    Ok(result)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub version: String,
    pub sequence: u64,
    pub sha256: String,
    pub bytes: u64,
}
impl Artifact {
    pub(crate) fn validate(&self) -> Result<()> {
        version(&self.version)?;
        check(
            hex(&self.sha256, 64) && (1..=MAX_ARTIFACT).contains(&self.bytes),
            "artifact",
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    schema: String,
    application: String,
    channel: String,
    target: String,
    installed: Artifact,
}
pub(crate) fn scope(app: &str, channel: &str, target: &str) -> Result<()> {
    check(
        app == "caro-lab"
            && matches!(channel, "stable" | "preview")
            && matches!(
                target,
                "linux-x86_64" | "linux-aarch64" | "windows-x86_64" | "windows-aarch64"
            ),
        "release_scope",
    )
}
impl State {
    fn validate(&self) -> Result<()> {
        check(self.schema == "seaf-installation-state/1", "state_schema")?;
        scope(&self.application, &self.channel, &self.target)?;
        self.installed.validate()
    }
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: String,
    application: String,
    channel: String,
    target: String,
    previous: Artifact,
    next: Artifact,
    source_commit: String,
    ci_commit: String,
    reviewed_candidate_commit: String,
    quality_report_sha256: String,
    acceptance_evidence_sha256: String,
    ci_evidence_sha256: String,
    evaluator_public_key_sha256: String,
}
impl Manifest {
    fn validate(&self, state: &State, release_key_hash: &str, floor: &Artifact) -> Result<()> {
        check(self.schema == "seaf-release-manifest/1", "manifest_schema")?;
        scope(&self.application, &self.channel, &self.target)?;
        self.previous.validate()?;
        self.next.validate()?;
        check(
            self.application == state.application
                && self.channel == state.channel
                && self.target == state.target,
            "release_scope_changed",
        )?;
        check(
            self.previous == state.installed,
            "previous_installation_mismatch",
        )?;
        floor.validate()?;
        check(
            floor.sequence >= self.previous.sequence
                && version(&floor.version)? >= version(&self.previous.version)?
                && floor.sequence.checked_add(1) == Some(self.next.sequence)
                && version(&self.next.version)? > version(&floor.version)?
                && self.next.sha256 != self.previous.sha256
                && self.next.sha256 != floor.sha256,
            "downgrade_replay_or_version_gap",
        )?;
        check(
            [
                &self.source_commit,
                &self.ci_commit,
                &self.reviewed_candidate_commit,
            ]
            .iter()
            .all(|s| hex(s, 40))
                && self.source_commit == self.ci_commit
                && self.source_commit == self.reviewed_candidate_commit,
            "release_commit_binding",
        )?;
        check(
            [
                &self.quality_report_sha256,
                &self.acceptance_evidence_sha256,
                &self.ci_evidence_sha256,
                &self.evaluator_public_key_sha256,
            ]
            .iter()
            .all(|s| hex(s, 64))
                && self.evaluator_public_key_sha256 != release_key_hash,
            "evidence_or_key_role_binding",
        )?;
        Ok(())
    }
}
pub(crate) fn file_hash(path: &Path, expected: &Artifact) -> Result<()> {
    expected.validate()?;
    let m = fs::symlink_metadata(path)?;
    check(
        m.is_file() && m.len() == expected.bytes,
        "artifact_file_or_size",
    )?;
    let f = File::open(path)?;
    let m = f.metadata()?;
    check(
        m.is_file() && m.len() == expected.bytes,
        "artifact_opened_size",
    )?;
    let mut reader = f.take(expected.bytes + 1);
    let mut ctx = Context::new(&SHA256);
    let mut count = 0u64;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        count += n as u64;
        ctx.update(&buf[..n]);
    }
    check(
        count == expected.bytes && hex_bytes(ctx.finish().as_ref()) == expected.sha256,
        "artifact_hash_mismatch",
    )
}

pub struct Inputs<'a> {
    pub state: &'a [u8],
    pub manifest: &'a [u8],
    pub signature_hex: &'a str,
    pub public_key_hex: &'a str,
    pub installed_artifact: &'a Path,
    pub next_artifact: &'a Path,
    pub quality_report: &'a [u8],
    pub acceptance_evidence: &'a [u8],
    pub ci_evidence: &'a [u8],
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub schema: &'static str,
    pub application: String,
    pub channel: String,
    pub target: String,
    pub source_commit: String,
    pub previous: Artifact,
    pub next: Artifact,
    pub state_sha256: String,
    pub manifest_sha256: String,
    pub release_key_sha256: String,
    pub evaluator_public_key_sha256: String,
    pub quality_report_sha256: String,
    pub acceptance_evidence_sha256: String,
    pub ci_evidence_sha256: String,
    pub signature_verified: bool,
    pub installed_artifact_verified: bool,
    pub next_artifact_verified: bool,
    pub referenced_evidence_hashes_verified: bool,
    pub evidence_independently_reproduced: bool,
    pub installation_state_authenticated: bool,
    pub installation_authorized: bool,
    pub installed_state_changed: bool,
    pub production_changed: bool,
    pub decision: &'static str,
}

/// Verifies the exact bytes against an independently pinned release public
/// key. State is a caller-provided trusted anchor, not a secure monotonic
/// counter. The evidence files are bound by hash; their truth/quality and
/// provenance must be independently reviewed before signing and installing.
pub fn verify(i: Inputs<'_>) -> Result<Report> {
    verify_inner(i, None)
}

// Only the managed rollback store supplies a replayed high-water identity.
#[cfg(target_os = "linux")]
pub(crate) fn verify_after(i: Inputs<'_>, floor: &Artifact) -> Result<Report> {
    verify_inner(i, Some(floor))
}

fn verify_inner(i: Inputs<'_>, floor: Option<&Artifact>) -> Result<Report> {
    for raw in [
        i.state,
        i.manifest,
        i.quality_report,
        i.acceptance_evidence,
        i.ci_evidence,
    ] {
        bounded(raw)?;
    }
    let key = decode::<32>(i.public_key_hex)?;
    let sig = decode::<64>(i.signature_hex)?;
    let mut message = SIGNING_PREFIX.to_vec();
    message.extend_from_slice(i.manifest);
    UnparsedPublicKey::new(&ED25519, key)
        .verify(&message, &sig)
        .map_err(|_| Error::Invalid("release_signature"))?;
    let key_hash = sha(&key);
    let state: State = serde_json::from_slice(i.state)?;
    let m: Manifest = serde_json::from_slice(i.manifest)?;
    state.validate()?;
    m.validate(&state, &key_hash, floor.unwrap_or(&state.installed))?;
    check(
        sha(i.quality_report) == m.quality_report_sha256
            && sha(i.acceptance_evidence) == m.acceptance_evidence_sha256
            && sha(i.ci_evidence) == m.ci_evidence_sha256,
        "referenced_evidence_hash",
    )?;
    file_hash(i.installed_artifact, &m.previous)?;
    file_hash(i.next_artifact, &m.next)?;
    Ok(Report {
        schema: "seaf-release-verification/1",
        application: m.application,
        channel: m.channel,
        target: m.target,
        source_commit: m.source_commit,
        previous: m.previous,
        next: m.next,
        state_sha256: sha(i.state),
        manifest_sha256: sha(i.manifest),
        release_key_sha256: key_hash,
        evaluator_public_key_sha256: m.evaluator_public_key_sha256,
        quality_report_sha256: m.quality_report_sha256,
        acceptance_evidence_sha256: m.acceptance_evidence_sha256,
        ci_evidence_sha256: m.ci_evidence_sha256,
        signature_verified: true,
        installed_artifact_verified: true,
        next_artifact_verified: true,
        referenced_evidence_hashes_verified: true,
        evidence_independently_reproduced: false,
        installation_state_authenticated: false,
        installation_authorized: false,
        installed_state_changed: false,
        production_changed: false,
        decision: "verified_for_operator_review_only",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::TempDir;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    const Q: &[u8] = b"synthetic quality evidence";
    const A: &[u8] = b"synthetic acceptance evidence";
    const C: &[u8] = b"synthetic ci evidence";
    fn fixture() -> (State, Manifest) {
        let prev = Artifact {
            version: "1.0.0".into(),
            sequence: 7,
            sha256: sha(b"old"),
            bytes: 3,
        };
        let next = Artifact {
            version: "1.0.1".into(),
            sequence: 8,
            sha256: sha(b"new"),
            bytes: 3,
        };
        let s = State {
            schema: "seaf-installation-state/1".into(),
            application: "caro-lab".into(),
            channel: "stable".into(),
            target: "linux-x86_64".into(),
            installed: prev.clone(),
        };
        let commit = "a".repeat(40);
        let m = Manifest {
            schema: "seaf-release-manifest/1".into(),
            application: s.application.clone(),
            channel: s.channel.clone(),
            target: s.target.clone(),
            previous: prev,
            next,
            source_commit: commit.clone(),
            ci_commit: commit.clone(),
            reviewed_candidate_commit: commit,
            quality_report_sha256: sha(Q),
            acceptance_evidence_sha256: sha(A),
            ci_evidence_sha256: sha(C),
            evaluator_public_key_sha256: "c".repeat(64),
        };
        (s, m)
    }
    fn run(
        s: &State,
        m: &Manifest,
        old: &[u8],
        new: &[u8],
        quality: &[u8],
        wrong_key: bool,
    ) -> Result<Report> {
        let d = TempDir::new();
        let a = d.0.join("old.bin");
        let b = d.0.join("new.bin");
        fs::write(&a, old)?;
        fs::write(&b, new)?;
        let state = serde_json::to_vec(s)?;
        let manifest = serde_json::to_vec(m)?;
        // Test-only key, never a production release key.
        let key = Ed25519KeyPair::from_seed_unchecked(&[66; 32]).unwrap();
        let other = Ed25519KeyPair::from_seed_unchecked(&[67; 32]).unwrap();
        let mut msg = SIGNING_PREFIX.to_vec();
        msg.extend_from_slice(&manifest);
        let sig = hex_bytes(key.sign(&msg).as_ref());
        let pubkey = hex_bytes(if wrong_key {
            other.public_key().as_ref()
        } else {
            key.public_key().as_ref()
        });
        verify(Inputs {
            state: &state,
            manifest: &manifest,
            signature_hex: &sig,
            public_key_hex: &pubkey,
            installed_artifact: &a,
            next_artifact: &b,
            quality_report: quality,
            acceptance_evidence: A,
            ci_evidence: C,
        })
    }
    #[test]
    fn signed_release_is_review_only() {
        let (s, m) = fixture();
        let r = run(&s, &m, b"old", b"new", Q, false).unwrap();
        assert_eq!(r.decision, "verified_for_operator_review_only");
        assert!(r.signature_verified && r.next_artifact_verified && r.installed_artifact_verified);
        assert!(
            !r.installation_authorized
                && !r.production_changed
                && !r.installation_state_authenticated
        );
    }
    #[test]
    fn tampering_and_wrong_signer_fail() {
        let (s, m) = fixture();
        assert!(run(&s, &m, b"old", b"bad", Q, false).is_err());
        assert!(run(&s, &m, b"bad", b"new", Q, false).is_err());
        assert!(run(&s, &m, b"old", b"new", b"other", false).is_err());
        assert!(run(&s, &m, b"old", b"new", Q, true).is_err());
    }
    #[test]
    fn blocks_replay_downgrade_wrong_platform_and_commit() {
        let (mut s, mut m) = fixture();
        m.next.version = "0.9.9".into();
        assert!(run(&s, &m, b"old", b"new", Q, false).is_err());
        m.next.version = "1.0.1".into();
        m.next.sequence = 9;
        assert!(run(&s, &m, b"old", b"new", Q, false).is_err());
        m.next.sequence = 8;
        m.target = "windows-x86_64".into();
        assert!(run(&s, &m, b"old", b"new", Q, false).is_err());
        m.target = s.target.clone();
        m.ci_commit = "b".repeat(40);
        assert!(run(&s, &m, b"old", b"new", Q, false).is_err());
        m.ci_commit = m.source_commit.clone();
        s.installed = m.next.clone();
        assert!(run(&s, &m, b"new", b"new", Q, false).is_err());
    }
    #[test]
    fn canonical_version_and_key_separation() {
        for bad in [
            "1.0",
            "01.0.0",
            "1.0.0-rc.1",
            "1.0.0+build",
            "1.0.0.0",
            "4294967296.0.0",
        ] {
            assert!(version(bad).is_err());
        }
        assert!(version("10.0.0").unwrap() > version("2.99.99").unwrap());
        let (s, mut m) = fixture();
        let key = Ed25519KeyPair::from_seed_unchecked(&[66; 32]).unwrap();
        m.evaluator_public_key_sha256 = sha(key.public_key().as_ref());
        assert!(run(&s, &m, b"old", b"new", Q, false).is_err());
    }
}
