//! Full evolution UAT on a disposable Linux VM with a trusted rootless image.
//! Known fixtures only: no real AI, production source, automatic release or
//! arbitrary command execution. Every stage uses the v1.0 orchestrator.
#[path = "support/acceptance_fixture.rs"]
mod acceptance_fixture;
use acceptance_fixture::{Result, PACKAGE};
use seaf_ai_provider::{Budget, Router};
use seaf_coding_agent::{
    evolution::{Session, Stage},
    sandbox::Config,
    spec_fixture, Options,
};
use serde_json::{json, Value};
use std::path::Path;

fn ensure(condition: bool, message: &'static str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}
fn plan_patch(root: &Path, export: &Path, router: &Router, negative: bool) -> Result<Session> {
    let mut s = acceptance_fixture::new_session(root, export)?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let p = rt.block_on(s.prepare(
        export,
        router,
        &mut Budget::new(4, 100_000, 0),
        Options::default(),
    ))?;
    ensure(s.stage() == Stage::Planned, "fixture planning failed")?;
    let sha = p["plan_sha256"].as_str().ok_or("missing plan digest")?;
    // This auto-confirmation is for fixed, deterministic fixture output only.
    // Real provider acceptance uses separate human confirmation.
    let mut s = Session::open(root)?;
    rt.block_on(s.implement(
        export,
        router,
        &mut Budget::new(3, 100_000, 0),
        sha,
        Options::default(),
    ))?;
    let s = Session::open(root)?;
    ensure(
        acceptance_fixture::expected_patch(&s, negative)?,
        "fixture patch not exact",
    )?;
    Ok(s)
}
fn run_fixture(root: &Path, export: &Path, cfg: Config, negative: bool) -> Result<(Value, Value)> {
    let router = if negative {
        spec_fixture::invalid_rust_router()
    } else {
        spec_fixture::router()
    };
    let mut s = plan_patch(root, export, &router, negative)?;
    let ticket = s.sandbox_ticket(export, &cfg)?;
    let confirmed = ticket["ticket_sha256"]
        .as_str()
        .ok_or("missing sandbox ticket")?;
    let mut altered = cfg.clone();
    altered.cpus = if cfg.cpus == 1 { 2 } else { 1 };
    ensure(
        s.run_sandbox(export, altered, confirmed).is_err() && s.stage() == Stage::Proposed,
        "altered configuration was not blocked",
    )?;
    ensure(
        !root.join("sandbox").exists(),
        "wrong ticket created sandbox output",
    )?;
    s.run_sandbox(export, cfg.clone(), confirmed)?;
    let mut s = Session::open(root)?;
    let report = s.artifact("sandbox")?;
    let disk: Value = serde_json::from_slice(&std::fs::read(root.join("sandbox/report.json"))?)?;
    ensure(disk == report, "journal and sandbox report differ")?;
    if negative {
        ensure(
            s.stage() == Stage::SandboxFailed
                && report["status"] == "candidate_failed"
                && report["candidate"].as_array().is_some_and(|a| a.len() == 2)
                && report["candidate"][0]["step"] == "scan"
                && report["candidate"][0]["success"] == true
                && report["candidate"][1]["step"] == "build"
                && report["candidate"][1]["success"] == false
                && report["candidate"][1]["cleanup_confirmed"] == true
                && report["candidate"][1]["timed_out"] == false
                && report["candidate"][1]["exit_code"] == 101,
            "negative fixture did not fail with Cargo build exit 101; inspect report",
        )?;
        let head = s.head_sha256().to_owned();
        ensure(
            s.handoff(&head, "fixture").is_err(),
            "failed session could create handoff",
        )?;
    } else {
        ensure(
            s.stage() == Stage::SandboxCompleted
                && report["status"] == "sandbox_commands_completed_review_required",
            "positive fixture did not complete; inspect report",
        )?;
        ensure(
            s.handoff("incorrect-head", "fixture").is_err(),
            "wrong head could create handoff",
        )?;
        let head = s.head_sha256().to_owned();
        let handoff = s.handoff(&head, "trusted-fixture-uat")?;
        ensure(
            handoff["release_eligible"] == false && handoff["production_changed"] == false,
            "fixture handoff must not authorize release",
        )?;
        s = Session::open(root)?;
        ensure(
            s.stage() == Stage::Handoff,
            "handoff journal cannot be reopened",
        )?;
    }
    ensure(
        s.sandbox_ticket(export, &cfg).is_err(),
        "terminal session could restart sandbox",
    )?;
    let status = s.status();
    acceptance_fixture::write(
        &root.join("status.json"),
        &serde_json::to_string_pretty(&status)?,
    )?;
    Ok((status, report))
}
fn main() -> Result<()> {
    if !cfg!(target_os = "linux") {
        return Err("real sandbox UAT requires Linux rootless Podman".into());
    }
    let a: Vec<_> = std::env::args().skip(1).collect();
    if !(2..=3).contains(&a.len()) {
        return Err("usage: sandbox_acceptance IMAGE_ID NEW_OUTPUT [MEMORY_MIB]".into());
    }
    let cfg = Config {
        image_id: a[0].clone(),
        package: PACKAGE.into(),
        cpus: 2,
        memory_mib: a
            .get(2)
            .map(|s| s.parse::<u32>())
            .transpose()?
            .unwrap_or(1024),
        pids: 128,
        seconds: 180,
    };
    cfg.validate()?;
    let out = Path::new(&a[1]);
    acceptance_fixture::new_dir(out)?;
    let export = out.join("trusted-fixture");
    acceptance_fixture::export(&export)?;
    let baseline = acceptance_fixture::verify_export(&export)?;
    let (positive, positive_report) =
        run_fixture(&out.join("positive"), &export, cfg.clone(), false)?;
    let (negative, negative_report) =
        run_fixture(&out.join("negative"), &export, cfg.clone(), true)?;
    ensure(
        acceptance_fixture::verify_export(&export)? == baseline,
        "original export changed",
    )?;
    let summary = json!({"fixture":"seaf-sandbox-uat/2","image_id":cfg.image_id,
        "baseline_sha256":baseline,"positive_completed":true,"negative_build_rejected":true,
        "source_unchanged":true,"positive_journal_head":positive["head_sha256"],
        "negative_journal_head":negative["head_sha256"],
        "positive_candidate_sha256":positive_report["inspection"]["candidate_sha256"],
        "negative_candidate_sha256":negative_report["inspection"]["candidate_sha256"],
        "production_changed":false,"release_eligible":false,"independent_production_acceptance":false});
    acceptance_fixture::write(
        &out.join("acceptance.json"),
        &serde_json::to_string_pretty(&summary)?,
    )?;
    println!("{summary}");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_fixed_cases_prepare_and_reopen_without_container() {
        let root = std::env::temp_dir().join(format!(
            "seaf-uat-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        acceptance_fixture::new_dir(&root).unwrap();
        let export = root.join("export");
        acceptance_fixture::export(&export).unwrap();
        let digest = acceptance_fixture::verify_export(&export).unwrap();
        let cfg = Config {
            image_id: format!("sha256:{}", "a".repeat(64)),
            package: PACKAGE.into(),
            cpus: 2,
            memory_mib: 1024,
            pids: 128,
            seconds: 180,
        };
        let mut candidates = Vec::new();
        for negative in [false, true] {
            let path = root.join(if negative { "negative" } else { "positive" });
            let router = if negative {
                spec_fixture::invalid_rust_router()
            } else {
                spec_fixture::router()
            };
            let s = plan_patch(&path, &export, &router, negative).unwrap();
            assert_eq!(s.stage(), Stage::Proposed);
            let t = s.sandbox_ticket(&export, &cfg).unwrap();
            candidates.push(t["ticket"]["inspection"]["candidate_sha256"].clone());
            assert!(!path.join("sandbox").exists());
        }
        assert_ne!(candidates[0], candidates[1]);
        assert_eq!(acceptance_fixture::verify_export(&export).unwrap(), digest);
        std::fs::remove_dir_all(root).unwrap();
    }
}
