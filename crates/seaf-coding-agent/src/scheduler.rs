//! Bounded, operator-enrolled Linux scheduler. One dispatch per tick.
//! Local planning only; no unattended implementation, execution or release.
//! Trusted private filesystem, operator, clock and loopback model service.
use crate::{
    budget_ledger::Ledger,
    evolution::{Session, Stage},
    quality::sha256,
    rollback::Store,
    sandbox, Options,
};
use ring::rand::{SecureRandom, SystemRandom};
use seaf_ai_provider::{
    AiProvider, Budget, Error as ProviderError, HttpProvider, Kind, Price, ProviderFuture, Request,
    Route, Router, Task,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MAX_JOBS: usize = 32;
const MAX_DISPATCHES: u64 = 1024;
const MAX_EVENTS: usize = 2049;
const MAX_RECORD: usize = 128 * 1024;
pub const MAX_TICK_SECONDS: u64 = 300;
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
fn check(ok: bool, reason: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(reason))
    }
}
fn hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 48
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
fn now() -> Result<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|_| Error::Invalid("clock"))
}
fn dir(p: &Path) -> Result<()> {
    let mut d = fs::DirBuilder::new();
    d.mode(0o700);
    d.create(p)?;
    Ok(())
}
fn sync(p: &Path) -> Result<()> {
    File::open(p)?.sync_all()?;
    Ok(())
}
fn fresh(p: &Path) -> io::Result<File> {
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(p)
}
fn path_ok(p: &Path) -> bool {
    p.is_absolute()
        && p.to_str()
            .is_some_and(|s| s.len() <= 1024 && !s.chars().any(char::is_control))
        && p.components().all(|c| {
            matches!(
                c,
                std::path::Component::RootDir | std::path::Component::Normal(_)
            )
        })
}
fn existing(p: &Path) -> Result<()> {
    check(
        path_ok(p) && fs::symlink_metadata(p)?.is_dir() && fs::canonicalize(p)? == p,
        "canonical_directory",
    )
}
fn overlap(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}
fn bounded(path: &Path) -> Result<Vec<u8>> {
    let m = fs::symlink_metadata(path)?;
    check(m.is_file() && m.len() <= MAX_RECORD as u64, "record_file")?;
    let f = File::open(path)?;
    check(f.metadata()?.is_file(), "record_file")?;
    let mut b = Vec::new();
    f.take(MAX_RECORD as u64 + 1).read_to_end(&mut b)?;
    check(!b.is_empty() && b.len() <= MAX_RECORD, "record_size")?;
    Ok(b)
}
fn event_path(root: &Path, n: usize) -> PathBuf {
    root.join("journal").join(format!("event-{n:04}.json"))
}
fn publish(root: &Path, path: &Path, b: &[u8]) -> Result<()> {
    check(b.len() <= MAX_RECORD, "record_size")?;
    let mut random = [0u8; 16];
    SystemRandom::new()
        .fill(&mut random)
        .map_err(|_| Error::Invalid("randomness"))?;
    let tmp = root.join("staging").join(
        random
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect::<String>(),
    );
    let mut f = fresh(&tmp)?;
    f.write_all(b)?;
    f.sync_all()?;
    fs::hard_link(&tmp, path)?;
    sync(path.parent().ok_or(Error::Invalid("parent"))?)?;
    fs::remove_file(tmp)?;
    sync(&root.join("staging"))?;
    Ok(())
}
fn stopped(root: &Path) -> Result<bool> {
    match fs::symlink_metadata(root.join("STOP")) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
/// A persistent one-way dispatch stop, writable without the scheduler lock.
/// An already in-flight call cannot be revoked; the next tick cannot start.
pub fn emergency_stop(root: &Path) -> Result<()> {
    existing(root)?;
    check(
        fs::symlink_metadata(root.join("writer.lock"))?.is_file(),
        "scheduler_root",
    )?;
    if stopped(root)? {
        return Ok(());
    }
    match fresh(&root.join("STOP")) {
        Ok(mut f) => {
            f.write_all(b"operator emergency stop\n")?;
            f.sync_all()?;
            sync(root)
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e.into()),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalKind {
    Ollama,
    LlamaCpp,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalModel {
    pub provider: LocalKind,
    pub model: String,
    pub port: u16,
    pub phase_tokens: u64,
    pub input_allowance: u64,
    pub max_output: u64,
    pub request_seconds: u64,
}
impl LocalModel {
    fn kind(&self) -> Kind {
        match self.provider {
            LocalKind::Ollama => Kind::Ollama,
            LocalKind::LlamaCpp => Kind::LlamaCpp,
        }
    }
    fn valid(&self) -> bool {
        self.port != 0
            && !self.model.is_empty()
            && self.model.len() <= 128
            && self
                .model
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.:/".contains(&b))
            && (1..=131_072).contains(&self.input_allowance)
            && (1..=8192).contains(&self.max_output)
            && (5..=60).contains(&self.request_seconds)
            && self.phase_tokens >= 4 * (self.input_allowance + self.max_output)
            && self.phase_tokens <= 600_000
    }
    fn router(&self, root: &Path) -> Result<Router> {
        let mut routes = Vec::new();
        for task in Task::SPEC {
            let provider = HttpProvider::from_env(
                self.kind(),
                &self.model,
                self.port,
                Duration::from_secs(self.request_seconds),
            )
            .map_err(|_| Error::Invalid("local_provider_configuration"))?;
            routes.push(Route {
                task,
                price: Price::default(),
                provider: Box::new(StopAware {
                    root: root.to_owned(),
                    inner: provider,
                }),
            });
        }
        Router::new(routes).map_err(|_| Error::Invalid("local_router"))
    }
}
/// Recheck the persistent stop latch before each local HTTP call. A request
/// already dispatched can still complete; uncertainty freezes the ledger.
struct StopAware {
    root: PathBuf,
    inner: HttpProvider,
}
impl AiProvider for StopAware {
    fn kind(&self) -> Kind {
        self.inner.kind()
    }
    fn complete<'a>(&'a self, request: &'a Request) -> ProviderFuture<'a> {
        Box::pin(async move {
            if stopped(&self.root).unwrap_or(true) {
                return Err(ProviderError::BudgetBlocked);
            }
            self.inner.complete(request).await
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Prepare {
        session: PathBuf,
        export: PathBuf,
        session_head_sha256: String,
    },
    Reconcile {
        store: PathBuf,
        every_seconds: u64,
        max_runs: u64,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub id: String,
    pub priority: u8,
    pub not_before: u64,
    pub action: Action,
}
impl Job {
    fn recurring(&self) -> bool {
        matches!(self.action, Action::Reconcile { .. })
    }
    fn max_runs(&self) -> u64 {
        match &self.action {
            Action::Prepare { .. } => 1,
            Action::Reconcile { max_runs, .. } => *max_runs,
        }
    }
    fn valid(&self) -> bool {
        id(&self.id)
            && self.priority <= 100
            && self.not_before > 0
            && match &self.action {
                Action::Prepare {
                    session,
                    export,
                    session_head_sha256,
                } => {
                    path_ok(session)
                        && path_ok(export)
                        && !overlap(session, export)
                        && hex(session_head_sha256)
                }
                Action::Reconcile {
                    store,
                    every_seconds,
                    max_runs,
                } => {
                    path_ok(store)
                        && (30..=86400).contains(every_seconds)
                        && (1..=MAX_DISPATCHES).contains(max_runs)
                }
            }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub max_dispatches: u64,
    pub max_plan_attempts: u64,
    pub min_available_mib: u64,
    pub ledger: PathBuf,
    pub model: LocalModel,
    pub jobs: Vec<Job>,
}
impl Policy {
    fn validate(&self, root: &Path) -> Result<()> {
        check(
            (1..=MAX_DISPATCHES).contains(&self.max_dispatches)
                && self.max_plan_attempts <= self.max_dispatches
                && (256..=65_536).contains(&self.min_available_mib)
                && path_ok(&self.ledger)
                && !overlap(root, &self.ledger)
                && self.model.valid()
                && (1..=MAX_JOBS).contains(&self.jobs.len()),
            "policy",
        )?;
        let mut ids = BTreeSet::new();
        let mut writes = vec![root, &self.ledger];
        let mut exports = Vec::new();
        for j in &self.jobs {
            check(j.valid() && ids.insert(&j.id), "job_definition")?;
            match &j.action {
                Action::Prepare {
                    session, export, ..
                } => {
                    writes.push(session);
                    exports.push(export);
                }
                Action::Reconcile { store, .. } => writes.push(store),
            }
        }
        for (i, a) in writes.iter().enumerate() {
            check(
                writes.iter().skip(i + 1).all(|b| !overlap(a, b))
                    && exports.iter().all(|b| !overlap(a, b)),
                "overlapping_state_or_export",
            )?;
        }
        Ok(())
    }
    fn verify_enrollment(&self) -> Result<()> {
        existing(&self.ledger)?;
        Ledger::open(&self.ledger).map_err(|_| Error::Invalid("ledger"))?;
        for job in &self.jobs {
            match &job.action {
                Action::Prepare {
                    session,
                    export,
                    session_head_sha256,
                } => {
                    existing(session)?;
                    existing(export)?;
                    let s = Session::open(session).map_err(|_| Error::Invalid("session"))?;
                    check(
                        s.stage() == Stage::Initialized && s.head_sha256() == session_head_sha256,
                        "stale_session",
                    )?;
                    let digest =
                        sandbox::baseline_digest(export).map_err(|_| Error::Invalid("export"))?;
                    check(s.status()["baseline_sha256"] == digest, "stale_export")?;
                }
                Action::Reconcile { store, .. } => {
                    existing(store)?;
                    Store::open(store).map_err(|_| Error::Invalid("rollback_store"))?;
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Planned,
    Clarification,
    Reconciled,
    Failed,
    Stopped,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Claim {
    job: String,
    started: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Change {
    Init {
        policy: Policy,
    },
    Claim {
        claim: Claim,
    },
    Finish {
        job: String,
        finished: u64,
        outcome: Outcome,
        target_head: Option<String>,
        failure_reason: Option<String>,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    schema: u32,
    seq: usize,
    previous_sha256: Option<String>,
    change: Change,
}
#[derive(Clone, Debug, Serialize)]
struct JobState {
    runs: u64,
    next_due: u64,
    disabled: bool,
    last_outcome: Option<Outcome>,
    last_target_head: Option<String>,
    failure_reason: Option<String>,
}
#[derive(Clone)]
struct State {
    policy: Policy,
    jobs: BTreeMap<String, JobState>,
    pending: Option<Claim>,
    dispatches: u64,
    plans: u64,
    faulted: bool,
    last_time: u64,
    head: String,
    next: usize,
}
impl State {
    fn init(policy: Policy, head: String) -> Self {
        let jobs = policy
            .jobs
            .iter()
            .map(|j| {
                (
                    j.id.clone(),
                    JobState {
                        runs: 0,
                        next_due: j.not_before,
                        disabled: false,
                        last_outcome: None,
                        last_target_head: None,
                        failure_reason: None,
                    },
                )
            })
            .collect();
        Self {
            policy,
            jobs,
            pending: None,
            dispatches: 0,
            plans: 0,
            faulted: false,
            last_time: 0,
            head,
            next: 1,
        }
    }
    fn job(&self, id: &str) -> Result<&Job> {
        self.policy
            .jobs
            .iter()
            .find(|j| j.id == id)
            .ok_or(Error::Invalid("unknown_job"))
    }
    fn eligible(&self, j: &Job, time: u64) -> bool {
        let s = &self.jobs[&j.id];
        !s.disabled
            && s.runs < j.max_runs()
            && s.next_due <= time
            && (j.recurring() || self.plans < self.policy.max_plan_attempts)
    }
    fn choose(&self, time: u64) -> Option<&Job> {
        if self.pending.is_some()
            || self.faulted
            || self.dispatches >= self.policy.max_dispatches
            || time < self.last_time
        {
            return None;
        }
        self.policy
            .jobs
            .iter()
            .filter(|j| self.eligible(j, time))
            // Reconciliation first, then oldest due, higher priority, stable ID.
            .min_by(|a, b| {
                (
                    !a.recurring(),
                    self.jobs[&a.id].next_due,
                    100 - a.priority,
                    &a.id,
                )
                    .cmp(&(
                        !b.recurring(),
                        self.jobs[&b.id].next_due,
                        100 - b.priority,
                        &b.id,
                    ))
            })
    }
    fn apply(&mut self, event: Event, head: String) -> Result<()> {
        check(
            event.schema == 1
                && event.seq == self.next
                && event.previous_sha256.as_deref() == Some(self.head.as_str()),
            "journal_chain",
        )?;
        match event.change {
            Change::Init { .. } => return Err(Error::Invalid("duplicate_init")),
            Change::Claim { claim } => {
                check(
                    self.choose(claim.started)
                        .is_some_and(|j| j.id == claim.job),
                    "claim_not_due",
                )?;
                let recurring = self.job(&claim.job)?.recurring();
                let j = self
                    .jobs
                    .get_mut(&claim.job)
                    .ok_or(Error::Invalid("unknown_job"))?;
                j.runs += 1;
                self.dispatches += 1;
                if !recurring {
                    self.plans += 1;
                }
                self.last_time = claim.started;
                self.pending = Some(claim);
            }
            Change::Finish {
                job,
                finished,
                outcome,
                target_head,
                failure_reason,
            } => {
                let pending = self.pending.as_ref().ok_or(Error::Invalid("no_claim"))?;
                check(
                    pending.job == job && finished >= pending.started,
                    "finish_identity_or_clock",
                )?;
                let definition = self.job(&job)?.clone();
                let valid = if definition.recurring() {
                    matches!(
                        outcome,
                        Outcome::Reconciled | Outcome::Failed | Outcome::Stopped
                    )
                } else {
                    matches!(
                        outcome,
                        Outcome::Planned
                            | Outcome::Clarification
                            | Outcome::Failed
                            | Outcome::Stopped
                    )
                };
                let failed = matches!(outcome, Outcome::Failed | Outcome::Stopped);
                check(
                    valid
                        && (if failed {
                            target_head.is_none()
                                && failure_reason.as_deref().is_some_and(|r| {
                                    !r.is_empty()
                                        && r.len() <= 64
                                        && r.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
                                })
                        } else {
                            target_head.as_deref().is_some_and(hex) && failure_reason.is_none()
                        }),
                    "finish_outcome",
                )?;
                let s = self
                    .jobs
                    .get_mut(&job)
                    .ok_or(Error::Invalid("unknown_job"))?;
                s.last_outcome = Some(outcome);
                s.last_target_head = target_head;
                s.failure_reason = failure_reason;
                if matches!(outcome, Outcome::Failed | Outcome::Stopped) {
                    s.disabled = true;
                    self.faulted = true;
                } else if let Action::Reconcile {
                    every_seconds,
                    max_runs,
                    ..
                } = definition.action
                {
                    s.disabled = s.runs >= max_runs;
                    s.next_due = finished
                        .checked_add(every_seconds)
                        .ok_or(Error::Invalid("schedule_overflow"))?;
                } else {
                    s.disabled = true;
                }
                self.pending = None;
                self.last_time = finished;
            }
        }
        self.next += 1;
        self.head = head;
        Ok(())
    }
}

/// The OS lock serializes cooperating ticks for their full execution. A
/// durable unmatched claim blocks all subsequent dispatches after a crash.
pub struct Scheduler {
    root: PathBuf,
    _lock: File,
    state: State,
    poisoned: bool,
}
impl Scheduler {
    pub fn init(root: &Path, policy: Policy) -> Result<Self> {
        let parent = fs::canonicalize(
            root.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        )?;
        let root = parent.join(root.file_name().ok_or(Error::Invalid("scheduler_path"))?);
        policy.validate(&root)?;
        policy.verify_enrollment()?;
        dir(&root)?;
        sync(&parent)?;
        dir(&root.join("journal"))?;
        dir(&root.join("staging"))?;
        let lock = fresh(&root.join("writer.lock"))?;
        lock.try_lock()
            .map_err(|_| Error::Invalid("scheduler_busy"))?;
        lock.sync_all()?;
        sync(&root)?;
        let e = Event {
            schema: 1,
            seq: 0,
            previous_sha256: None,
            change: Change::Init {
                policy: policy.clone(),
            },
        };
        let raw = serde_json::to_vec(&e)?;
        publish(&root, &event_path(&root, 0), &raw)?;
        Ok(Self {
            root,
            _lock: lock,
            state: State::init(policy, sha256(&raw)),
            poisoned: false,
        })
    }
    pub fn open(root: &Path) -> Result<Self> {
        existing(root)?;
        for name in ["journal", "staging"] {
            existing(&root.join(name))?;
        }
        let p = root.join("writer.lock");
        check(fs::symlink_metadata(&p)?.is_file(), "lock_file")?;
        let lock = OpenOptions::new().read(true).write(true).open(p)?;
        check(lock.metadata()?.is_file(), "lock_file")?;
        lock.try_lock()
            .map_err(|_| Error::Invalid("scheduler_busy"))?;
        let mut count = 0;
        for e in fs::read_dir(root.join("journal"))? {
            let name = e?
                .file_name()
                .into_string()
                .map_err(|_| Error::Invalid("event_name"))?;
            let n = name
                .strip_prefix("event-")
                .and_then(|s| s.strip_suffix(".json"))
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or(Error::Invalid("event_name"))?;
            check(
                n < MAX_EVENTS && name == format!("event-{n:04}.json"),
                "event_name",
            )?;
            count += 1;
            check(count <= MAX_EVENTS, "journal_limit")?;
        }
        check(count > 0, "missing_initial_event")?;
        let raw = bounded(&event_path(root, 0))?;
        let e: Event = serde_json::from_slice(&raw)?;
        check(
            e.schema == 1 && e.seq == 0 && e.previous_sha256.is_none(),
            "initial_event",
        )?;
        let Change::Init { policy } = e.change else {
            return Err(Error::Invalid("initial_event"));
        };
        policy.validate(root)?;
        let mut state = State::init(policy, sha256(&raw));
        for n in 1..count {
            let raw = bounded(&event_path(root, n))?;
            state.apply(serde_json::from_slice(&raw)?, sha256(&raw))?;
        }
        Ok(Self {
            root: root.to_owned(),
            _lock: lock,
            state,
            poisoned: false,
        })
    }
    fn append(&mut self, change: Change) -> Result<()> {
        check(
            !self.poisoned && self.state.next < MAX_EVENTS,
            "scheduler_reopen_or_limit",
        )?;
        let event = Event {
            schema: 1,
            seq: self.state.next,
            previous_sha256: Some(self.state.head.clone()),
            change,
        };
        let raw = serde_json::to_vec(&event)?;
        let mut state = self.state.clone();
        state.apply(event, sha256(&raw))?;
        if let Err(e) = publish(&self.root, &event_path(&self.root, self.state.next), &raw) {
            self.poisoned = true;
            return Err(e);
        }
        self.state = state;
        Ok(())
    }
    pub fn status(&self) -> Result<Value> {
        let rows: Vec<_> = self
            .state
            .policy
            .jobs
            .iter()
            .map(|j| {
                json!({"id":j.id,
            "kind":if j.recurring(){"reconcile"}else{"prepare"},"priority":j.priority,
            "max_runs":j.max_runs(),"state":self.state.jobs[&j.id]})
            })
            .collect();
        Ok(
            json!({"schema":"seaf-scheduler/1","head_sha256":self.state.head,
            "dispatches":self.state.dispatches,"max_dispatches":self.state.policy.max_dispatches,
            "plan_attempts":self.state.plans,"max_plan_attempts":self.state.policy.max_plan_attempts,
            "pending":self.state.pending,"faulted":self.state.faulted||self.poisoned,
            "emergency_stop":stopped(&self.root)?,"jobs":rows,"production_changed":false,
            "release_eligible":false,"external_ai_enabled":false,"automatic_implementation":false}),
        )
    }
    fn may_plan(&self) -> Result<()> {
        // Never start AI while any enrolled rollback store has a trial, even
        // when its reconcile task is not due or has exhausted its run count.
        for job in &self.state.policy.jobs {
            if let Action::Reconcile { store, .. } = &job.action {
                existing(store)?;
                let store =
                    Store::open(store).map_err(|_| Error::Invalid("rollback_store_unavailable"))?;
                store
                    .check_stable()
                    .map_err(|_| Error::Invalid("stable_artifact_invalid"))?;
                check(store.status()["stage"] == "stable", "trial_pending")?;
            }
        }
        check(
            available_mib()? >= self.state.policy.min_available_mib,
            "host_memory_pressure",
        )?;
        existing(&self.state.policy.ledger)?;
        let l = Ledger::open(&self.state.policy.ledger)
            .map_err(|_| Error::Invalid("ledger_unavailable"))?;
        let s = l.status();
        check(
            s["can_reserve"] == true
                && s["remaining"]["calls"].as_u64().is_some_and(|n| n >= 4)
                && s["remaining"]["tokens"]
                    .as_u64()
                    .is_some_and(|n| n >= self.state.policy.model.phase_tokens),
            "ledger_budget",
        )
    }
    async fn dispatch(
        &self,
        j: &Job,
        router_override: Option<&Router>,
    ) -> Result<(Outcome, String)> {
        match &j.action {
            Action::Reconcile { store, .. } => {
                existing(store)?;
                let mut s = Store::open(store).map_err(|_| Error::Invalid("rollback_store"))?;
                let v = s
                    .reconcile()
                    .map_err(|_| Error::Invalid("rollback_reconcile"))?;
                let head = v["head_sha256"]
                    .as_str()
                    .filter(|s| hex(s))
                    .ok_or(Error::Invalid("rollback_head"))?;
                Ok((Outcome::Reconciled, head.into()))
            }
            Action::Prepare {
                session,
                export,
                session_head_sha256,
            } => {
                self.may_plan()?;
                existing(session)?;
                existing(export)?;
                let mut s = Session::open(session).map_err(|_| Error::Invalid("session"))?;
                check(
                    s.stage() == Stage::Initialized && s.head_sha256() == session_head_sha256,
                    "stale_session",
                )?;
                let configured;
                let router = if let Some(r) = router_override {
                    r
                } else {
                    configured = self.state.policy.model.router(&self.root)?;
                    &configured
                };
                let model = &self.state.policy.model;
                let ledger = Ledger::open(&self.state.policy.ledger)
                    .map_err(|_| Error::Invalid("ledger"))?;
                let mut hold = ledger
                    .reserve(
                        &format!("schedule:{}", s.head_sha256()),
                        Budget::new(4, model.phase_tokens, 0),
                    )
                    .map_err(|_| Error::Invalid("ledger_reservation"))?;
                // Stop can be set without our lock. Refund unused hold if no
                // provider call has begun. A race after the check is possible.
                if stopped(&self.root)? {
                    hold.finish()
                        .map_err(|_| Error::Invalid("ledger_settlement"))?;
                    return Err(Error::Invalid("emergency_stop"));
                }
                let result = s
                    .prepare(
                        export,
                        router,
                        hold.budget_mut(),
                        Options {
                            allow_external: false,
                            input_token_allowance: model.input_allowance,
                            max_output_tokens: model.max_output,
                        },
                    )
                    .await;
                let settled = hold
                    .finish()
                    .map_err(|_| Error::Invalid("ledger_settlement"))?;
                check(settled["frozen"] == false, "uncertain_provider_usage")?;
                result.map_err(|_| Error::Invalid("planning_failed"))?;
                let outcome = match s.stage() {
                    Stage::Planned => Outcome::Planned,
                    Stage::ClarificationRequired => Outcome::Clarification,
                    _ => return Err(Error::Invalid("planning_state")),
                };
                Ok((outcome, s.head_sha256().into()))
            }
        }
    }
    /// One due job at most. The CLI wraps this in an overall timeout. Dropping
    /// this future after claim intentionally leaves an unmatched intent.
    pub async fn tick(&mut self) -> Result<Value> {
        self.tick_with(None).await
    }
    // Test fixtures may supply a private mock router; public API never can.
    async fn tick_with(&mut self, router_override: Option<&Router>) -> Result<Value> {
        check(!self.poisoned, "scheduler_reopen_required")?;
        let start = now()?;
        check(start >= self.state.last_time, "scheduler_clock_regression")?;
        if stopped(&self.root)? || self.state.faulted || self.state.pending.is_some() {
            return self.status();
        }
        let Some(job) = self.state.choose(start).cloned() else {
            return self.status();
        };
        if !job.recurring() {
            // A resource/budget/trial blocker before a claim is a deferral.
            if let Err(e) = self.may_plan() {
                let mut v = self.status()?;
                v["deferred"] = json!(failure_code(&e));
                return Ok(v);
            }
        }
        check(!stopped(&self.root)?, "emergency_stop")?;
        self.append(Change::Claim {
            claim: Claim {
                job: job.id.clone(),
                started: start,
            },
        })?;
        if stopped(&self.root)? {
            self.append(Change::Finish {
                job: job.id,
                finished: now()?,
                outcome: Outcome::Stopped,
                target_head: None,
                failure_reason: Some("emergency_stop".into()),
            })?;
            return self.status();
        }
        let outcome = self.dispatch(&job, router_override).await;
        let finished = now()?;
        let (outcome, head, failure_reason) = match outcome {
            Ok((o, h)) => (o, Some(h), None),
            Err(e) => (Outcome::Failed, None, Some(failure_code(&e).into())),
        };
        self.append(Change::Finish {
            job: job.id,
            finished,
            outcome,
            target_head: head,
            failure_reason,
        })?;
        self.status()
    }
}
fn failure_code(e: &Error) -> &'static str {
    match e {
        Error::Invalid(s) => s,
        Error::Io(_) => "io_error",
        Error::Json(_) => "json_error",
    }
}
fn available_mib() -> Result<u64> {
    // Bounded Linux host MemAvailable observation; not a cgroup/RSS limit.
    let mut s = String::new();
    File::open("/proc/meminfo")?
        .take(64 * 1024)
        .read_to_string(&mut s)?;
    let row = s
        .lines()
        .find_map(|l| l.strip_prefix("MemAvailable:"))
        .ok_or(Error::Invalid("memory_unavailable"))?;
    let mut p = row.split_whitespace();
    let n = p
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or(Error::Invalid("memory_unavailable"))?;
    check(p.next() == Some("kB"), "memory_units")?;
    Ok(n / 1024)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fixture, release::Artifact, rollback::Policy as RollbackPolicy, tests::TempDir};
    use ring::signature::{Ed25519KeyPair, KeyPair};
    fn model() -> LocalModel {
        LocalModel {
            provider: LocalKind::Ollama,
            model: "test-model".into(),
            port: 11434,
            phase_tokens: 100_000,
            input_allowance: 16_384,
            max_output: 2048,
            request_seconds: 10,
        }
    }
    fn policy(root: &Path) -> Policy {
        Policy {
            max_dispatches: 8,
            max_plan_attempts: 1,
            min_available_mib: 256,
            ledger: root.join("ledger"),
            model: model(),
            jobs: vec![
                Job {
                    id: "plan".into(),
                    priority: 100,
                    not_before: 1,
                    action: Action::Prepare {
                        session: root.join("session"),
                        export: root.join("export"),
                        session_head_sha256: "a".repeat(64),
                    },
                },
                Job {
                    id: "reconcile".into(),
                    priority: 1,
                    not_before: 2,
                    action: Action::Reconcile {
                        store: root.join("store"),
                        every_seconds: 30,
                        max_runs: 2,
                    },
                },
            ],
        }
    }
    fn event(s: &State, change: Change) -> Event {
        Event {
            schema: 1,
            seq: s.next,
            previous_sha256: Some(s.head.clone()),
            change,
        }
    }
    #[test]
    fn recovery_priority_and_no_catchup_or_repeat_plan() {
        let root = Path::new("/tmp/seaf-test");
        let p = policy(root);
        p.validate(&root.join("scheduler")).unwrap();
        let mut s = State::init(p, "a".repeat(64));
        assert_eq!(s.choose(1).unwrap().id, "plan");
        assert_eq!(s.choose(2).unwrap().id, "reconcile");
        let e = event(
            &s,
            Change::Claim {
                claim: Claim {
                    job: "reconcile".into(),
                    started: 2,
                },
            },
        );
        s.apply(e, "b".repeat(64)).unwrap();
        assert!(s.choose(10).is_none());
        let e = event(
            &s,
            Change::Finish {
                job: "reconcile".into(),
                finished: 10,
                outcome: Outcome::Reconciled,
                target_head: Some("c".repeat(64)),
                failure_reason: None,
            },
        );
        s.apply(e, "d".repeat(64)).unwrap();
        assert_eq!(s.jobs["reconcile"].next_due, 40);
        let e = event(
            &s,
            Change::Claim {
                claim: Claim {
                    job: "plan".into(),
                    started: 11,
                },
            },
        );
        s.apply(e, "e".repeat(64)).unwrap();
        let e = event(
            &s,
            Change::Finish {
                job: "plan".into(),
                finished: 12,
                outcome: Outcome::Planned,
                target_head: Some("f".repeat(64)),
                failure_reason: None,
            },
        );
        s.apply(e, "1".repeat(64)).unwrap();
        assert!(s.choose(39).is_none());
        assert_eq!(s.choose(40).unwrap().id, "reconcile");
        assert!(s.choose(9).is_none());
    }
    fn setup(d: &TempDir) -> Scheduler {
        let root = fs::canonicalize(&d.0).unwrap();
        let mut p = policy(&root);
        Ledger::create(
            &p.ledger,
            crate::budget_ledger::Units {
                calls: 8,
                tokens: 200_000,
                micro_usd: 0,
            },
        )
        .unwrap();
        let export = root.join("export");
        dir(&export).unwrap();
        dir(&export.join("src")).unwrap();
        fs::write(export.join("Cargo.toml"), "[workspace]\n").unwrap();
        fs::write(export.join("Cargo.lock"), "version = 4\n").unwrap();
        fs::write(export.join(fixture::PATH), fixture::SOURCE).unwrap();
        let s = Session::create(
            &root.join("session"),
            &export,
            "fixture",
            fixture::REV,
            fixture::OBJECTIVE,
            &[fixture::PATH.into()],
        )
        .unwrap();
        if let Action::Prepare {
            session_head_sha256,
            ..
        } = &mut p.jobs[0].action
        {
            *session_head_sha256 = s.head_sha256().into();
        }
        let key = |n: u8| {
            Ed25519KeyPair::from_seed_unchecked(&[n; 32])
                .unwrap()
                .public_key()
                .as_ref()
                .iter()
                .map(|x| format!("{x:02x}"))
                .collect::<String>()
        };
        let initial = root.join("initial");
        fs::write(&initial, b"stable").unwrap();
        Store::init(
            &root.join("store"),
            RollbackPolicy {
                application: "caro-lab".into(),
                channel: "preview".into(),
                target: "linux-x86_64".into(),
                release_public_key_hex: key(11),
                health_public_key_hex: key(12),
                initial: Artifact {
                    version: "1.0.0".into(),
                    sequence: 0,
                    sha256: sha256(b"stable"),
                    bytes: 6,
                },
            },
            &initial,
        )
        .unwrap();
        Scheduler::init(&root.join("scheduler"), p).unwrap()
    }
    #[test]
    fn actual_reconcile_tick_and_stop_without_writer_lock() {
        let d = TempDir::new();
        let mut s = setup(&d);
        let root = s.root.clone();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let v = rt.block_on(s.tick()).unwrap();
        assert_eq!(v["dispatches"], 1);
        assert_eq!(v["jobs"][1]["state"]["last_outcome"], "reconciled");
        assert!(Scheduler::open(&root).is_err());
        emergency_stop(&root).unwrap();
        assert_eq!(rt.block_on(s.tick()).unwrap()["emergency_stop"], true);
        drop(s);
        let mut s = Scheduler::open(&root).unwrap();
        assert_eq!(rt.block_on(s.tick()).unwrap()["dispatches"], 1);
    }
    #[test]
    fn offline_plan_dispatch_uses_ledger_and_stops_at_review() {
        let d = TempDir::new();
        let mut s = setup(&d);
        let root = s.root.clone();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let v = rt.block_on(s.tick()).unwrap();
        assert_eq!(v["dispatches"], 1);
        let router = crate::spec_fixture::router();
        let v = rt.block_on(s.tick_with(Some(&router))).unwrap();
        assert_eq!(v["dispatches"], 2);
        assert_eq!(v["plan_attempts"], 1);
        assert_eq!(v["jobs"][0]["state"]["last_outcome"], "planned");
        let target = Session::open(&d.0.join("session")).unwrap();
        assert_eq!(target.stage(), Stage::Planned);
        assert_eq!(
            v["jobs"][0]["state"]["last_target_head"],
            target.head_sha256()
        );
        let ledger = Ledger::open(&d.0.join("ledger")).unwrap().status();
        assert_eq!(ledger["remaining"]["calls"], 4);
        assert_eq!(ledger["frozen"], false);
        assert!(ledger["pending"].is_null());
        drop(s);
        let mut s = Scheduler::open(&root).unwrap();
        assert_eq!(
            rt.block_on(s.tick_with(Some(&router))).unwrap()["dispatches"],
            2
        );
    }
    #[test]
    fn unmatched_claim_blocks_replay_and_corruption_is_rejected() {
        let d = TempDir::new();
        let mut s = setup(&d);
        s.append(Change::Claim {
            claim: Claim {
                job: "reconcile".into(),
                started: 2,
            },
        })
        .unwrap();
        let root = s.root.clone();
        drop(s);
        let mut s = Scheduler::open(&root).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let v = rt.block_on(s.tick()).unwrap();
        assert_eq!(v["dispatches"], 1);
        assert_eq!(v["pending"]["job"], "reconcile");
        drop(s);
        fs::write(event_path(&root, 1), b"{}").unwrap();
        assert!(Scheduler::open(&root).is_err());
    }
    #[test]
    fn policy_rejects_duplicate_and_overlapping_paths() {
        let root = Path::new("/tmp/seaf-test");
        let mut p = policy(root);
        p.jobs[1].id = p.jobs[0].id.clone();
        assert!(p.validate(&root.join("scheduler")).is_err());
        let mut p = policy(root);
        p.ledger = root.join("export").join("ledger");
        assert!(p.validate(&root.join("scheduler")).is_err());
        let mut p = policy(root);
        p.model.phase_tokens = 1;
        assert!(p.validate(&root.join("scheduler")).is_err());
    }
}
