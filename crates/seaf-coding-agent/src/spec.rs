//! Specification-driven, two-phase proposal workflow. No candidate execution.
use crate::{
    patch,
    snapshot::{hash, valid_text},
    FilePatch, Observation, Options, Snapshot,
};
use seaf_ai_provider::{Budget, Request, Router, Task};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeSet, fmt, fmt::Write as _};

pub const CONSTITUTION: &str = "seaf-constitution/1: explicit observed Rust files only; no policy, credential or dependency changes; no new files or source writes; no commands, test execution, automatic approval or deployment; human confirms plan digest before patch proposal; independent validation is mandatory before execution.";
const MAX_PLAN_BYTES: usize = 32_768;

#[derive(Debug)]
pub enum SpecError {
    InvalidInput,
    InvalidStructure(&'static str),
    ContextTooLarge(Task),
    Provider(Task, seaf_ai_provider::Error),
    Malformed(Task),
    DigestMismatch,
    StaleSnapshot,
    Patch(crate::AgentError),
    ScopeMismatch,
    Serialization,
}
impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for SpecError {}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Requirement {
    id: String,
    description: String,
    acceptance: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Specification {
    requirements: Vec<Requirement>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Clarification {
    questions: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    path: String,
    requirements: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Design {
    summary: String,
    targets: Vec<Target>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkItem {
    id: String,
    path: String,
    requirements: Vec<String>,
    depends_on: Vec<String>,
    description: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tasks {
    tasks: Vec<WorkItem>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanBundle {
    version: String,
    constitution: String,
    objective: String,
    source_revision_claimed: String,
    observed: Vec<Observation>,
    spec: Specification,
    plan: Design,
    tasks: Tasks,
}

fn field(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.len() <= max && valid_text(s)
}

fn req_ids(spec: &Specification) -> Result<BTreeSet<&str>, SpecError> {
    if spec.requirements.is_empty() || spec.requirements.len() > 16 {
        return Err(SpecError::InvalidStructure("requirement_count"));
    }
    let mut ids = BTreeSet::new();
    for (i, r) in spec.requirements.iter().enumerate() {
        if r.id != format!("R{}", i + 1)
            || !field(&r.description, 1024)
            || !field(&r.acceptance, 1024)
        {
            return Err(SpecError::InvalidStructure("requirement"));
        }
        ids.insert(r.id.as_str());
    }
    Ok(ids)
}

fn references<'a>(
    ids: &'a [String],
    allowed: &BTreeSet<&str>,
) -> Result<BTreeSet<&'a str>, SpecError> {
    let actual: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
    if actual.is_empty() || actual.len() != ids.len() || !actual.is_subset(allowed) {
        return Err(SpecError::InvalidStructure("requirement_references"));
    }
    Ok(actual)
}

fn validate_design(
    spec: &Specification,
    plan: &Design,
    observed: &[Observation],
) -> Result<(), SpecError> {
    let reqs = req_ids(spec)?;
    if !field(&plan.summary, 2048) || plan.targets.is_empty() || plan.targets.len() > observed.len()
    {
        return Err(SpecError::InvalidStructure("plan"));
    }
    let mut covered = BTreeSet::new();
    let mut paths = BTreeSet::new();
    for target in &plan.targets {
        if !observed.iter().any(|o| o.path == target.path) || !paths.insert(target.path.as_str()) {
            return Err(SpecError::InvalidStructure("target_path"));
        }
        covered.extend(references(&target.requirements, &reqs)?);
    }
    if covered != reqs {
        return Err(SpecError::InvalidStructure("uncovered_requirement"));
    }
    Ok(())
}

fn validate_tasks(spec: &Specification, design: &Design, tasks: &Tasks) -> Result<(), SpecError> {
    let reqs = req_ids(spec)?;
    if tasks.tasks.len() != design.targets.len() {
        return Err(SpecError::InvalidStructure("task_count"));
    }
    let mut prior = BTreeSet::new();
    let mut paths = BTreeSet::new();
    for (i, task) in tasks.tasks.iter().enumerate() {
        if task.id != format!("T{}", i + 1)
            || !field(&task.description, 1024)
            || !paths.insert(task.path.as_str())
        {
            return Err(SpecError::InvalidStructure("task"));
        }
        let target = design
            .targets
            .iter()
            .find(|t| t.path == task.path)
            .ok_or(SpecError::InvalidStructure("unplanned_task"))?;
        if references(&task.requirements, &reqs)? != references(&target.requirements, &reqs)? {
            return Err(SpecError::InvalidStructure("task_scope"));
        }
        let deps: BTreeSet<&str> = task.depends_on.iter().map(String::as_str).collect();
        if deps.len() != task.depends_on.len() || !deps.is_subset(&prior) {
            return Err(SpecError::InvalidStructure("task_dependency_order"));
        }
        prior.insert(task.id.as_str());
    }
    Ok(())
}

impl PlanBundle {
    pub fn from_json(text: &str) -> Result<Self, SpecError> {
        if text.len() > MAX_PLAN_BYTES {
            return Err(SpecError::InvalidInput);
        }
        let plan: Self = serde_json::from_str(text).map_err(|_| SpecError::InvalidInput)?;
        plan.validate_structure()?;
        Ok(plan)
    }

    fn validate_structure(&self) -> Result<(), SpecError> {
        if self.version != "0.7.0"
            || self.constitution != CONSTITUTION
            || !field(&self.objective, 2048)
            || self.source_revision_claimed.len() != 40
            || !self
                .source_revision_claimed
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
            || self.observed.is_empty()
            || self.observed.len() > 4
        {
            return Err(SpecError::InvalidInput);
        }
        let mut prior: Option<&str> = None;
        let mut bytes = 0;
        for o in &self.observed {
            if !crate::snapshot::allowed_path(&o.path)
                || o.sha256.len() != 64
                || !o
                    .sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                || o.bytes == 0
                || o.bytes > 8192
                || prior.is_some_and(|p| p >= o.path.as_str())
            {
                return Err(SpecError::InvalidStructure("observation"));
            }
            prior = Some(&o.path);
            bytes += o.bytes;
        }
        if bytes > 12_288 {
            return Err(SpecError::InvalidInput);
        }
        validate_design(&self.spec, &self.plan, &self.observed)?;
        validate_tasks(&self.spec, &self.plan, &self.tasks)?;
        if serde_json::to_vec(self)
            .map_err(|_| SpecError::Serialization)?
            .len()
            > MAX_PLAN_BYTES
        {
            return Err(SpecError::InvalidInput);
        }
        Ok(())
    }

    pub fn digest(&self) -> Result<String, SpecError> {
        self.validate_structure()?;
        let text = serde_json::to_string(self).map_err(|_| SpecError::Serialization)?;
        Ok(hash(&text))
    }

    pub fn confirm(&self, expected: &str) -> Result<(), SpecError> {
        if self.digest()? != expected {
            return Err(SpecError::DigestMismatch);
        }
        Ok(())
    }
    pub fn revision(&self) -> &str {
        &self.source_revision_claimed
    }
    pub fn paths(&self) -> Vec<String> {
        self.observed.iter().map(|o| o.path.clone()).collect()
    }

    /// Deterministic Markdown views of the canonical typed plan. All generated
    /// strings are plain data, not executable instructions or acceptance proof.
    pub fn documents(&self) -> Result<Documents, SpecError> {
        self.validate_structure()?;
        fn line(s: &str) -> String {
            s.chars()
                .map(|c| {
                    if c == '\n' || c == '\r' || c == '\t' {
                        ' '
                    } else {
                        c
                    }
                })
                .collect::<String>()
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
        }
        let mut spec = format!(
            "# Specification\n\nObjective: {}\n\n",
            line(&self.objective)
        );
        for r in &self.spec.requirements {
            writeln!(
                spec,
                "- **{}**: {}\n  - Acceptance: {}",
                r.id,
                line(&r.description),
                line(&r.acceptance)
            )
            .unwrap();
        }
        let mut plan = format!("# Plan\n\n{}\n\n", line(&self.plan.summary));
        for target in &self.plan.targets {
            writeln!(
                plan,
                "- {}: {}",
                target.path,
                target.requirements.join(", ")
            )
            .unwrap();
        }
        let mut tasks = "# Tasks\n\n".to_owned();
        for t in &self.tasks.tasks {
            writeln!(
                tasks,
                "- [ ] {} — {} — {} — requirements: {}; depends on: {}",
                t.id,
                t.path,
                line(&t.description),
                t.requirements.join(", "),
                t.depends_on.join(", ")
            )
            .unwrap();
        }
        Ok(Documents {
            constitution: format!("# Constitution\n\n{CONSTITUTION}\n"),
            spec, plan, tasks,
            analysis: format!("# Structural analysis\n\nPlan SHA-256: {}\n\nAll requirement references, target paths and dependency order validated. Semantic correctness and test execution not verified.\n", self.digest()?),
        })
    }
}

#[derive(Serialize)]
pub struct Documents {
    pub constitution: String,
    pub spec: String,
    pub plan: String,
    pub tasks: String,
    pub analysis: String,
}

pub enum Preparation {
    ClarificationRequired(Vec<String>),
    Ready(Box<PlanBundle>),
}

fn context(snapshot: &Snapshot, objective: &str, data: Value) -> Value {
    json!({"workflow":"seaf_spec_kit","constitution":CONSTITUTION,
        "objective":objective,"source_revision_claimed":snapshot.revision,
        "source_files":snapshot.files,"workflow_data":data})
}

async fn call_raw(
    router: &Router,
    budget: &mut Budget,
    task: Task,
    value: Value,
    options: Options,
) -> Result<String, SpecError> {
    let text = value.to_string();
    if text.len() > 32_768 {
        return Err(SpecError::ContextTooLarge(task));
    }
    let request = Request {
        task,
        context: text,
        allow_external: options.allow_external,
        input_token_allowance: options.input_token_allowance,
        max_output_tokens: options.max_output_tokens,
    };
    let answer = router
        .suggest(&request, budget)
        .await
        .map_err(|e| SpecError::Provider(task, e))?;
    Ok(answer.proposal.change)
}

async fn call<T: DeserializeOwned>(
    router: &Router,
    budget: &mut Budget,
    task: Task,
    value: Value,
    options: Options,
) -> Result<T, SpecError> {
    let change = call_raw(router, budget, task, value, options).await?;
    serde_json::from_str(&change).map_err(|_| SpecError::Malformed(task))
}

pub async fn prepare(
    router: &Router,
    budget: &mut Budget,
    snapshot: &Snapshot,
    objective: &str,
    options: Options,
) -> Result<Preparation, SpecError> {
    if !field(objective, 2048) {
        return Err(SpecError::InvalidInput);
    }
    let spec: Specification = call(
        router,
        budget,
        Task::Specify,
        context(snapshot, objective, json!({})),
        options,
    )
    .await?;
    req_ids(&spec)?;
    let clarification: Clarification = call(
        router,
        budget,
        Task::Clarify,
        context(snapshot, objective, json!({"spec":spec})),
        options,
    )
    .await?;
    if clarification.questions.len() > 16 || !clarification.questions.iter().all(|q| field(q, 1024))
    {
        return Err(SpecError::InvalidStructure("clarification"));
    }
    if !clarification.questions.is_empty() {
        return Ok(Preparation::ClarificationRequired(clarification.questions));
    }
    let observed = snapshot.observations();
    let plan: Design = call(
        router,
        budget,
        Task::SpecPlan,
        context(snapshot, objective, json!({"spec":spec})),
        options,
    )
    .await?;
    validate_design(&spec, &plan, &observed)?;
    let tasks: Tasks = call(
        router,
        budget,
        Task::SpecTasks,
        context(snapshot, objective, json!({"spec":spec,"plan":plan})),
        options,
    )
    .await?;
    let bundle = PlanBundle {
        version: "0.7.0".into(),
        constitution: CONSTITUTION.into(),
        objective: objective.into(),
        source_revision_claimed: snapshot.revision.clone(),
        observed,
        spec,
        plan,
        tasks,
    };
    bundle.validate_structure()?;
    Ok(Preparation::Ready(Box::new(bundle)))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub requirement: String,
    pub test: String,
    pub expected: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Checks {
    checks: Vec<Check>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Reviewable,
    Revise,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    verdict: Verdict,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Implementation {
    pub plan_sha256: String,
    pub patches: Vec<FilePatch>,
    pub checks: Vec<Check>,
    pub verdict: Verdict,
    pub source_modified: bool,
    pub tests_executed: bool,
    pub approval_granted: bool,
}

fn validate_checks(spec: &Specification, checks: &[Check]) -> Result<(), SpecError> {
    let ids = req_ids(spec)?;
    let mut covered = BTreeSet::new();
    for check in checks {
        if !field(&check.test, 1024)
            || !field(&check.expected, 1024)
            || !covered.insert(check.requirement.as_str())
        {
            return Err(SpecError::InvalidStructure("verification_check"));
        }
    }
    if covered != ids {
        return Err(SpecError::InvalidStructure("verification_coverage"));
    }
    Ok(())
}

impl Implementation {
    pub fn from_json(text: &str) -> Result<Self, SpecError> {
        if text.len() > 262_144 {
            return Err(SpecError::InvalidInput);
        }
        serde_json::from_str(text).map_err(|_| SpecError::InvalidInput)
    }

    pub fn digest(&self) -> Result<String, SpecError> {
        let data = serde_json::to_string(self).map_err(|_| SpecError::Serialization)?;
        if data.len() > 262_144 {
            return Err(SpecError::InvalidInput);
        }
        Ok(hash(&data))
    }

    /// A new host gate, separate from the v0.7 proposal-only constitution.
    /// Validate untrusted serialized implementation data again before staging.
    pub(crate) fn validate_for_sandbox(
        &self,
        plan: &PlanBundle,
        snapshot: &Snapshot,
        confirmed_plan: &str,
        confirmed_implementation: &str,
    ) -> Result<(), SpecError> {
        plan.confirm(confirmed_plan)?;
        if self.plan_sha256 != confirmed_plan || self.digest()? != confirmed_implementation {
            return Err(SpecError::DigestMismatch);
        }
        if snapshot.revision != plan.source_revision_claimed
            || snapshot.observations() != plan.observed
        {
            return Err(SpecError::StaleSnapshot);
        }
        if !matches!(self.verdict, Verdict::Reviewable)
            || self.source_modified
            || self.tests_executed
            || self.approval_granted
        {
            return Err(SpecError::InvalidInput);
        }
        validate_checks(&plan.spec, &self.checks)?;
        let expected: BTreeSet<&str> = plan.plan.targets.iter().map(|p| p.path.as_str()).collect();
        let actual: BTreeSet<&str> = self.patches.iter().map(|p| p.path.as_str()).collect();
        if expected != actual || actual.len() != self.patches.len() {
            return Err(SpecError::ScopeMismatch);
        }
        for p in &self.patches {
            if !p.matches_base(snapshot)
                || p.original == p.replacement
                || p.replacement.trim().is_empty()
                || p.replacement.len() > 8192
                || !valid_text(&p.replacement)
                || hash(&p.replacement) != p.result_sha256
            {
                return Err(SpecError::InvalidInput);
            }
            // Recover the minimal contiguous edit from the full preview.
            // This bounds the changed spans, but does not reconstruct the
            // original model's exact anchor or prove semantic equivalence.
            let prefix: usize = p
                .original
                .chars()
                .zip(p.replacement.chars())
                .take_while(|(a, b)| a == b)
                .map(|(c, _)| c.len_utf8())
                .sum();
            let suffix: usize = p.original[prefix..]
                .chars()
                .rev()
                .zip(p.replacement[prefix..].chars().rev())
                .take_while(|(a, b)| a == b)
                .map(|(c, _)| c.len_utf8())
                .sum();
            if p.original.len() - prefix - suffix > 4096
                || p.replacement.len() - prefix - suffix > 4096
            {
                return Err(SpecError::InvalidInput);
            }
        }
        Ok(())
    }
}

pub async fn implement(
    router: &Router,
    budget: &mut Budget,
    snapshot: &Snapshot,
    plan: &PlanBundle,
    confirmed_digest: &str,
    options: Options,
) -> Result<Implementation, SpecError> {
    plan.confirm(confirmed_digest)?;
    if snapshot.revision != plan.source_revision_claimed || snapshot.observations() != plan.observed
    {
        return Err(SpecError::StaleSnapshot);
    }
    // Use the existing v0.6 exact-edit validator rather than trusting AI paths.
    let edits = call_raw(
        router,
        budget,
        Task::Develop,
        context(snapshot, &plan.objective, json!({"approved_plan":plan})),
        options,
    )
    .await?;
    let patches = patch::validate(snapshot, &edits).map_err(SpecError::Patch)?;
    let actual: BTreeSet<&str> = patches.iter().map(|p| p.path.as_str()).collect();
    let planned: BTreeSet<&str> = plan.plan.targets.iter().map(|p| p.path.as_str()).collect();
    if actual != planned {
        return Err(SpecError::ScopeMismatch);
    }
    // Include exact edits in subsequent requests; no claim of actual testing.
    let checks: Checks = call(
        router,
        budget,
        Task::SpecVerify,
        context(
            snapshot,
            &plan.objective,
            json!({"approved_plan":plan,"edits":edits}),
        ),
        options,
    )
    .await?;
    validate_checks(&plan.spec, &checks.checks)?;
    let review: Review = call(
        router,
        budget,
        Task::Review,
        context(
            snapshot,
            &plan.objective,
            json!({"approved_plan":plan,"edits":edits,"checks":checks.checks}),
        ),
        options,
    )
    .await?;
    Ok(Implementation {
        plan_sha256: confirmed_digest.into(),
        patches,
        checks: checks.checks,
        verdict: review.verdict,
        source_modified: false,
        tests_executed: false,
        approval_granted: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec_fixture;
    fn rt() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    }
    fn plan() -> PlanBundle {
        let mut b = Budget::new(4, 100_000, 0);
        match rt()
            .block_on(prepare(
                &spec_fixture::router(),
                &mut b,
                &crate::fixture::snapshot(),
                crate::fixture::OBJECTIVE,
                Options::default(),
            ))
            .unwrap()
        {
            Preparation::Ready(p) => *p,
            _ => panic!("expected ready fixture"),
        }
    }
    #[test]
    fn complete_plan_roundtrip_and_review_only_patch() {
        let plan = plan();
        let digest = plan.digest().unwrap();
        let round = PlanBundle::from_json(&serde_json::to_string_pretty(&plan).unwrap()).unwrap();
        assert_eq!(round.digest().unwrap(), digest);
        let docs = plan.documents().unwrap();
        assert!(docs.spec.contains("R1"));
        assert!(docs.tasks.contains("- [ ] T1"));
        let mut b = Budget::new(3, 100_000, 0);
        let report = rt()
            .block_on(implement(
                &spec_fixture::router(),
                &mut b,
                &crate::fixture::snapshot(),
                &round,
                &digest,
                Options::default(),
            ))
            .unwrap();
        assert_eq!(report.patches.len(), 1);
        assert!(report.patches[0]
            .replacement
            .contains("value.saturating_add(1)"));
        assert_eq!(report.checks.len(), 1);
        assert!(matches!(report.verdict, Verdict::Reviewable));
        assert!(!report.source_modified && !report.tests_executed && !report.approval_granted);
    }
    #[test]
    fn incorrect_digest_and_changed_source_block_before_provider() {
        let p = plan();
        let mut b = Budget::new(3, 100_000, 0);
        let rt = rt();
        let router = spec_fixture::router();
        assert!(matches!(
            rt.block_on(implement(
                &router,
                &mut b,
                &crate::fixture::snapshot(),
                &p,
                "wrong",
                Options::default()
            )),
            Err(SpecError::DigestMismatch)
        ));
        let changed = Snapshot::from_files(
            crate::fixture::REV,
            vec![(crate::fixture::PATH.into(), "// changed".into())],
        )
        .unwrap();
        assert!(matches!(
            rt.block_on(implement(
                &router,
                &mut b,
                &changed,
                &p,
                &p.digest().unwrap(),
                Options::default()
            )),
            Err(SpecError::StaleSnapshot)
        ));
        assert_eq!(b.remaining().calls, 3);
    }
    #[test]
    fn unresolved_clarification_stops_before_planning() {
        let router = spec_fixture::override_router(
            Task::Clarify,
            r#"{"questions":["What overflow policy?"]}"#,
        );
        let mut b = Budget::new(4, 100_000, 0);
        let result = rt()
            .block_on(prepare(
                &router,
                &mut b,
                &crate::fixture::snapshot(),
                crate::fixture::OBJECTIVE,
                Options::default(),
            ))
            .unwrap();
        assert!(matches!(result, Preparation::ClarificationRequired(q) if q.len()==1));
        assert_eq!(b.remaining().calls, 2);
    }
    #[test]
    fn structural_validation_rejects_missing_coverage_and_cycles() {
        let mut p = plan();
        p.tasks.tasks[0].depends_on.push("T1".into());
        assert!(p.digest().is_err());
        p.tasks.tasks[0].depends_on.clear();
        p.plan.targets[0].requirements = vec!["R2".into()];
        assert!(p.digest().is_err());
    }
    #[test]
    fn unplanned_observed_file_edit_and_missing_verification_are_blocked() {
        let mut p = plan();
        let snap = Snapshot::from_files(
            crate::fixture::REV,
            vec![
                (crate::fixture::PATH.into(), crate::fixture::SOURCE.into()),
                ("src/other.rs".into(), "fn x() {} ".into()),
            ],
        )
        .unwrap();
        p.observed = snap.observations();
        let router = spec_fixture::override_router(
            Task::Develop,
            r#"{"edits":[{"path":"src/other.rs","before":"fn x() {}","after":"fn y() {}"}]}"#,
        );
        let mut b = Budget::new(3, 100_000, 0);
        assert!(matches!(
            rt().block_on(implement(
                &router,
                &mut b,
                &snap,
                &p,
                &p.digest().unwrap(),
                Options::default()
            )),
            Err(SpecError::ScopeMismatch)
        ));
        assert_eq!(b.remaining().calls, 2);
        let p = plan();
        let router = spec_fixture::override_router(Task::SpecVerify, r#"{"checks":[]}"#);
        let mut b = Budget::new(3, 100_000, 0);
        assert!(matches!(
            rt().block_on(implement(
                &router,
                &mut b,
                &crate::fixture::snapshot(),
                &p,
                &p.digest().unwrap(),
                Options::default()
            )),
            Err(SpecError::InvalidStructure("verification_coverage"))
        ));
        assert_eq!(b.remaining().calls, 1);
    }
}
