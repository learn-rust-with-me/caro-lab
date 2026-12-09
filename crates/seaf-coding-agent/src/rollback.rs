//! Managed artifact-slot registry and crash-safe trial/rollback transitions.
//! Linux, trusted private local filesystem. No execution, real app install,
//! service stop/start, migration, release publishing or signing keys.
use crate::{
    quality::sha256,
    release::{self, Artifact},
};
use ring::{
    rand::{SecureRandom, SystemRandom},
    signature::{UnparsedPublicKey, ED25519},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const HEALTH_PREFIX: &[u8] = b"SEAF-TRIAL-HEALTH-v1\0";
const MAX_EVENTS: usize = 129;
const MAX_EVENT: usize = 32 * 1024;
const MAX_HEALTH: usize = 4096;
const MAX_STORAGE: u64 = 2 * 1024 * 1024 * 1024;
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Json(serde_json::Error),
    Release(release::Error),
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
impl From<release::Error> for Error {
    fn from(e: release::Error) -> Self {
        Self::Release(e)
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;
fn require(ok: bool, reason: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(reason))
    }
}
fn hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn decode<const N: usize>(s: &str) -> Result<[u8; N]> {
    require(hex(s, N * 2), "invalid_hex")?;
    let mut result = [0; N];
    for (i, b) in result.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16)
            .map_err(|_| Error::Invalid("invalid_hex"))?;
    }
    Ok(result)
}
fn random_name() -> Result<String> {
    let mut b = [0u8; 16];
    SystemRandom::new()
        .fill(&mut b)
        .map_err(|_| Error::Invalid("randomness"))?;
    Ok(b.iter().map(|b| format!("{b:02x}")).collect())
}
fn now() -> Result<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|_| Error::Invalid("clock_before_epoch"))
}
fn sync_dir(p: &Path) -> Result<()> {
    File::open(p)?.sync_all()?;
    Ok(())
}
fn private_dir(p: &Path) -> Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    let mut d = fs::DirBuilder::new();
    d.mode(0o700);
    d.create(p)?;
    Ok(())
}
fn fresh(p: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(p)
}
fn ensure_dir(p: &Path) -> Result<()> {
    require(fs::symlink_metadata(p)?.is_dir(), "not_local_directory")
}
fn limited(p: &Path, max: usize) -> Result<Vec<u8>> {
    let m = fs::symlink_metadata(p)?;
    require(m.is_file() && m.len() <= max as u64, "bounded_regular_file")?;
    let f = File::open(p)?;
    require(f.metadata()?.is_file(), "bounded_regular_file")?;
    let mut b = Vec::new();
    f.take(max as u64 + 1).read_to_end(&mut b)?;
    require(!b.is_empty() && b.len() <= max, "file_size")?;
    Ok(b)
}
fn event_path(root: &Path, n: usize) -> PathBuf {
    root.join("journal").join(format!("event-{n:03}.json"))
}
fn blob(root: &Path, a: &Artifact) -> PathBuf {
    root.join("blobs").join(&a.sha256)
}
fn verify_blob(root: &Path, a: &Artifact) -> Result<()> {
    Ok(release::file_hash(&blob(root, a), a)?)
}

// Publish fully synced immutable files, never a partially written event.
// Both staging and final directories must be on the same local filesystem.
// If sync fails after link, the outcome is unknown: reopen and inspect.
fn publish(root: &Path, dest: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = root.join("staging").join(random_name()?);
    let mut f = fresh(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    fs::hard_link(&tmp, dest)?;
    sync_dir(dest.parent().ok_or(Error::Invalid("destination_parent"))?)?;
    fs::remove_file(&tmp)?;
    sync_dir(&root.join("staging"))?;
    Ok(())
}
fn storage_used(root: &Path) -> Result<u64> {
    let mut bytes = 0u64;
    let mut count = 0usize;
    for dir in ["blobs", "staging", "journal"] {
        for entry in fs::read_dir(root.join(dir))? {
            let entry = entry?;
            count += 1;
            require(count <= 1024, "store_file_count")?;
            let m = fs::symlink_metadata(entry.path())?;
            require(m.is_file(), "unexpected_store_entry")?;
            bytes = bytes
                .checked_add(m.len())
                .ok_or(Error::Invalid("storage_overflow"))?;
        }
    }
    Ok(bytes)
}
fn stage(root: &Path, source: &Path, a: &Artifact) -> Result<()> {
    release::file_hash(source, a)?;
    let dest = blob(root, a);
    match fs::symlink_metadata(&dest) {
        Ok(_) => return verify_blob(root, a),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    // Include partial/orphan files. No automatic deletion or garbage collection.
    require(
        storage_used(root)?
            .checked_add(a.bytes)
            .is_some_and(|n| n <= MAX_STORAGE),
        "store_capacity",
    )?;
    let tmp = root.join("staging").join(random_name()?);
    let mut f = fresh(&tmp)?;
    let source = File::open(source)?;
    require(source.metadata()?.is_file(), "artifact_not_regular")?;
    let n = io::copy(&mut source.take(a.bytes + 1), &mut f)?;
    require(n == a.bytes, "artifact_copy_size")?;
    f.set_permissions(fs::Permissions::from_mode(0o400))?;
    f.sync_all()?;
    release::file_hash(&tmp, a)?;
    fs::hard_link(&tmp, &dest)?;
    sync_dir(&root.join("blobs"))?;
    fs::remove_file(&tmp)?;
    sync_dir(&root.join("staging"))?;
    verify_blob(root, a)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub application: String,
    pub channel: String,
    pub target: String,
    pub release_public_key_hex: String,
    pub health_public_key_hex: String,
    pub initial: Artifact,
}
impl Policy {
    fn validate(&self) -> Result<()> {
        release::scope(&self.application, &self.channel, &self.target)?;
        self.initial.validate()?;
        require(
            hex(&self.release_public_key_hex, 64)
                && hex(&self.health_public_key_hex, 64)
                && self.release_public_key_hex != self.health_public_key_hex,
            "distinct_pinned_keys",
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Trial {
    artifact: Artifact,
    started: u64,
    deadline: u64,
    ticket_sha256: String,
    manifest_sha256: String,
    release_report_sha256: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Failure {
    Unhealthy,
    Deadline,
    ClockRegression,
    ArtifactInvalid,
    OperatorAbort,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Change {
    Init {
        policy: Policy,
    },
    Begin {
        trial: Trial,
    },
    Commit {
        health_raw: String,
        health_signature: String,
        checked_at: u64,
    },
    Rollback {
        reason: Failure,
        checked_at: u64,
        health_raw: Option<String>,
        health_signature: Option<String>,
    },
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    schema: u32,
    seq: usize,
    previous_sha256: Option<String>,
    change: Change,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Health {
    schema: String,
    trial_head_sha256: String,
    artifact_sha256: String,
    healthy: bool,
    observed_at: u64,
}
fn validate_health(
    policy: &Policy,
    t: &Trial,
    head: &str,
    raw: &str,
    sig: &str,
    checked: u64,
) -> Result<Health> {
    require(!raw.is_empty() && raw.len() <= MAX_HEALTH, "health_size")?;
    let key = decode::<32>(&policy.health_public_key_hex)?;
    let signature = decode::<64>(sig)?;
    let mut msg = HEALTH_PREFIX.to_vec();
    msg.extend_from_slice(raw.as_bytes());
    UnparsedPublicKey::new(&ED25519, key)
        .verify(&msg, &signature)
        .map_err(|_| Error::Invalid("health_signature"))?;
    let h: Health = serde_json::from_str(raw)?;
    require(
        h.schema == "seaf-trial-health/1"
            && h.trial_head_sha256 == head
            && h.artifact_sha256 == t.artifact.sha256
            && h.observed_at >= t.started
            && h.observed_at <= checked
            && checked < t.deadline,
        "health_binding_or_expiry",
    )?;
    Ok(h)
}

struct History {
    policy: Policy,
    stable: Artifact,
    high_water: Artifact,
    trial: Option<Trial>,
    attempted: BTreeSet<String>,
    head: String,
    next: usize,
    last: String,
}
impl History {
    fn from_init(policy: Policy, sha: String) -> Result<Self> {
        policy.validate()?;
        let a = policy.initial.clone();
        Ok(Self {
            policy,
            stable: a.clone(),
            high_water: a.clone(),
            trial: None,
            attempted: BTreeSet::from([a.sha256]),
            head: sha,
            next: 1,
            last: "initialized".into(),
        })
    }
    fn next_artifact(&self, a: &Artifact) -> Result<()> {
        a.validate()?;
        require(
            self.trial.is_none()
                && self.high_water.sequence.checked_add(1) == Some(a.sequence)
                && release::version(&a.version)? > release::version(&self.high_water.version)?
                && !self.attempted.contains(&a.sha256),
            "trial_sequence_version_or_replay",
        )
    }
    fn apply(&mut self, e: Event, sha: String) -> Result<()> {
        require(
            e.schema == 1
                && e.seq == self.next
                && e.previous_sha256.as_deref() == Some(self.head.as_str()),
            "journal_chain",
        )?;
        match e.change {
            Change::Init { .. } => return Err(Error::Invalid("duplicate_init")),
            Change::Begin { trial } => {
                self.next_artifact(&trial.artifact)?;
                require(
                    trial
                        .deadline
                        .checked_sub(trial.started)
                        .is_some_and(|n| (30..=86400).contains(&n))
                        && [
                            &trial.ticket_sha256,
                            &trial.manifest_sha256,
                            &trial.release_report_sha256,
                        ]
                        .iter()
                        .all(|s| hex(s, 64))
                        && self.next + 1 < MAX_EVENTS,
                    "trial_record",
                )?;
                self.attempted.insert(trial.artifact.sha256.clone());
                self.high_water = trial.artifact.clone();
                self.trial = Some(trial);
                self.last = "trial_started".into();
            }
            Change::Commit {
                health_raw,
                health_signature,
                checked_at,
            } => {
                let t = self.trial.as_ref().ok_or(Error::Invalid("no_trial"))?;
                let h = validate_health(
                    &self.policy,
                    t,
                    &self.head,
                    &health_raw,
                    &health_signature,
                    checked_at,
                )?;
                require(h.healthy, "health_not_passed")?;
                self.stable = t.artifact.clone();
                self.trial = None;
                self.last = "trial_committed".into();
            }
            Change::Rollback {
                reason,
                checked_at,
                health_raw,
                health_signature,
            } => {
                let t = self.trial.as_ref().ok_or(Error::Invalid("no_trial"))?;
                match reason {
                    Failure::Unhealthy => {
                        let raw = health_raw
                            .as_deref()
                            .ok_or(Error::Invalid("health_missing"))?;
                        let sig = health_signature
                            .as_deref()
                            .ok_or(Error::Invalid("health_missing"))?;
                        require(
                            !validate_health(&self.policy, t, &self.head, raw, sig, checked_at)?
                                .healthy,
                            "health_not_failed",
                        )?;
                    }
                    _ => {
                        require(
                            health_raw.is_none() && health_signature.is_none(),
                            "unexpected_health",
                        )?;
                        match reason {
                            Failure::Deadline => {
                                require(checked_at >= t.deadline, "deadline_not_reached")?
                            }
                            Failure::ClockRegression => {
                                require(checked_at < t.started, "clock_not_regressed")?
                            }
                            _ => {}
                        }
                    }
                }
                self.trial = None;
                self.last = serde_json::to_value(reason)?
                    .as_str()
                    .ok_or(Error::Invalid("rollback_reason"))?
                    .to_owned();
            }
        }
        self.head = sha;
        self.next += 1;
        Ok(())
    }
    fn state(&self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec(
            &json!({"schema":"seaf-installation-state/1","application":self.policy.application,
            "channel":self.policy.channel,"target":self.policy.target,"installed":self.stable}),
        )?)
    }
}

/// All access is serialized by an advisory file lock held for the lifetime of
/// Store, including read/status. A process death releases the OS lock. Never
/// delete or replace the lock file. This is not protection against hostile
/// writers; only cooperating processes on a trusted local filesystem.
pub struct Store {
    root: PathBuf,
    _lock: File,
    h: History,
    poisoned: bool,
}
impl Store {
    pub fn init(root: &Path, policy: Policy, initial_file: &Path) -> Result<Self> {
        policy.validate()?;
        release::file_hash(initial_file, &policy.initial)?;
        let parent = fs::canonicalize(
            root.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        )?;
        let root = parent.join(root.file_name().ok_or(Error::Invalid("store_path"))?);
        private_dir(&root)?;
        sync_dir(&parent)?;
        for name in ["journal", "blobs", "staging"] {
            private_dir(&root.join(name))?;
        }
        let lock = fresh(&root.join("writer.lock"))?;
        lock.try_lock().map_err(|_| Error::Invalid("store_busy"))?;
        lock.sync_all()?;
        sync_dir(&root)?;
        stage(&root, initial_file, &policy.initial)?;
        let e = Event {
            schema: 1,
            seq: 0,
            previous_sha256: None,
            change: Change::Init {
                policy: policy.clone(),
            },
        };
        let bytes = serde_json::to_vec(&e)?;
        publish(&root, &event_path(&root, 0), &bytes)?;
        let h = History::from_init(policy, sha256(&bytes))?;
        Ok(Self {
            root,
            _lock: lock,
            h,
            poisoned: false,
        })
    }
    pub fn open(root: &Path) -> Result<Self> {
        ensure_dir(root)?;
        let root = fs::canonicalize(root)?;
        for name in ["journal", "blobs", "staging"] {
            ensure_dir(&root.join(name))?;
        }
        let lock_path = root.join("writer.lock");
        require(fs::symlink_metadata(&lock_path)?.is_file(), "lock_file")?;
        let lock = OpenOptions::new().read(true).write(true).open(lock_path)?;
        require(lock.metadata()?.is_file(), "lock_file")?;
        lock.try_lock().map_err(|_| Error::Invalid("store_busy"))?;
        let mut count = 0usize;
        for item in fs::read_dir(root.join("journal"))? {
            let name = item?
                .file_name()
                .into_string()
                .map_err(|_| Error::Invalid("event_name"))?;
            let seq = name
                .strip_prefix("event-")
                .and_then(|s| s.strip_suffix(".json"))
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or(Error::Invalid("event_name"))?;
            require(
                seq < MAX_EVENTS && name == format!("event-{seq:03}.json"),
                "event_name",
            )?;
            count += 1;
            require(count <= MAX_EVENTS, "journal_limit")?;
        }
        require(count > 0, "uninitialized_store")?;
        let raw = limited(&event_path(&root, 0), MAX_EVENT)?;
        let first: Event = serde_json::from_slice(&raw)?;
        require(
            first.schema == 1 && first.seq == 0 && first.previous_sha256.is_none(),
            "init_record",
        )?;
        let Change::Init { policy } = first.change else {
            return Err(Error::Invalid("init_record"));
        };
        let mut h = History::from_init(policy, sha256(&raw))?;
        for n in 1..count {
            let raw = limited(&event_path(&root, n), MAX_EVENT)?;
            h.apply(serde_json::from_slice(&raw)?, sha256(&raw))?;
        }
        Ok(Self {
            root,
            _lock: lock,
            h,
            poisoned: false,
        })
    }
    fn append(&mut self, change: Change) -> Result<()> {
        require(
            !self.poisoned && self.h.next < MAX_EVENTS,
            "reopen_store_or_journal_limit",
        )?;
        let event = Event {
            schema: 1,
            seq: self.h.next,
            previous_sha256: Some(self.h.head.clone()),
            change,
        };
        let raw = serde_json::to_vec(&event)?;
        require(raw.len() <= MAX_EVENT, "event_size")?;
        // Validate the transition using an independent reconstructed history
        // before publishing; no live state changes on a rejected transition.
        let mut next = History {
            policy: self.h.policy.clone(),
            stable: self.h.stable.clone(),
            high_water: self.h.high_water.clone(),
            trial: self.h.trial.clone(),
            attempted: self.h.attempted.clone(),
            head: self.h.head.clone(),
            next: self.h.next,
            last: self.h.last.clone(),
        };
        next.apply(event, sha256(&raw))?;
        if let Err(e) = publish(&self.root, &event_path(&self.root, self.h.next), &raw) {
            // The event might be durable despite a later I/O error. No use of
            // stale in-memory state; close and replay the journal first.
            self.poisoned = true;
            return Err(e);
        }
        self.h = next;
        Ok(())
    }
    pub fn status(&self) -> Value {
        json!({"schema":"seaf-rollback-status/1","application":self.h.policy.application,
            "channel":self.h.policy.channel,"target":self.h.policy.target,
            "stable":self.h.stable,"high_water":self.h.high_water,"trial":self.h.trial,
            "stage":if self.h.trial.is_some(){"trial"}else{"stable"},
            "last_transition":self.h.last,"head_sha256":self.h.head,"event_count":self.h.next,
            "reconciliation_required":self.h.trial.is_some()||self.poisoned,"journal_reopen_required":self.poisoned,"store_only":true,
            "state_authenticated":false,"production_changed":false,"installation_authorized":false})
    }
    pub(crate) fn check_stable(&self) -> Result<()> {
        require(!self.poisoned, "reopen_store_required")?;
        verify_blob(&self.root, &self.h.stable)
    }
    fn reviewed(&self, i: &Update<'_>) -> Result<(release::Report, Value)> {
        require(
            self.h.trial.is_none() && self.h.next + 1 < MAX_EVENTS,
            "trial_pending_or_journal_full",
        )?;
        require((30..=86400).contains(&i.window_seconds), "trial_window")?;
        self.check_stable()?;
        let state = self.h.state()?;
        let report = release::verify_after(
            release::Inputs {
                state: &state,
                manifest: i.manifest,
                signature_hex: i.signature_hex,
                public_key_hex: &self.h.policy.release_public_key_hex,
                installed_artifact: &blob(&self.root, &self.h.stable),
                next_artifact: i.artifact,
                quality_report: i.quality_report,
                acceptance_evidence: i.acceptance_evidence,
                ci_evidence: i.ci_evidence,
            },
            &self.h.high_water,
        )?;
        self.h.next_artifact(&report.next)?;
        // Key separation includes the health observer; it cannot also be the evaluator.
        let health_key_hash = sha256(&decode::<32>(&self.h.policy.health_public_key_hex)?);
        require(
            report.release_key_sha256 != health_key_hash
                && report.evaluator_public_key_sha256 != health_key_hash,
            "key_separation",
        )?;
        let ticket = json!({"schema":"seaf-trial-ticket/1","head_sha256":self.h.head,
            "stable":self.h.stable,"high_water":self.h.high_water,"next":report.next,
            "release_report_sha256":sha256(&serde_json::to_vec(&report)?),"manifest_sha256":report.manifest_sha256,
            "window_seconds":i.window_seconds,"store_only":true,"production_changed":false});
        let digest = sha256(&serde_json::to_vec(&ticket)?);
        Ok((report, json!({"ticket_sha256":digest,"ticket":ticket})))
    }
    pub fn ticket(&self, i: &Update<'_>) -> Result<Value> {
        Ok(self.reviewed(i)?.1)
    }
    pub fn begin(&mut self, i: &Update<'_>, confirmed: &str) -> Result<Value> {
        self.begin_at(i, confirmed, now()?)
    }
    fn begin_at(&mut self, i: &Update<'_>, confirmed: &str, time: u64) -> Result<Value> {
        let (report, ticket) = self.reviewed(i)?;
        require(
            ticket["ticket_sha256"] == confirmed,
            "ticket_digest_mismatch",
        )?;
        stage(&self.root, i.artifact, &report.next)?;
        self.check_stable()?;
        let trial = Trial {
            artifact: report.next,
            started: time,
            deadline: time
                .checked_add(i.window_seconds)
                .ok_or(Error::Invalid("clock_overflow"))?,
            ticket_sha256: confirmed.into(),
            manifest_sha256: report.manifest_sha256,
            release_report_sha256: ticket["ticket"]["release_report_sha256"]
                .as_str()
                .ok_or(Error::Invalid("ticket_report"))?
                .into(),
        };
        self.append(Change::Begin { trial })?;
        Ok(self.status())
    }
    fn fallback_reason(&self, time: u64) -> Option<Failure> {
        self.h.trial.as_ref().and_then(|t| {
            if time < t.started {
                Some(Failure::ClockRegression)
            } else if time >= t.deadline {
                Some(Failure::Deadline)
            } else if verify_blob(&self.root, &t.artifact).is_err() {
                Some(Failure::ArtifactInvalid)
            } else {
                None
            }
        })
    }
    fn rollback(&mut self, reason: Failure, time: u64, health: Option<(&str, &str)>) -> Result<()> {
        // A corrupt stable slot is never returned as a recovery candidate.
        self.check_stable()?;
        let (raw, sig) = health.map_or((None, None), |(raw, sig)| {
            (Some(raw.to_owned()), Some(sig.to_owned()))
        });
        self.append(Change::Rollback {
            reason,
            checked_at: time,
            health_raw: raw,
            health_signature: sig,
        })
    }
    pub fn reconcile(&mut self) -> Result<Value> {
        self.reconcile_at(now()?)
    }
    fn reconcile_at(&mut self, time: u64) -> Result<Value> {
        self.check_stable()?;
        if let Some(reason) = self.fallback_reason(time) {
            self.rollback(reason, time, None)?;
        }
        Ok(self.status())
    }
    pub fn health(&mut self, raw: &str, signature: &str) -> Result<Value> {
        self.health_at(raw, signature, now()?)
    }
    fn health_at(&mut self, raw: &str, signature: &str, time: u64) -> Result<Value> {
        self.check_stable()?;
        if let Some(reason) = self.fallback_reason(time) {
            self.rollback(reason, time, None)?;
            return Ok(self.status());
        }
        let t = self.h.trial.as_ref().ok_or(Error::Invalid("no_trial"))?;
        let h = validate_health(&self.h.policy, t, &self.h.head, raw, signature, time)?;
        if h.healthy {
            verify_blob(&self.root, &t.artifact)?;
            self.append(Change::Commit {
                health_raw: raw.into(),
                health_signature: signature.into(),
                checked_at: time,
            })?;
        } else {
            self.rollback(Failure::Unhealthy, time, Some((raw, signature)))?;
        }
        Ok(self.status())
    }
    pub fn abort(&mut self, expected_head: &str) -> Result<Value> {
        require(
            self.h.trial.is_some() && self.h.head == expected_head,
            "trial_head_mismatch",
        )?;
        self.rollback(Failure::OperatorAbort, now()?, None)?;
        Ok(self.status())
    }
    /// Select the slot only after reconciliation and hash validation. Returns
    /// data for an external launcher; this module never launches a process.
    pub fn resolve(&mut self) -> Result<Value> {
        self.reconcile()?;
        let a = self
            .h
            .trial
            .as_ref()
            .map_or(&self.h.stable, |t| &t.artifact);
        verify_blob(&self.root, a)?;
        Ok(json!({"schema":"seaf-artifact-selection/1","artifact":a,
            "path":blob(&self.root,a),"trial":self.h.trial.is_some(),"head_sha256":self.h.head,
            "execution_authorized":false,"production_changed":false}))
    }
}

pub struct Update<'a> {
    pub manifest: &'a [u8],
    pub signature_hex: &'a str,
    pub artifact: &'a Path,
    pub quality_report: &'a [u8],
    pub acceptance_evidence: &'a [u8],
    pub ci_evidence: &'a [u8],
    pub window_seconds: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::TempDir;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    const Q: &[u8] = b"synthetic quality";
    const A: &[u8] = b"synthetic acceptance";
    const C: &[u8] = b"synthetic ci";
    fn hx(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }
    fn release_key() -> Ed25519KeyPair {
        Ed25519KeyPair::from_seed_unchecked(&[81; 32]).unwrap()
    }
    fn health_key() -> Ed25519KeyPair {
        Ed25519KeyPair::from_seed_unchecked(&[82; 32]).unwrap()
    }
    fn sign(key: &Ed25519KeyPair, prefix: &[u8], raw: &[u8]) -> String {
        let mut msg = prefix.to_vec();
        msg.extend_from_slice(raw);
        hx(key.sign(&msg).as_ref())
    }
    fn artifact(version: &str, sequence: u64, bytes: &[u8]) -> Artifact {
        Artifact {
            version: version.into(),
            sequence,
            sha256: sha256(bytes),
            bytes: bytes.len() as u64,
        }
    }
    fn init(d: &TempDir) -> Store {
        let old = d.0.join("initial");
        fs::write(&old, b"stable").unwrap();
        Store::init(
            &d.0.join("store"),
            Policy {
                application: "caro-lab".into(),
                channel: "preview".into(),
                target: "linux-x86_64".into(),
                release_public_key_hex: hx(release_key().public_key().as_ref()),
                health_public_key_hex: hx(health_key().public_key().as_ref()),
                initial: artifact("1.0.0", 7, b"stable"),
            },
            &old,
        )
        .unwrap()
    }
    fn manifest(s: &Store, next: &Artifact) -> Vec<u8> {
        let commit = "a".repeat(40);
        serde_json::to_vec(&json!({"schema":"seaf-release-manifest/1","application":"caro-lab","channel":"preview",
            "target":"linux-x86_64","previous":s.h.stable,"next":next,"source_commit":commit,"ci_commit":commit,
            "reviewed_candidate_commit":commit,"quality_report_sha256":sha256(Q),"acceptance_evidence_sha256":sha256(A),
            "ci_evidence_sha256":sha256(C),"evaluator_public_key_sha256":"c".repeat(64)})).unwrap()
    }
    fn prepare(s: &Store, a: &Artifact, p: &Path) -> (Vec<u8>, String) {
        let raw = manifest(s, a);
        let sig = sign(&release_key(), release::SIGNING_PREFIX, &raw);
        assert!(p.exists());
        (raw, sig)
    }
    fn update<'a>(raw: &'a [u8], sig: &'a str, p: &'a Path) -> Update<'a> {
        Update {
            manifest: raw,
            signature_hex: sig,
            artifact: p,
            quality_report: Q,
            acceptance_evidence: A,
            ci_evidence: C,
            window_seconds: 60,
        }
    }
    fn begin(s: &mut Store, a: &Artifact, p: &Path, time: u64) {
        let (raw, sig) = prepare(s, a, p);
        let u = update(&raw, &sig, p);
        let t = s.ticket(&u).unwrap();
        let sha = t["ticket_sha256"].as_str().unwrap();
        assert!(s.begin_at(&u, "wrong", time).is_err());
        s.begin_at(&u, sha, time).unwrap();
    }
    fn health(s: &Store, good: bool, time: u64) -> (String, String) {
        let t = s.h.trial.as_ref().unwrap();
        let raw=json!({"schema":"seaf-trial-health/1","trial_head_sha256":s.h.head,"artifact_sha256":t.artifact.sha256,
            "healthy":good,"observed_at":time}).to_string();
        let sig = sign(&health_key(), HEALTH_PREFIX, raw.as_bytes());
        (raw, sig)
    }
    #[test]
    fn successful_trial_reopens_and_commits_only_signed_health() {
        let d = TempDir::new();
        let mut s = init(&d);
        let p = d.0.join("new");
        fs::write(&p, b"candidate").unwrap();
        let a = artifact("1.0.1", 8, b"candidate");
        begin(&mut s, &a, &p, 100);
        assert_eq!(s.h.stable.version, "1.0.0");
        assert_eq!(s.h.trial.as_ref().unwrap().artifact, a);
        assert!(Store::open(&s.root).is_err()); // exclusive writer lock
        let root = s.root.clone();
        drop(s);
        let mut s = Store::open(&root).unwrap();
        let (raw, sig) = health(&s, true, 120);
        assert!(s.health_at(&raw, &"0".repeat(128), 120).is_err());
        s.health_at(&raw, &sig, 120).unwrap();
        assert_eq!(s.h.stable, a);
        assert!(s.h.trial.is_none());
        assert!(s.health_at(&raw, &sig, 121).is_err());
        drop(s);
        let s = Store::open(&root).unwrap();
        assert_eq!(s.h.stable, a);
        assert_eq!(s.h.last, "trial_committed");
        assert!(blob(&root, &s.h.policy.initial).exists());
    }
    #[test]
    fn failed_trial_rolls_back_and_burns_version_and_sequence() {
        let d = TempDir::new();
        let mut s = init(&d);
        let p = d.0.join("new");
        fs::write(&p, b"candidate").unwrap();
        let a = artifact("1.0.1", 8, b"candidate");
        begin(&mut s, &a, &p, 100);
        let (raw, sig) = health(&s, false, 120);
        s.health_at(&raw, &sig, 120).unwrap();
        assert_eq!(s.h.stable.version, "1.0.0");
        assert_eq!(s.h.high_water, a);
        let (raw, sig) = prepare(&s, &a, &p);
        assert!(s.ticket(&update(&raw, &sig, &p)).is_err());
        let second = d.0.join("new2");
        fs::write(&second, b"fixed candidate").unwrap();
        let b = artifact("1.0.2", 9, b"fixed candidate");
        begin(&mut s, &b, &second, 130);
        s.reconcile_at(190).unwrap();
        assert!(s.h.trial.is_none());
        assert_eq!(s.h.high_water, b);
        assert_eq!(s.h.stable.version, "1.0.0");
        assert_eq!(s.h.last, "deadline");
        let root = s.root.clone();
        drop(s);
        assert_eq!(Store::open(&root).unwrap().h.high_water, b);
    }
    #[test]
    fn corrupted_trial_reverts_but_corrupted_stable_blocks() {
        let d = TempDir::new();
        let mut s = init(&d);
        let p = d.0.join("new");
        fs::write(&p, b"candidate").unwrap();
        let a = artifact("1.0.1", 8, b"candidate");
        begin(&mut s, &a, &p, 100);
        fs::remove_file(blob(&s.root, &a)).unwrap();
        s.reconcile_at(120).unwrap();
        assert_eq!(s.h.last, "artifact_invalid");
        fs::remove_file(blob(&s.root, &s.h.stable)).unwrap();
        assert!(s.resolve().is_err());
    }
    #[test]
    fn interrupted_staging_and_journal_tampering() {
        let d = TempDir::new();
        let mut s = init(&d);
        let p = d.0.join("new");
        fs::write(&p, b"candidate").unwrap();
        let a = artifact("1.0.1", 8, b"candidate");
        stage(&s.root, &p, &a).unwrap();
        fs::write(s.root.join("staging").join("partial"), b"unfinished").unwrap();
        let root = s.root.clone();
        drop(s);
        s = Store::open(&root).unwrap();
        assert!(s.h.trial.is_none());
        begin(&mut s, &a, &p, 100);
        s.reconcile_at(99).unwrap();
        assert_eq!(s.h.last, "clock_regression");
        drop(s);
        fs::write(event_path(&root, 1), b"{}").unwrap();
        assert!(Store::open(&root).is_err());
    }
    #[test]
    fn stale_ticket_and_manual_abort_preserve_stable() {
        let d = TempDir::new();
        let mut s = init(&d);
        let p = d.0.join("new");
        fs::write(&p, b"candidate").unwrap();
        let a = artifact("1.0.1", 8, b"candidate");
        begin(&mut s, &a, &p, 100);
        assert!(s.abort("incorrect-head").is_err());
        let head = s.h.head.clone();
        s.abort(&head).unwrap();
        assert_eq!(s.h.last, "operator_abort");
        assert_eq!(s.h.stable.version, "1.0.0");
        let r = s.resolve().unwrap();
        assert_eq!(r["trial"], false);
        assert_eq!(r["artifact"]["sha256"], s.h.policy.initial.sha256);
        let next = d.0.join("newer");
        fs::write(&next, b"new candidate").unwrap();
        let b = artifact("1.0.2", 9, b"new candidate");
        let (raw, sig) = prepare(&s, &b, &next);
        let u = update(&raw, &sig, &next);
        let t = s.ticket(&u).unwrap();
        let sha = t["ticket_sha256"].as_str().unwrap();
        let mut changed = update(&raw, &sig, &next);
        changed.window_seconds = 120;
        assert!(s.begin_at(&changed, sha, 130).is_err());
        assert!(s.h.trial.is_none());
    }
    #[test]
    fn failed_journal_publish_requires_reopen() {
        let d = TempDir::new();
        let mut s = init(&d);
        let p = d.0.join("new");
        fs::write(&p, b"candidate").unwrap();
        let a = artifact("1.0.1", 8, b"candidate");
        let (raw, sig) = prepare(&s, &a, &p);
        let u = update(&raw, &sig, &p);
        let t = s.ticket(&u).unwrap();
        // Simulate a conflicting event file created by a fault or another
        // noncooperating writer. Atomic publication must not overwrite it.
        fs::write(event_path(&s.root, 1), b"corrupt").unwrap();
        assert!(s
            .begin_at(&u, t["ticket_sha256"].as_str().unwrap(), 100)
            .is_err());
        assert!(s.poisoned);
        assert!(s.resolve().is_err());
        assert!(s.ticket(&u).is_err());
        assert_eq!(fs::read(event_path(&s.root, 1)).unwrap(), b"corrupt");
    }
    #[test]
    fn wrong_health_identity_and_reused_bytes_are_rejected() {
        let d = TempDir::new();
        let mut s = init(&d);
        let p = d.0.join("new");
        fs::write(&p, b"candidate").unwrap();
        let a = artifact("1.0.1", 8, b"candidate");
        begin(&mut s, &a, &p, 100);
        let (raw, _) = health(&s, true, 120);
        let mut v: Value = serde_json::from_str(&raw).unwrap();
        v["trial_head_sha256"] = json!("a".repeat(64));
        let raw = v.to_string();
        let sig = sign(&health_key(), HEALTH_PREFIX, raw.as_bytes());
        assert!(s.health_at(&raw, &sig, 120).is_err());
        s.reconcile_at(160).unwrap();
        let again = artifact("1.0.2", 9, b"candidate");
        let (raw, sig) = prepare(&s, &again, &p);
        assert!(s.ticket(&update(&raw, &sig, &p)).is_err());
    }
}
