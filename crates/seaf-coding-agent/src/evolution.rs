//! SEAF v1.0 release candidate: durable, one-shot evolution sessions.
//! Local integrity and operator confirmation are not authenticated approval.
//! No automatic Git mutation, promotion, release or rollback execution.
use crate::{
    sandbox, snapshot,
    spec::{self, Implementation, PlanBundle, Preparation, Verdict},
    Observation, Options, Snapshot,
};
use ring::digest::{digest, SHA256};
use seaf_ai_provider::{Budget, Router};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const MAX_EVENTS: usize = 10;
const MAX_EVENT_BYTES: usize = 524_288;
pub const VERSION: &str = "1.0.0-rc.1";

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Json(serde_json::Error),
    Spec(spec::SpecError),
    Sandbox(sandbox::Error),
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
impl From<spec::SpecError> for Error {
    fn from(e: spec::SpecError) -> Self {
        Self::Spec(e)
    }
}
impl From<sandbox::Error> for Error {
    fn from(e: sandbox::Error) -> Self {
        Self::Sandbox(e)
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;

fn hash(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(64);
    for b in digest(&SHA256, bytes).as_ref() {
        write!(&mut out, "{b:02x}").expect("String write");
    }
    out
}
fn check(ok: bool, reason: &'static str) -> Result<()> {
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
fn label(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.len() <= max && snapshot::valid_text(s)
}
fn app_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    application: String,
    objective: String,
    source_revision_claimed: String,
    baseline_sha256: String,
    observed: Vec<Observation>,
}
impl Manifest {
    fn validate(&self) -> Result<()> {
        check(
            app_id(&self.application)
                && label(&self.objective, 2048)
                && hex(&self.source_revision_claimed, 40)
                && hex(&self.baseline_sha256, 64)
                && !self.observed.is_empty()
                && self.observed.len() <= 4,
            "manifest",
        )?;
        let mut last: Option<&str> = None;
        let mut bytes = 0;
        for o in &self.observed {
            check(
                snapshot::allowed_path(&o.path)
                    && hex(&o.sha256, 64)
                    && (1..=8192).contains(&o.bytes)
                    && last.is_none_or(|p| p < o.path.as_str()),
                "observation",
            )?;
            last = Some(&o.path);
            bytes += o.bytes;
        }
        check(bytes <= 12_288, "snapshot_size")
    }
    fn paths(&self) -> Vec<String> {
        self.observed.iter().map(|o| o.path.clone()).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Initialized,
    Planning,
    Planned,
    ClarificationRequired,
    Implementing,
    Proposed,
    RevisionRequired,
    Sandboxing,
    SandboxCompleted,
    SandboxFailed,
    Blocked,
    Rejected,
    Handoff,
}
impl Stage {
    fn accepts(self, next: Self) -> bool {
        use Stage::*;
        matches!(
            (self, next),
            (Initialized, Planning | Rejected)
                | (Planning, Planned | ClarificationRequired | Blocked)
                | (Planned, Implementing | Rejected)
                | (Implementing, Proposed | RevisionRequired | Blocked)
                | (Proposed, Sandboxing | Rejected)
                | (Sandboxing, SandboxCompleted | SandboxFailed | Blocked)
                | (SandboxCompleted, Handoff | Rejected)
        )
    }
    fn in_flight(self) -> bool {
        matches!(self, Self::Planning | Self::Implementing | Self::Sandboxing)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    schema: u32,
    seq: usize,
    previous_sha256: Option<String>,
    stage: Stage,
    data: Value,
}
struct Entry {
    event: Event,
    sha: String,
}

fn event_path(root: &Path, seq: usize) -> PathBuf {
    root.join(format!("event-{seq:02}.json"))
}

fn read_event(path: &Path) -> Result<Option<Entry>> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    check(
        meta.is_file() && meta.len() <= MAX_EVENT_BYTES as u64,
        "event_file",
    )?;
    let mut bytes = Vec::new();
    let file = File::open(path)?;
    check(file.metadata()?.is_file(), "event_not_regular")?;
    file.take(MAX_EVENT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    check(bytes.len() <= MAX_EVENT_BYTES, "event_size")?;
    let event: Event = serde_json::from_slice(&bytes)?;
    Ok(Some(Entry {
        event,
        sha: hash(&bytes),
    }))
}

fn sync_directory(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        File::open(path)?.sync_all()?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

fn write_event(root: &Path, event: Event) -> Result<Entry> {
    let bytes = serde_json::to_vec(&event)?;
    check(bytes.len() <= MAX_EVENT_BYTES, "event_size")?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(event_path(root, event.seq))?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    // Persist the directory entry before any provider or sandbox side effect.
    // A failed sync leaves an uncertain event; do not overwrite it.
    sync_directory(root)?;
    Ok(Entry {
        event,
        sha: hash(&bytes),
    })
}

fn completed_steps(report: &Value, key: &str) -> bool {
    report[key].as_array().is_some_and(|rows| {
        rows.len() == 3
            && rows.iter().zip(["scan", "build", "test"]).all(|(r, step)| {
                r["step"] == step
                    && r["success"] == true
                    && r["exit_code"] == 0
                    && r["timed_out"] == false
                    && r["cleanup_confirmed"] == true
            })
    })
}

fn budget_view(b: &Budget) -> Value {
    let r = b.remaining();
    json!({"remaining_calls":r.calls,"remaining_tokens":r.tokens,
        "remaining_micro_usd":r.micro_usd,"blocked":b.blocked()})
}

/// A session is a bounded append-only chain, not a database or signed ledger.
/// Every side-effecting phase reserves an exclusive intent record before acting.
/// An unfinished intent never resumes automatically.
pub struct Session {
    root: PathBuf,
    manifest: Manifest,
    entries: Vec<Entry>,
}

impl Session {
    pub fn create(
        root: &Path,
        export: &Path,
        application: &str,
        revision: &str,
        objective: &str,
        paths: &[String],
    ) -> Result<Self> {
        check(
            app_id(application) && label(objective, 2048),
            "invalid_application_or_objective",
        )?;
        let source =
            Snapshot::capture(export, revision, paths).map_err(|_| Error::Invalid("snapshot"))?;
        let manifest = Manifest {
            application: application.into(),
            objective: objective.into(),
            source_revision_claimed: source.revision.clone(),
            baseline_sha256: sandbox::baseline_digest(export)?,
            observed: source.observations(),
        };
        manifest.validate()?;
        let base = fs::canonicalize(export)?;
        let parent = fs::canonicalize(
            root.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        )?;
        let root = parent.join(root.file_name().ok_or(Error::Invalid("session_path"))?);
        check(!root.starts_with(&base), "session_inside_export")?;
        sandbox::private_dir(&root)?;
        sync_directory(&parent)?;
        let event = Event {
            schema: 1,
            seq: 0,
            previous_sha256: None,
            stage: Stage::Initialized,
            data: serde_json::to_value(&manifest)?,
        };
        let entry = write_event(&root, event)?;
        Ok(Self {
            root,
            manifest,
            entries: vec![entry],
        })
    }

    pub fn open(root: &Path) -> Result<Self> {
        check(fs::symlink_metadata(root)?.is_dir(), "session_directory")?;
        // Detect malformed or out-of-range event names rather than ignoring
        // records beyond the normal replay window. Non-journal artifacts
        // (sandbox directory, exported status) are not part of this chain.
        let mut count = 0;
        for item in fs::read_dir(root)? {
            count += 1;
            check(count <= 1024, "session_entry_limit")?;
            let name = item?.file_name();
            let name = name.to_str().ok_or(Error::Invalid("session_entry_name"))?;
            if name.starts_with("event-") {
                let seq = name
                    .strip_prefix("event-")
                    .and_then(|s| s.strip_suffix(".json"))
                    .and_then(|s| s.parse::<usize>().ok())
                    .ok_or(Error::Invalid("event_name"))?;
                check(
                    seq < MAX_EVENTS && name == format!("event-{seq:02}.json"),
                    "event_name",
                )?;
            }
        }
        let mut entries: Vec<Entry> = Vec::new();
        let mut missing = false;
        for i in 0..=MAX_EVENTS {
            match read_event(&event_path(root, i))? {
                None => missing = true,
                Some(entry) => {
                    check(
                        !missing
                            && i < MAX_EVENTS
                            && entry.event.schema == 1
                            && entry.event.seq == i,
                        "event_gap_or_limit",
                    )?;
                    if let Some(prev) = entries.last() {
                        check(
                            entry.event.previous_sha256.as_deref() == Some(prev.sha.as_str())
                                && prev.event.stage.accepts(entry.event.stage),
                            "event_chain",
                        )?;
                    } else {
                        check(
                            entry.event.stage == Stage::Initialized
                                && entry.event.previous_sha256.is_none(),
                            "initial_event",
                        )?;
                    }
                    entries.push(entry);
                }
            }
        }
        let first = entries
            .first()
            .ok_or(Error::Invalid("missing_initial_event"))?;
        let manifest: Manifest = serde_json::from_value(first.event.data.clone())?;
        manifest.validate()?;
        let session = Self {
            root: fs::canonicalize(root)?,
            manifest,
            entries,
        };
        session.validate_history()?;
        Ok(session)
    }

    fn last(&self) -> &Entry {
        self.entries.last().expect("initialized session")
    }
    pub fn stage(&self) -> Stage {
        self.last().event.stage
    }
    pub fn head_sha256(&self) -> &str {
        &self.last().sha
    }

    fn append(&mut self, stage: Stage, data: Value) -> Result<()> {
        check(
            self.entries.len() < MAX_EVENTS && self.stage().accepts(stage),
            "transition_denied",
        )?;
        let event = Event {
            schema: 1,
            seq: self.entries.len(),
            previous_sha256: Some(self.head_sha256().into()),
            stage,
            data,
        };
        // create_new is the concurrency gate: only one process may reserve a phase.
        let entry = write_event(&self.root, event)?;
        self.entries.push(entry);
        Ok(())
    }

    fn require_stage(&self, s: Stage) -> Result<()> {
        check(self.stage() == s, "stage_not_ready")
    }
    fn data(&self, stages: &[Stage]) -> Result<&Value> {
        self.entries
            .iter()
            .find(|e| stages.contains(&e.event.stage))
            .map(|e| &e.event.data)
            .ok_or(Error::Invalid("artifact_unavailable"))
    }
    fn plan(&self) -> Result<PlanBundle> {
        let d = self.data(&[Stage::Planned])?;
        let p = PlanBundle::from_json(&d["plan"].to_string())?;
        check(
            d["plan_sha256"] == p.digest()?
                && p.revision() == self.manifest.source_revision_claimed
                && p.paths() == self.manifest.paths()
                && d["plan"]["objective"] == self.manifest.objective
                && d["plan"]["observed"] == serde_json::to_value(&self.manifest.observed)?,
            "plan_binding",
        )?;
        Ok(p)
    }
    fn implementation(&self) -> Result<Implementation> {
        let d = self.data(&[Stage::Proposed, Stage::RevisionRequired])?;
        let p = Implementation::from_json(&d["implementation"].to_string())?;
        let expected_reviewable = self
            .entries
            .iter()
            .any(|e| e.event.stage == Stage::Proposed);
        check(
            d["implementation_sha256"] == p.digest()?
                && p.plan_sha256 == self.plan()?.digest()?
                && matches!(p.verdict, Verdict::Reviewable) == expected_reviewable
                && !p.source_modified
                && !p.tests_executed
                && !p.approval_granted,
            "implementation_binding",
        )?;
        Ok(p)
    }
    fn validate_history(&self) -> Result<()> {
        if self.entries.iter().any(|e| e.event.stage == Stage::Planned) {
            self.plan()?;
        }
        if self
            .entries
            .iter()
            .any(|e| matches!(e.event.stage, Stage::Proposed | Stage::RevisionRequired))
        {
            self.implementation()?;
        }
        for entry in &self.entries {
            match entry.event.stage {
                Stage::Implementing => {
                    check(
                        entry.event.data["confirmed_plan_sha256"] == self.plan()?.digest()?,
                        "plan_intent",
                    )?;
                }
                Stage::Sandboxing => {
                    let t = &entry.event.data["ticket"];
                    check(
                        t["head_sha256"] == entry.event.previous_sha256.as_deref().unwrap_or("")
                            && t["application"] == self.manifest.application
                            && t["inspection"]["baseline_sha256"] == self.manifest.baseline_sha256
                            && t["inspection"]["plan_sha256"] == self.plan()?.digest()?
                            && t["inspection"]["implementation_sha256"]
                                == self.implementation()?.digest()?
                            && entry.event.data["ticket_sha256"] == hash(t.to_string().as_bytes()),
                        "sandbox_intent",
                    )?;
                }
                Stage::SandboxCompleted | Stage::SandboxFailed => {
                    let intent = self.data(&[Stage::Sandboxing])?;
                    let report = &entry.event.data["report"];
                    check(
                        report["inspection"] == intent["ticket"]["inspection"]
                            && report["config"] == intent["ticket"]["config"]
                            && report["production_changed"] == false
                            && report["approval_granted"] == false
                            && report["independent_acceptance_verified"] == false
                            && (report["status"] == "sandbox_commands_completed_review_required")
                                == (entry.event.stage == Stage::SandboxCompleted),
                        "sandbox_report_binding",
                    )?;
                    if entry.event.stage == Stage::SandboxCompleted {
                        check(
                            completed_steps(report, "baseline")
                                && completed_steps(report, "candidate"),
                            "missing_completed_steps",
                        )?;
                    } else {
                        check(
                            matches!(
                                report["status"].as_str(),
                                Some("blocked" | "baseline_failed" | "candidate_failed")
                            ),
                            "sandbox_failure_status",
                        )?;
                    }
                }
                Stage::Rejected => {
                    check(
                        entry.event.data["reviewed_head_sha256"]
                            == entry.event.previous_sha256.as_deref().unwrap_or("")
                            && entry.event.data["reason"]
                                .as_str()
                                .is_some_and(|s| label(s, 1024)),
                        "rejection_binding",
                    )?;
                }
                Stage::Handoff => {
                    let report = self.artifact("sandbox")?;
                    check(
                        entry.event.data["plan_sha256"] == self.plan()?.digest()?
                            && entry.event.data["implementation_sha256"]
                                == self.implementation()?.digest()?
                            && entry.event.data["sandbox_report_sha256"]
                                == hash(report.to_string().as_bytes())
                            && entry.event.data["candidate_sha256"]
                                == report["inspection"]["candidate_sha256"]
                            && entry.event.data["rollback_baseline_sha256"]
                                == self.manifest.baseline_sha256
                            && entry.event.data["production_changed"] == false,
                        "handoff_artifacts",
                    )?;
                    check(
                        entry.event.data["reviewed_head_sha256"]
                            == entry.event.previous_sha256.as_deref().unwrap_or("")
                            && entry.event.data["release_eligible"] == false
                            && entry.event.data["rollback_revision_claimed"]
                                == self.manifest.source_revision_claimed,
                        "handoff_binding",
                    )?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn snapshot(&self, export: &Path) -> Result<Snapshot> {
        check(
            sandbox::baseline_digest(export)? == self.manifest.baseline_sha256,
            "stale_whole_export",
        )?;
        let s = Snapshot::capture(
            export,
            &self.manifest.source_revision_claimed,
            &self.manifest.paths(),
        )
        .map_err(|_| Error::Invalid("snapshot"))?;
        check(s.observations() == self.manifest.observed, "stale_snapshot")?;
        Ok(s)
    }

    pub fn status(&self) -> Value {
        json!({"schema":"seaf-evolution/1","version":VERSION,"application":self.manifest.application,
            "source_revision_claimed":self.manifest.source_revision_claimed,
            "baseline_sha256":self.manifest.baseline_sha256,"stage":self.stage(),
            "head_sha256":self.head_sha256(),"unfinished_intent":self.stage().in_flight(),
            "event_count":self.entries.len(),"history":self.entries.iter().map(|e|json!({
                "seq":e.event.seq,"stage":e.event.stage,"sha256":e.sha})).collect::<Vec<_>>(),
            "production_changed":false,"release_eligible":false,
            "independent_acceptance_verified":false})
    }

    /// Export only known artifacts, never paths supplied by AI or stored JSON.
    pub fn artifact(&self, name: &str) -> Result<Value> {
        match name {
            "plan" => Ok(serde_json::to_value(self.plan()?)?),
            "implementation" => Ok(serde_json::to_value(self.implementation()?)?),
            "sandbox" => {
                Ok(self.data(&[Stage::SandboxCompleted, Stage::SandboxFailed])?["report"].clone())
            }
            "handoff" => Ok(self.data(&[Stage::Handoff])?.clone()),
            "status" => Ok(self.status()),
            _ => Err(Error::Invalid("unknown_artifact")),
        }
    }

    pub async fn prepare(
        &mut self,
        export: &Path,
        router: &Router,
        budget: &mut Budget,
        options: Options,
    ) -> Result<Value> {
        self.require_stage(Stage::Initialized)?;
        let source = self.snapshot(export)?;
        self.append(
            Stage::Planning,
            json!({"budget_before":budget_view(budget),"external_allowed":options.allow_external}),
        )?;
        match spec::prepare(router, budget, &source, &self.manifest.objective, options).await {
            Ok(Preparation::Ready(plan)) => {
                let sha = plan.digest()?;
                self.append(
                    Stage::Planned,
                    json!({"plan":plan,"plan_sha256":sha,"budget_after":budget_view(budget)}),
                )?;
                Ok(
                    json!({"stage":Stage::Planned,"plan_sha256":sha,"head_sha256":self.head_sha256()}),
                )
            }
            Ok(Preparation::ClarificationRequired(q)) => {
                self.append(
                    Stage::ClarificationRequired,
                    json!({"questions":q,"budget_after":budget_view(budget)}),
                )?;
                Ok(json!({"stage":Stage::ClarificationRequired,"questions":q}))
            }
            Err(e) => {
                self.append(Stage::Blocked,json!({"phase":"planning","error":e.to_string(),"budget_after":budget_view(budget)}))?;
                Err(e.into())
            }
        }
    }

    pub async fn implement(
        &mut self,
        export: &Path,
        router: &Router,
        budget: &mut Budget,
        confirmed_plan: &str,
        options: Options,
    ) -> Result<Value> {
        self.require_stage(Stage::Planned)?;
        let plan = self.plan()?;
        plan.confirm(confirmed_plan)?;
        let source = self.snapshot(export)?;
        self.append(
            Stage::Implementing,
            json!({"confirmed_plan_sha256":confirmed_plan,
            "budget_before":budget_view(budget),"external_allowed":options.allow_external}),
        )?;
        match spec::implement(router, budget, &source, &plan, confirmed_plan, options).await {
            Ok(proposal) => {
                let sha = proposal.digest()?;
                let stage = if matches!(proposal.verdict, Verdict::Reviewable) {
                    Stage::Proposed
                } else {
                    Stage::RevisionRequired
                };
                self.append(
                    stage,
                    json!({"implementation":proposal,"implementation_sha256":sha,
                    "budget_after":budget_view(budget)}),
                )?;
                Ok(
                    json!({"stage":stage,"implementation_sha256":sha,"head_sha256":self.head_sha256()}),
                )
            }
            Err(e) => {
                self.append(Stage::Blocked,json!({"phase":"implementation","error":e.to_string(),"budget_after":budget_view(budget)}))?;
                Err(e.into())
            }
        }
    }

    /// Ticket includes the current journal head, all tree/plan/patch hashes,
    /// exact image/package and resource configuration. Operator reviews it.
    pub fn sandbox_ticket(&self, export: &Path, config: &sandbox::Config) -> Result<Value> {
        self.require_stage(Stage::Proposed)?;
        config.validate()?;
        let inspection = sandbox::inspect(export, &self.plan()?, &self.implementation()?)?;
        check(
            inspection.baseline_sha256 == self.manifest.baseline_sha256,
            "stale_whole_export",
        )?;
        let ticket = json!({"application":self.manifest.application,"head_sha256":self.head_sha256(),
            "inspection":inspection,"config":config});
        Ok(json!({"ticket_sha256":hash(ticket.to_string().as_bytes()),"ticket":ticket}))
    }

    /// The caller, not model output, confirms the ticket. No host fallback.
    pub fn run_sandbox(
        &mut self,
        export: &Path,
        config: sandbox::Config,
        confirmed_ticket: &str,
    ) -> Result<Value> {
        let envelope = self.sandbox_ticket(export, &config)?;
        check(
            envelope["ticket_sha256"] == confirmed_ticket,
            "ticket_digest_mismatch",
        )?;
        check(cfg!(target_os = "linux"), "linux_required")?;
        let plan = self.plan()?;
        let implementation = self.implementation()?;
        let plan_sha = plan.digest()?;
        let impl_sha = implementation.digest()?;
        let baseline = self.manifest.baseline_sha256.clone();
        self.append(Stage::Sandboxing, envelope)?;
        match sandbox::run(
            export,
            &self.root.join("sandbox"),
            &plan,
            &implementation,
            sandbox::Approval {
                baseline_sha256: &baseline,
                plan_sha256: &plan_sha,
                implementation_sha256: &impl_sha,
            },
            config,
        ) {
            Ok(report) => {
                let stage = if report.status == "sandbox_commands_completed_review_required" {
                    Stage::SandboxCompleted
                } else {
                    Stage::SandboxFailed
                };
                let evidence = serde_json::to_value(report)?;
                if stage == Stage::SandboxCompleted
                    && !(completed_steps(&evidence, "baseline")
                        && completed_steps(&evidence, "candidate"))
                {
                    self.append(
                        Stage::Blocked,
                        json!({"phase":"sandbox","error":"missing_completed_steps"}),
                    )?;
                    return Err(Error::Invalid("missing_completed_steps"));
                }
                self.append(stage, json!({"report":evidence}))?;
                Ok(self.status())
            }
            Err(e) => {
                self.append(
                    Stage::Blocked,
                    json!({"phase":"sandbox","error":e.to_string()}),
                )?;
                Err(e.into())
            }
        }
    }

    /// Handoff is review evidence only, never permission to release. The
    /// previous head digest and reviewer label bind operator intent, not identity.
    pub fn handoff(&mut self, expected_head: &str, reviewer: &str) -> Result<Value> {
        self.require_stage(Stage::SandboxCompleted)?;
        check(
            expected_head == self.head_sha256() && label(reviewer, 128),
            "review_confirmation",
        )?;
        let p = self.plan()?;
        let i = self.implementation()?;
        let report = self.artifact("sandbox")?;
        let packet = json!({"application":self.manifest.application,"reviewer_label":reviewer,
            "reviewed_head_sha256":expected_head,"plan_sha256":p.digest()?,"implementation_sha256":i.digest()?,
            "sandbox_report_sha256":hash(report.to_string().as_bytes()),
            "candidate_sha256":report["inspection"]["candidate_sha256"],
            "rollback_revision_claimed":self.manifest.source_revision_claimed,
            "rollback_baseline_sha256":self.manifest.baseline_sha256,
            "release_eligible":false,"production_changed":false,
            "remaining_gates":["independent_heldout_quality_tests","runtime_isolation_acceptance",
                "human_code_review","protected_git_and_exact_head_ci","signed_release_and_rollback_acceptance"]});
        self.append(Stage::Handoff, packet.clone())?;
        Ok(packet)
    }

    pub fn reject(&mut self, expected_head: &str, reason: &str) -> Result<Value> {
        check(
            expected_head == self.head_sha256() && label(reason, 1024),
            "reject_confirmation",
        )?;
        self.append(
            Stage::Rejected,
            json!({"reason":reason,"reviewed_head_sha256":expected_head}),
        )?;
        Ok(self.status())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::TempDir;
    use crate::{fixture, spec_fixture};
    fn export(root: &Path) -> PathBuf {
        let p = root.join("export");
        fs::create_dir(&p).unwrap();
        fs::create_dir(p.join("src")).unwrap();
        fs::write(
            p.join("Cargo.toml"),
            "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::write(p.join("Cargo.lock"), "version = 4\n").unwrap();
        fs::write(p.join(fixture::PATH), fixture::SOURCE).unwrap();
        p
    }
    fn init(root: &Path, export: &Path) -> Session {
        Session::create(
            &root.join("run"),
            export,
            "fixture",
            fixture::REV,
            fixture::OBJECTIVE,
            &[fixture::PATH.into()],
        )
        .unwrap()
    }
    fn rt() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    }
    fn config() -> sandbox::Config {
        sandbox::Config {
            image_id: format!("sha256:{}", "a".repeat(64)),
            package: "fixture".into(),
            cpus: 1,
            memory_mib: 1024,
            pids: 128,
            seconds: 60,
        }
    }
    #[test]
    fn persistent_fixture_plan_and_patch_never_execute_or_release() {
        let d = TempDir::new();
        let e = export(&d.0);
        let mut s = init(&d.0, &e);
        let runtime = rt();
        let router = spec_fixture::router();
        let mut b = Budget::new(4, 100_000, 0);
        let result = runtime
            .block_on(s.prepare(&e, &router, &mut b, Options::default()))
            .unwrap();
        let sha = result["plan_sha256"].as_str().unwrap().to_owned();
        drop(s);
        let mut s = Session::open(&d.0.join("run")).unwrap();
        assert_eq!(s.stage(), Stage::Planned);
        let mut b = Budget::new(3, 100_000, 0);
        assert!(runtime
            .block_on(s.implement(&e, &router, &mut b, "wrong", Options::default()))
            .is_err());
        assert_eq!(b.remaining().calls, 3);
        runtime
            .block_on(s.implement(&e, &router, &mut b, &sha, Options::default()))
            .unwrap();
        let mut s = Session::open(&d.0.join("run")).unwrap();
        assert_eq!(s.stage(), Stage::Proposed);
        assert_eq!(s.status()["release_eligible"], false);
        assert_eq!(
            s.artifact("implementation").unwrap()["source_modified"],
            false
        );
        let ticket = s.sandbox_ticket(&e, &config()).unwrap();
        let mut altered = config();
        altered.cpus = 2;
        assert!(s
            .run_sandbox(&e, altered, ticket["ticket_sha256"].as_str().unwrap())
            .is_err());
        assert_eq!(s.stage(), Stage::Proposed);
        assert!(s.handoff("unreviewed", "operator").is_err());
        assert!(!d.0.join("run/sandbox").exists());
        assert_eq!(
            fs::read_to_string(e.join(fixture::PATH)).unwrap(),
            fixture::SOURCE
        );
    }
    #[test]
    fn stale_unobserved_file_stops_before_provider_or_intent() {
        let d = TempDir::new();
        let e = export(&d.0);
        let mut s = init(&d.0, &e);
        fs::write(e.join("Cargo.lock"), "version = 3\n").unwrap();
        let mut b = Budget::new(4, 100_000, 0);
        assert!(rt()
            .block_on(s.prepare(&e, &spec_fixture::router(), &mut b, Options::default()))
            .is_err());
        assert_eq!(s.stage(), Stage::Initialized);
        assert_eq!(b.remaining().calls, 4);
    }
    #[test]
    fn interrupted_intent_and_exclusive_reservation_fail_closed() {
        let d = TempDir::new();
        let e = export(&d.0);
        let mut first = init(&d.0, &e);
        let mut second = Session::open(&d.0.join("run")).unwrap();
        first.append(Stage::Planning, json!({})).unwrap();
        assert!(second.append(Stage::Planning, json!({})).is_err());
        let mut s = Session::open(&d.0.join("run")).unwrap();
        assert_eq!(s.status()["unfinished_intent"], true);
        let mut b = Budget::new(4, 100_000, 0);
        assert!(rt()
            .block_on(s.prepare(&e, &spec_fixture::router(), &mut b, Options::default()))
            .is_err());
        assert_eq!(b.remaining().calls, 4);
        fs::remove_file(event_path(&d.0.join("run"), 0)).unwrap();
        assert!(Session::open(&d.0.join("run")).is_err());
    }
    #[test]
    fn malformed_or_out_of_range_events_block_replay() {
        let d = TempDir::new();
        let e = export(&d.0);
        let s = init(&d.0, &e);
        drop(s);
        let root = d.0.join("run");
        for name in ["event-99.json", "event-1.json", "event-foo.json"] {
            let p = root.join(name);
            fs::write(&p, b"{}").unwrap();
            assert!(Session::open(&root).is_err(), "{name}");
            fs::remove_file(p).unwrap();
        }
        assert_eq!(Session::open(&root).unwrap().stage(), Stage::Initialized);
    }
    #[test]
    fn success_requires_all_six_real_step_records() {
        let report = json!({"baseline":[],"candidate":[],"status":"sandbox_commands_completed_review_required"});
        assert!(!completed_steps(&report, "baseline"));
        let rows: Vec<_> = ["scan", "build", "test"]
            .into_iter()
            .map(|step| {
                json!({
            "step":step,"success":true,"exit_code":0,"timed_out":false,"cleanup_confirmed":true})
            })
            .collect();
        let mut report = json!({"baseline":rows,"candidate":rows});
        assert!(completed_steps(&report, "baseline") && completed_steps(&report, "candidate"));
        report["candidate"][1]["cleanup_confirmed"] = json!(false);
        assert!(!completed_steps(&report, "candidate"));
    }
    #[test]
    fn reject_is_terminal_and_requires_head() {
        let d = TempDir::new();
        let e = export(&d.0);
        let mut s = init(&d.0, &e);
        assert!(s.reject("wrong", "not accepted").is_err());
        let head = s.head_sha256().to_owned();
        s.reject(&head, "not accepted").unwrap();
        assert_eq!(
            Session::open(&d.0.join("run")).unwrap().stage(),
            Stage::Rejected
        );
        let mut b = Budget::new(4, 100_000, 0);
        assert!(rt()
            .block_on(s.prepare(&e, &spec_fixture::router(), &mut b, Options::default()))
            .is_err());
    }
}
