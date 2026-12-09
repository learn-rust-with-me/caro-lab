//! Bounded, read-only import of SEAF evidence. Imported records are claims,
//! not authenticated results, approval tokens, executable instructions or paths.
use ring::digest::{digest, SHA256};
use seaf_coding_agent::{
    spec::{Implementation, PlanBundle},
    Snapshot,
};
use serde_json::Value;
use std::{
    fmt::Write as _,
    fs::{self, File},
    io::Read,
    path::Path,
    sync::Arc,
};

pub const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_TOTAL_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_REPORTS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Registry,
    Experiment,
    Learning,
    Agent,
    Specification,
    Implementation,
    Sandbox,
    EvolutionSession,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Registry => "Experiment registry",
            Self::Experiment => "Experiment",
            Self::Learning => "Learning session",
            Self::Agent => "Coding agent",
            Self::Specification => "Specification",
            Self::Implementation => "Patch proposal",
            Self::Sandbox => "Sandbox report",
            Self::EvolutionSession => "Evolution session",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Evidence {
    pub kind: Kind,
    pub name: String,
    pub bytes: usize,
    pub sha256: String,
    pub canonical_digest: Option<String>,
    pub value: Arc<Value>,
}

fn hash(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(64);
    for b in digest(&SHA256, bytes).as_ref() {
        write!(&mut output, "{b:02x}").expect("String write");
    }
    output
}

fn require(condition: bool, field: &'static str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(format!("Invalid or unsupported evidence: {field}"))
    }
}
fn arr<'a>(v: &'a Value, key: &'static str, max: usize) -> Result<&'a [Value], String> {
    v[key]
        .as_array()
        .filter(|a| a.len() <= max)
        .map(Vec::as_slice)
        .ok_or_else(|| format!("Invalid array: {key}"))
}
fn number(v: &Value, key: &'static str) -> Result<u64, String> {
    v[key]
        .as_u64()
        .ok_or_else(|| format!("Invalid number: {key}"))
}
fn bounded(v: &Value, key: &str, max: usize) -> bool {
    v[key]
        .as_str()
        .is_some_and(|s| !s.trim().is_empty() && s.len() <= max)
}
fn one_of(v: &Value, key: &str, options: &[&str]) -> bool {
    v[key].as_str().is_some_and(|s| options.contains(&s))
}
fn digest_field(v: &Value, key: &str, size: usize) -> bool {
    v[key]
        .as_str()
        .is_some_and(|s| s.len() == size && s.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn review_only(v: &Value) -> bool {
    ["source_modified", "tests_executed", "approval_granted"]
        .iter()
        .all(|k| v[*k] == false)
}
fn weights(v: &Value) -> bool {
    ["attack", "defense"]
        .iter()
        .all(|k| v[*k].as_i64().is_some_and(|n| (50..=200).contains(&n)))
}

fn validate_experiment(v: &Value) -> Result<(), String> {
    require(
        v["production_changed"] == false
            && digest_field(v, "source_revision_claimed", 40)
            && weights(&v["champion"])
            && (1..=3).contains(&number(v, "level")?)
            && one_of(
                v,
                "decision",
                &["retain_champion", "eligible_for_human_review"],
            )
            && bounded(v, "reason", 128),
        "experiment",
    )?;
    for t in arr(v, "training", 4)? {
        require(
            weights(&t["weights"]) && t["tactical_pass"].is_boolean(),
            "candidate",
        )?;
    }
    if let Some(h) = v.get("holdout") {
        require(
            weights(&v["challenger"])
                && h["score"]
                    .as_f64()
                    .is_some_and(|s| (0.0..=1.0).contains(&s))
                && h["pairs"].as_u64().is_some_and(|n| (1..=128).contains(&n))
                && h["sign_tail_screen"]
                    .as_f64()
                    .is_some_and(|s| (0.0..=1.0).contains(&s)),
            "holdout",
        )?;
        arr(v, "gate_blockers", 8)?;
    } else {
        require(
            v["decision"] != "eligible_for_human_review",
            "missing_holdout",
        )?;
    }
    Ok(())
}
fn validate_registry(v: &Value) -> Result<(), String> {
    let generation = number(v, "generation")?;
    require(
        v["schema"] == 1
            && v["production_changed"] == false
            && generation <= 256
            && weights(&v["experimental_champion"])
            && digest_field(v, "source_revision_claimed", 40),
        "registry",
    )?;
    let approvals = arr(v, "approvals", 256)?;
    require(approvals.len() as u64 == generation, "generation_count")?;
    for (i, a) in approvals.iter().enumerate() {
        require(
            a["generation"] == (i + 1) as u64
                && a["parent"] == i as u64
                && a["scope"] == "experimental_only"
                && weights(&a["previous"])
                && weights(&a["champion"]),
            "generation_lineage",
        )?;
        number(a, "seed")?;
    }
    for run in arr(v, "runs", 1024)? {
        require(
            one_of(
                run,
                "status",
                &["verified", "incomplete", "invalid", "unexpected_entry"],
            ),
            "run_status",
        )?;
        if run["status"] != "unexpected_entry" {
            number(run, "seed")?;
        }
        if run["status"] == "verified" {
            validate_experiment(&run["report"])?;
        }
    }
    Ok(())
}
fn validate_learning(v: &Value) -> Result<(), String> {
    let max = number(v, "max_games")?;
    require(
        v["controller"] == "seaf-0.3.0"
            && v["production_changed"] == false
            && (1..=4096).contains(&max)
            && number(v, "charged_worst_case_games")? <= max
            && number(v, "attempts")? <= 16
            && number(v, "completed_experiments")? <= number(v, "attempts")?
            && bounded(v, "stop_reason", 4096),
        "learning_session",
    )
}
fn validate_patch_rows(rows: &[Value]) -> Result<(), String> {
    let mut source = Vec::new();
    for p in rows {
        require(
            bounded(p, "path", 240)
                && bounded(p, "original", 8192)
                && bounded(p, "replacement", 8192)
                && digest_field(p, "base_sha256", 64)
                && digest_field(p, "result_sha256", 64),
            "patch_fields",
        )?;
        let original = p["original"].as_str().unwrap_or_default();
        let replacement = p["replacement"].as_str().unwrap_or_default();
        require(
            original != replacement
                && p["base_sha256"] == hash(original.as_bytes())
                && p["result_sha256"] == hash(replacement.as_bytes()),
            "patch_hash",
        )?;
        source.push((
            p["path"].as_str().unwrap_or_default().to_owned(),
            original.to_owned(),
        ));
    }
    if !source.is_empty() {
        Snapshot::from_files("0000000000000000000000000000000000000000", source)
            .map_err(|_| "Invalid patch source scope".to_string())?;
    }
    Ok(())
}
fn validate_agent(v: &Value) -> Result<(), String> {
    require(
        v["version"] == "0.6.0"
            && review_only(v)
            && digest_field(v, "source_revision_claimed", 40)
            && one_of(
                v,
                "status",
                &["blocked", "needs_revision", "ready_for_human_review"],
            ),
        "agent",
    )?;
    let stages = arr(v, "stages", 6)?;
    for (i, stage) in stages.iter().enumerate() {
        require(
            stage["stage"] == ["analyze", "research", "plan", "develop", "test", "review"][i]
                && bounded(stage, "provider", 64)
                && stage["proposal"].is_object(),
            "stage",
        )?;
        for field in ["input_tokens", "output_tokens", "estimated_micro_usd"] {
            number(stage, field)?;
        }
    }
    let patches = arr(v, "patches", 4)?;
    validate_patch_rows(patches)?;
    if v["status"] == "ready_for_human_review" {
        require(stages.len() == 6 && !patches.is_empty(), "incomplete_agent")?;
    }
    Ok(())
}
fn validate_steps(rows: &[Value]) -> Result<bool, String> {
    let mut failed = false;
    for (i, s) in rows.iter().enumerate() {
        require(
            !failed
                && s["step"] == ["scan", "build", "test"][i]
                && s["success"].is_boolean()
                && s["cleanup_confirmed"].is_boolean()
                && s["timed_out"].is_boolean(),
            "step_order",
        )?;
        number(s, "elapsed_ms")?;
        let success =
            s["exit_code"] == 0 && s["timed_out"] == false && s["cleanup_confirmed"] == true;
        require(s["success"] == success, "contradictory_step")?;
        failed = !success;
    }
    Ok(rows.len() == 3 && !failed)
}
fn validate_sandbox(v: &Value) -> Result<(), String> {
    require(
        v["production_changed"] == false
            && v["approval_granted"] == false
            && v["independent_acceptance_verified"] == false
            && one_of(
                v,
                "status",
                &[
                    "blocked",
                    "baseline_failed",
                    "candidate_failed",
                    "sandbox_commands_completed_review_required",
                ],
            ),
        "sandbox_status",
    )?;
    let inspection = &v["inspection"];
    for k in [
        "baseline_sha256",
        "candidate_sha256",
        "plan_sha256",
        "implementation_sha256",
    ] {
        require(digest_field(inspection, k, 64), "sandbox_digest")?;
    }
    let base = validate_steps(arr(v, "baseline", 3)?)?;
    let candidate_rows = arr(v, "candidate", 3)?;
    let candidate = validate_steps(candidate_rows)?;
    require(
        candidate_rows.is_empty() || base,
        "candidate_before_baseline",
    )?;
    if v["status"] == "sandbox_commands_completed_review_required" {
        require(base && candidate, "incomplete_sandbox")?;
    }
    Ok(())
}

fn validate_evolution(v: &Value) -> Result<(), String> {
    let allowed = [
        "initialized",
        "planning",
        "planned",
        "clarification_required",
        "implementing",
        "proposed",
        "revision_required",
        "sandboxing",
        "sandbox_completed",
        "sandbox_failed",
        "blocked",
        "rejected",
        "handoff",
    ];
    let history = arr(v, "history", 10)?;
    require(
        v["schema"] == "seaf-evolution/1"
            && v["version"] == "1.0.0-rc.1"
            && v["production_changed"] == false
            && v["release_eligible"] == false
            && v["independent_acceptance_verified"] == false
            && bounded(v, "application", 64)
            && digest_field(v, "source_revision_claimed", 40)
            && digest_field(v, "baseline_sha256", 64)
            && digest_field(v, "head_sha256", 64)
            && !history.is_empty()
            && number(v, "event_count")? == history.len() as u64
            && one_of(v, "stage", &allowed),
        "evolution_session",
    )?;
    let mut previous = "";
    for (i, row) in history.iter().enumerate() {
        let stage = row["stage"].as_str().unwrap_or_default();
        let transition = match previous {
            "" => stage == "initialized",
            "initialized" => matches!(stage, "planning" | "rejected"),
            "planning" => matches!(stage, "planned" | "clarification_required" | "blocked"),
            "planned" => matches!(stage, "implementing" | "rejected"),
            "implementing" => matches!(stage, "proposed" | "revision_required" | "blocked"),
            "proposed" => matches!(stage, "sandboxing" | "rejected"),
            "sandboxing" => matches!(stage, "sandbox_completed" | "sandbox_failed" | "blocked"),
            "sandbox_completed" => matches!(stage, "handoff" | "rejected"),
            _ => false,
        };
        require(
            transition && row["seq"] == i as u64 && digest_field(row, "sha256", 64),
            "evolution_history",
        )?;
        previous = stage;
    }
    let last = history.last().expect("nonempty history");
    require(
        last["stage"] == v["stage"]
            && last["sha256"] == v["head_sha256"]
            && v["unfinished_intent"]
                == matches!(previous, "planning" | "implementing" | "sandboxing"),
        "evolution_head",
    )
}

impl Evidence {
    pub fn parse(name: String, bytes: &[u8]) -> Result<Self, String> {
        if bytes.is_empty() || bytes.len() > MAX_FILE_BYTES {
            return Err("Evidence file size limit".into());
        }
        let raw = std::str::from_utf8(bytes).map_err(|_| "Use UTF-8 JSON evidence".to_string())?;
        // PowerShell UTF-8 BOM is tolerated; the raw file digest still binds it.
        let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
        let v: Value = serde_json::from_str(raw)
            .map_err(|_| "Invalid JSON or incomplete report".to_string())?;
        require(v.is_object(), "object_required")?;
        let mut canonical_digest = None;
        let kind = if v["schema"] == "seaf-evolution/1" {
            validate_evolution(&v)?;
            Kind::EvolutionSession
        } else if v.get("experimental_champion").is_some() && v.get("runs").is_some() {
            validate_registry(&v)?;
            Kind::Registry
        } else if v.get("inspection").is_some() && v.get("baseline").is_some() {
            validate_sandbox(&v)?;
            Kind::Sandbox
        } else if v.get("controller").is_some() && v.get("stop_reason").is_some() {
            validate_learning(&v)?;
            Kind::Learning
        } else if v.get("policy").is_some() && v.get("training").is_some() {
            validate_experiment(&v)?;
            Kind::Experiment
        } else if v["version"] == "0.6.0" && v.get("stages").is_some() {
            validate_agent(&v)?;
            Kind::Agent
        } else if v["version"] == "0.7.0" && v.get("constitution").is_some() {
            let plan = PlanBundle::from_json(raw)
                .map_err(|_| "Invalid specification structure".to_string())?;
            canonical_digest = Some(
                plan.digest()
                    .map_err(|_| "Invalid plan digest".to_string())?,
            );
            Kind::Specification
        } else if v.get("plan_sha256").is_some() && v.get("checks").is_some() {
            let p = Implementation::from_json(raw)
                .map_err(|_| "Invalid implementation structure".to_string())?;
            require(
                review_only(&v)
                    && digest_field(&v, "plan_sha256", 64)
                    && one_of(&v, "verdict", &["reviewable", "revise"]),
                "implementation",
            )?;
            let patches = arr(&v, "patches", 4)?;
            require(!patches.is_empty(), "empty_patch")?;
            validate_patch_rows(patches)?;
            arr(&v, "checks", 16)?;
            canonical_digest = Some(
                p.digest()
                    .map_err(|_| "Invalid implementation digest".to_string())?,
            );
            Kind::Implementation
        } else {
            return Err("Unsupported report. Import a SEAF registry, experiment, session, agent, plan, implementation or sandbox JSON file.".into());
        };
        Ok(Self {
            kind,
            name,
            bytes: bytes.len(),
            sha256: hash(bytes),
            canonical_digest,
            value: Arc::new(v),
        })
    }

    /// Only the explicit local path is read. No paths inside JSON are followed.
    /// Use ordinary files in a trusted directory, not a hostile/racing filesystem.
    pub fn load(path: &Path) -> Result<Self, String> {
        let meta = fs::symlink_metadata(path)
            .map_err(|_| "Cannot open selected evidence file".to_string())?;
        if !meta.is_file() || meta.len() > MAX_FILE_BYTES as u64 {
            return Err("Select a regular JSON file, at most 8 MiB".into());
        }
        let file =
            File::open(path).map_err(|_| "Cannot read selected evidence file".to_string())?;
        if !file
            .metadata()
            .map_err(|_| "Cannot inspect selected file".to_string())?
            .is_file()
        {
            return Err("Selected evidence is not a regular file".into());
        }
        let mut bytes = Vec::new();
        file.take(MAX_FILE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "Cannot read selected evidence".to_string())?;
        Self::parse(
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("evidence.json")
                .to_owned(),
            &bytes,
        )
    }
}

#[derive(Default)]
pub struct Catalog {
    pub items: Vec<Evidence>,
    bytes: usize,
}
impl Catalog {
    pub fn add(&mut self, e: Evidence) -> Result<usize, String> {
        if let Some(i) = self.items.iter().position(|old| old.sha256 == e.sha256) {
            return Ok(i);
        }
        if self.items.len() >= MAX_REPORTS || self.bytes + e.bytes > MAX_TOTAL_BYTES {
            return Err("Catalog limit: clear imported reports before adding more".into());
        }
        self.bytes += e.bytes;
        self.items.push(e);
        Ok(self.items.len() - 1)
    }
    pub fn clear(&mut self) {
        self.items.clear();
        self.bytes = 0;
    }
    pub fn plan_matches(&self, digest: &str) -> bool {
        self.items
            .iter()
            .any(|e| e.kind == Kind::Specification && e.canonical_digest.as_deref() == Some(digest))
    }
}

/// Neutralize control characters and bidi overrides in untrusted UI strings.
pub fn display(s: &str, limit: usize, multiline: bool) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i == limit {
            out.push_str(" [truncated]");
            break;
        }
        if matches!(c, '\n' | '\t' | '\r') {
            out.push(if multiline && c == '\n' { '\n' } else { ' ' });
        } else if c.is_control()
            || matches!(c,'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        {
            out.push('\u{fffd}');
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn session() -> Value {
        json!({"controller":"seaf-0.3.0","generation":0,"attempts":1,"completed_experiments":1,
            "max_games":128,"charged_worst_case_games":128,"stop_reason":"round_budget_exhausted",
            "production_changed":false})
    }
    fn parse(v: &Value) -> Result<Evidence, String> {
        Evidence::parse("fixture.json".into(), v.to_string().as_bytes())
    }
    #[test]
    fn imports_session_and_deduplicates() {
        let mut c = Catalog::default();
        let e = parse(&session()).unwrap();
        assert_eq!(e.kind, Kind::Learning);
        assert_eq!(c.add(e.clone()).unwrap(), 0);
        assert_eq!(c.add(e).unwrap(), 0);
        assert_eq!(c.items.len(), 1);
        c.clear();
        assert!(c.items.is_empty());
    }
    #[test]
    fn rejects_bad_budget_false_promotion_and_incomplete_json() {
        let mut s = session();
        s["charged_worst_case_games"] = json!(129);
        assert!(parse(&s).is_err());
        s = session();
        s["production_changed"] = json!(true);
        assert!(parse(&s).is_err());
        assert!(Evidence::parse("x".into(), b"{").is_err());
        assert!(Evidence::parse("x".into(), &vec![b'x'; MAX_FILE_BYTES + 1]).is_err());
    }
    #[test]
    fn fabricated_completed_sandbox_without_steps_is_rejected() {
        let h = "a".repeat(64);
        let v = json!({"inspection":{"baseline_sha256":h,"candidate_sha256":h,
            "plan_sha256":h,"implementation_sha256":h},"status":"sandbox_commands_completed_review_required",
            "baseline":[],"candidate":[],"production_changed":false,"approval_granted":false,
            "independent_acceptance_verified":false});
        assert!(parse(&v).is_err());
    }
    #[test]
    fn patch_hashes_and_bidi_text_are_checked() {
        let a = "fn a() {}";
        let b = "fn b() {}";
        let mut rows = vec![json!({"path":"src/a.rs","original":a,"replacement":b,
            "base_sha256":hash(a.as_bytes()),"result_sha256":hash(b.as_bytes())})];
        assert!(validate_patch_rows(&rows).is_ok());
        rows[0]["replacement"] = json!("changed");
        assert!(validate_patch_rows(&rows).is_err());
        assert_eq!(display("A\u{202e}B", 10, false), "A\u{fffd}B");
    }
    #[test]
    fn evolution_snapshot_is_advisory_and_validates_order() {
        let h = "a".repeat(64);
        let mut v = json!({"schema":"seaf-evolution/1","version":"1.0.0-rc.1","application":"caro-lab",
            "source_revision_claimed":"a".repeat(40),"baseline_sha256":h,"stage":"planning","head_sha256":h,
            "unfinished_intent":true,"event_count":2,"production_changed":false,"release_eligible":false,
            "independent_acceptance_verified":false,"history":[{"seq":0,"stage":"initialized","sha256":h},
                {"seq":1,"stage":"planning","sha256":h}]});
        assert_eq!(parse(&v).unwrap().kind, Kind::EvolutionSession);
        v["release_eligible"] = json!(true);
        assert!(parse(&v).is_err());
        v["release_eligible"] = json!(false);
        v["history"][1]["stage"] = json!("handoff");
        assert!(parse(&v).is_err());
    }
    #[test]
    fn catalog_enforces_count_limit() {
        let mut c = Catalog::default();
        for i in 0..MAX_REPORTS {
            let mut s = session();
            s["generation"] = json!(i);
            c.add(parse(&s).unwrap()).unwrap();
        }
        let mut s = session();
        s["generation"] = json!(MAX_REPORTS);
        assert!(c.add(parse(&s).unwrap()).is_err());
    }
}
