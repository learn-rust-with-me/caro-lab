//! SEAF v0.6: a bounded coding-agent proposal workflow. No code execution.
#![forbid(unsafe_code)]

pub mod budget_ledger;
pub mod evolution;
#[cfg(target_os = "linux")]
pub mod git_manager;
mod patch;
#[cfg(target_os = "linux")]
pub mod pull_manager;
pub mod quality;
pub mod release;
#[cfg(target_os = "linux")]
pub mod rollback;
pub mod sandbox;
#[cfg(target_os = "linux")]
pub mod scheduler;
mod snapshot;
pub mod spec;
#[doc(hidden)]
pub mod spec_fixture;
pub use patch::FilePatch;
pub use snapshot::{Observation, Snapshot};

use seaf_ai_provider::{Budget, Proposal, Request, Router, Task};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fmt;

const MAX_CONTEXT: usize = 32_768;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentError {
    InvalidSnapshot,
    PathDenied,
    SourceRead,
    InvalidPatch,
    AmbiguousPatch,
    StalePatch,
    InvalidObjective,
    InvalidOptions,
    ContextTooLarge,
    InvalidReview,
    Provider(seaf_ai_provider::Error),
}
impl fmt::Display for AgentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for AgentError {}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub allow_external: bool,
    pub input_token_allowance: u64,
    pub max_output_tokens: u64,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            allow_external: false,
            input_token_allowance: 16_384,
            max_output_tokens: 2048,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Blocked,
    NeedsRevision,
    ReadyForHumanReview,
}

#[derive(Serialize)]
pub struct StageResult {
    pub stage: &'static str,
    pub provider: String,
    pub proposal: Proposal,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub estimated_micro_usd: u64,
}

#[derive(Serialize)]
pub struct Report {
    pub version: &'static str,
    pub source_revision_claimed: String,
    pub objective: String,
    pub observed: Vec<Observation>,
    pub stages: Vec<StageResult>,
    pub patches: Vec<FilePatch>,
    pub status: Status,
    pub stopped_at: Option<&'static str>,
    pub error: Option<String>,
    pub tests_executed: bool,
    pub source_modified: bool,
    pub approval_granted: bool,
    pub remaining_calls: u64,
    pub remaining_tokens: u64,
    pub remaining_micro_usd: u64,
    pub budget_blocked: bool,
}
impl Report {
    /// Check the entire observed snapshot, not just modified files.
    pub fn matches_base(&self, snapshot: &Snapshot) -> bool {
        self.source_revision_claimed == snapshot.revision
            && self.observed == snapshot.observations()
            && self.patches.iter().all(|p| p.matches_base(snapshot))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Verdict {
    Reviewable,
    Revise,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    verdict: Verdict,
}

fn context(
    snapshot: &Snapshot,
    objective: &str,
    stage: Task,
    results: &[StageResult],
) -> Result<String, AgentError> {
    // Pass only the role outputs needed by this stage. All source and prior
    // outputs are data in the user context, not trusted system directives.
    let needed: &[&str] = match stage {
        Task::Analyze => &[],
        Task::Research => &["analyze"],
        Task::Plan => &["analyze", "research"],
        Task::Develop => &["plan"],
        Task::Test => &["plan", "develop"],
        Task::Review => &["develop", "test"],
        _ => return Err(AgentError::InvalidOptions),
    };
    let previous: Vec<_> = results
        .iter()
        .filter(|r| needed.contains(&r.stage))
        .collect();
    let text = json!({
        "workflow": "seaf_coding_agent",
        "objective": objective,
        "source_revision_claimed": snapshot.revision,
        "source_files": snapshot.files,
        "prior_role_results": previous,
    })
    .to_string();
    if text.len() > MAX_CONTEXT {
        return Err(AgentError::ContextTooLarge);
    }
    Ok(text)
}

fn update_budget(report: &mut Report, budget: &Budget) {
    let b = budget.remaining();
    report.remaining_calls = b.calls;
    report.remaining_tokens = b.tokens;
    report.remaining_micro_usd = b.micro_usd;
    report.budget_blocked = budget.blocked();
}

/// Deterministic supervisor + observer; six bounded AI stages. No retries,
/// automatic edits, tests, commands, approvals or production changes.
/// Partial proposals remain review data even when a later stage fails.
pub async fn propose(
    router: &Router,
    budget: &mut Budget,
    snapshot: &Snapshot,
    objective: &str,
    options: Options,
) -> Result<Report, AgentError> {
    if objective.trim().is_empty() || objective.len() > 2048 || !snapshot::valid_text(objective) {
        return Err(AgentError::InvalidObjective);
    }
    if !(1..=131_072).contains(&options.input_token_allowance)
        || !(1..=8192).contains(&options.max_output_tokens)
    {
        return Err(AgentError::InvalidOptions);
    }
    let mut report = Report {
        version: "0.6.0",
        source_revision_claimed: snapshot.revision.clone(),
        objective: objective.into(),
        observed: snapshot.observations(),
        stages: Vec::new(),
        patches: Vec::new(),
        status: Status::Blocked,
        stopped_at: None,
        error: None,
        tests_executed: false,
        source_modified: false,
        approval_granted: false,
        remaining_calls: 0,
        remaining_tokens: 0,
        remaining_micro_usd: 0,
        budget_blocked: false,
    };
    let result = run(router, budget, snapshot, objective, options, &mut report).await;
    match result {
        Ok(status) => {
            report.status = status;
            report.stopped_at = None;
        }
        Err(error) => {
            report.error = Some(error.to_string());
        }
    }
    update_budget(&mut report, budget);
    Ok(report)
}

async fn run(
    router: &Router,
    budget: &mut Budget,
    snapshot: &Snapshot,
    objective: &str,
    options: Options,
    report: &mut Report,
) -> Result<Status, AgentError> {
    for stage in Task::ALL {
        report.stopped_at = Some(stage.name());
        let req = Request {
            task: stage,
            context: context(snapshot, objective, stage, &report.stages)?,
            allow_external: options.allow_external,
            input_token_allowance: options.input_token_allowance,
            max_output_tokens: options.max_output_tokens,
        };
        let output = router
            .suggest(&req, budget)
            .await
            .map_err(AgentError::Provider)?;
        report.stages.push(StageResult {
            stage: stage.name(),
            provider: format!("{:?}", output.provider),
            proposal: output.proposal,
            input_tokens: output.usage.input,
            output_tokens: output.usage.output,
            estimated_micro_usd: output.estimated_micro_usd,
        });
        let change = &report
            .stages
            .last()
            .expect("just recorded stage")
            .proposal
            .change;
        match stage {
            Task::Develop => report.patches = patch::validate(snapshot, change)?,
            Task::Review => {
                let review: Review =
                    serde_json::from_str(change).map_err(|_| AgentError::InvalidReview)?;
                return Ok(match review.verdict {
                    Verdict::Reviewable => Status::ReadyForHumanReview,
                    Verdict::Revise => Status::NeedsRevision,
                });
            }
            _ => {}
        }
    }
    Err(AgentError::InvalidReview)
}

/// Offline fixture provider. Only for the synthetic demo and regression tests;
/// never represents an actual LLM or operates on arbitrary source.
pub mod fixture {
    use super::*;
    use seaf_ai_provider::{
        AiProvider, Error, Kind, Price, ProviderFuture, RawResponse, Route, Usage,
    };
    pub const REV: &str = "0123456789012345678901234567890123456789";
    pub const PATH: &str = "src/math.rs";
    pub const SOURCE: &str = "pub fn saturating_add_one(value: u32) -> u32 {\n    value + 1\n}\n";
    pub const OBJECTIVE: &str =
        "Prevent overflow at u32::MAX while preserving ordinary increments.";
    pub fn snapshot() -> Snapshot {
        Snapshot::from_files(REV, vec![(PATH.into(), SOURCE.into())]).expect("valid fixture")
    }
    pub struct FixtureProvider;
    impl AiProvider for FixtureProvider {
        fn kind(&self) -> Kind {
            Kind::Mock
        }
        fn complete<'a>(&'a self, req: &'a Request) -> ProviderFuture<'a> {
            Box::pin(async move {
                let context: serde_json::Value =
                    serde_json::from_str(&req.context).map_err(|_| Error::InvalidRequest)?;
                if context["source_revision_claimed"] != REV
                    || context["objective"] != OBJECTIVE
                    || context["source_files"] != json!([{"path":PATH,"text":SOURCE}])
                {
                    return Err(Error::InvalidRequest);
                }
                let change = match req.task {
                    Task::Analyze => "Addition can overflow at u32::MAX.".into(),
                    Task::Research => "Compare checked_add and saturating_add for the specified behavior.".into(),
                    Task::Plan => "Replace the addition with saturating_add; preserve function signature.".into(),
                    Task::Develop => json!({"edits":[{"path":PATH,"before":"value + 1","after":"value.saturating_add(1)"}]}).to_string(),
                    Task::Test => "Proposed tests: zero, ordinary values and u32::MAX.".into(),
                    Task::Review => json!({"verdict":"reviewable"}).to_string(),
                    _ => return Err(Error::InvalidRequest),
                };
                let proposal = Proposal {
                    title: format!("Synthetic {} fixture", req.task.name()),
                    rationale: "Deterministic fixture, not a live AI evaluation.".into(),
                    change,
                    tests: vec!["Check maximum and normal input.".into()],
                    risks: vec!["No compilation or execution has occurred.".into()],
                };
                Ok(RawResponse {
                    text: serde_json::to_string(&proposal).map_err(|_| Error::InvalidProposal)?,
                    usage: Usage {
                        input: 256,
                        output: 128,
                    },
                })
            })
        }
    }
    pub fn router() -> Router {
        Router::new(
            Task::ALL
                .into_iter()
                .map(|task| Route {
                    task,
                    provider: Box::new(FixtureProvider),
                    price: Price::default(),
                })
                .collect(),
        )
        .expect("valid fixture routes")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaf_ai_provider::{AiProvider, Kind, Price, ProviderFuture, RawResponse, Route, Usage};
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };
    pub(crate) const REV: &str = fixture::REV;

    pub(crate) struct TempDir(pub(crate) PathBuf);
    impl TempDir {
        pub(crate) fn new() -> Self {
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "seaf-agent-{}-{nonce}-{}",
                std::process::id(),
                SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    }

    #[test]
    fn full_fixture_pipeline_proposes_but_never_modifies_source() {
        let temp = TempDir::new();
        fs::create_dir(temp.0.join("src")).unwrap();
        let path = temp.0.join(fixture::PATH);
        fs::write(&path, fixture::SOURCE).unwrap();
        let snap = Snapshot::capture(&temp.0, REV, &[fixture::PATH.into()]).unwrap();
        let mut budget = Budget::new(6, 120_000, 0);
        let report = runtime()
            .block_on(propose(
                &fixture::router(),
                &mut budget,
                &snap,
                fixture::OBJECTIVE,
                Options::default(),
            ))
            .unwrap();
        assert_eq!(report.status, Status::ReadyForHumanReview);
        assert_eq!(report.stages.len(), 6);
        assert_eq!(report.patches.len(), 1);
        assert!(report.patches[0]
            .replacement
            .contains("value.saturating_add(1)"));
        assert!(report.matches_base(&snap));
        assert!(!report.tests_executed && !report.source_modified && !report.approval_granted);
        assert_eq!(fs::read_to_string(&path).unwrap(), fixture::SOURCE);
        assert_eq!(report.remaining_calls, 0);
        fs::write(&path, "// later edit").unwrap();
        let later = Snapshot::capture(&temp.0, REV, &[fixture::PATH.into()]).unwrap();
        assert!(!report.matches_base(&later));
    }

    struct Override {
        stage: Task,
        change: &'static str,
    }
    impl AiProvider for Override {
        fn kind(&self) -> Kind {
            Kind::Mock
        }
        fn complete<'a>(&'a self, req: &'a Request) -> ProviderFuture<'a> {
            Box::pin(async move {
                let mut raw = fixture::FixtureProvider.complete(req).await?;
                if req.task == self.stage {
                    let mut proposal = Proposal::parse(&raw.text)?;
                    proposal.change = self.change.into();
                    raw = RawResponse {
                        text: serde_json::to_string(&proposal)
                            .map_err(|_| seaf_ai_provider::Error::InvalidProposal)?,
                        usage: Usage {
                            input: 256,
                            output: 128,
                        },
                    };
                }
                Ok(raw)
            })
        }
    }
    fn override_router(stage: Task, change: &'static str) -> Router {
        Router::new(
            Task::ALL
                .into_iter()
                .map(|task| Route {
                    task,
                    provider: Box::new(Override { stage, change }),
                    price: Price::default(),
                })
                .collect(),
        )
        .unwrap()
    }

    #[test]
    fn invalid_developer_patch_stops_before_test_or_review() {
        let router = override_router(
            Task::Develop,
            r#"{"edits":[{"path":".github/workflows/ci.yml","before":"a","after":"b"}]}"#,
        );
        let mut budget = Budget::new(6, 120_000, 0);
        let report = runtime()
            .block_on(propose(
                &router,
                &mut budget,
                &fixture::snapshot(),
                fixture::OBJECTIVE,
                Options::default(),
            ))
            .unwrap();
        assert_eq!(report.status, Status::Blocked);
        assert_eq!(report.stopped_at, Some("develop"));
        assert_eq!(report.stages.len(), 4);
        assert!(report.patches.is_empty());
        assert_eq!(report.remaining_calls, 2);
    }

    #[test]
    fn review_can_request_revision_but_cannot_approve() {
        for (change, expected) in [
            (r#"{"verdict":"revise"}"#, Status::NeedsRevision),
            (
                r#"{"verdict":"reviewable","approve":true}"#,
                Status::Blocked,
            ),
        ] {
            let mut budget = Budget::new(6, 120_000, 0);
            let report = runtime()
                .block_on(propose(
                    &override_router(Task::Review, change),
                    &mut budget,
                    &fixture::snapshot(),
                    fixture::OBJECTIVE,
                    Options::default(),
                ))
                .unwrap();
            assert_eq!(report.status, expected);
            assert!(!report.approval_granted);
            assert!(!report.tests_executed);
        }
    }

    #[test]
    fn exhausted_call_budget_stops_at_next_stage() {
        let mut budget = Budget::new(1, 120_000, 0);
        let report = runtime()
            .block_on(propose(
                &fixture::router(),
                &mut budget,
                &fixture::snapshot(),
                fixture::OBJECTIVE,
                Options::default(),
            ))
            .unwrap();
        assert_eq!(report.status, Status::Blocked);
        assert_eq!(report.stopped_at, Some("research"));
        assert_eq!(report.stages.len(), 1);
    }
}
