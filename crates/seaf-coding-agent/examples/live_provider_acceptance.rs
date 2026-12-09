//! Explicit live-provider wire/proposal acceptance with synthetic source only.
//! Never executes the candidate or automatically confirms a real AI plan.
#[path = "support/acceptance_fixture.rs"]
mod acceptance_fixture;
#[path = "support/provider_config.rs"]
mod provider_config;
use acceptance_fixture::{Result, PACKAGE};
use seaf_coding_agent::{
    evolution::{Session, Stage},
    fixture,
};
use serde_json::{json, Value};
use std::path::Path;

fn print(v: Value) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(&v)?);
    Ok(())
}
fn provider_label() -> Result<Value> {
    let kind = std::env::var("SEAF_AGENT_PROVIDER")?;
    let model = std::env::var("SEAF_AGENT_MODEL")?;
    // Only operator-declared identity, not a proof of model provenance.
    if model.len() > 128 || kind.len() > 32 {
        return Err("provider label too long".into());
    }
    Ok(json!({"kind":kind,"model":model}))
}
fn prepare(root: &Path) -> Result<()> {
    let (router, budget, options) = provider_config::configure(4)?;
    let provider = provider_label()?;
    acceptance_fixture::new_dir(root)?;
    let export = root.join("export");
    acceptance_fixture::export(&export)?;
    let path = root.join("session");
    let mut s = acceptance_fixture::new_session(&path, &export)?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let mut hold = provider_config::reserve(budget, s.head_sha256(), "live-prepare")?;
    let result = rt.block_on(s.prepare(&export, &router, hold.budget_mut(), options));
    let ledger = hold.finish()?;
    let result = result?;
    let output = json!({"fixture":"seaf-live-provider-uat/1","provider_claimed":provider,"result":result,
        "status":s.status(),"ledger":ledger,"tests_executed":false,"release_eligible":false});
    acceptance_fixture::write(
        &root.join("prepare.json"),
        &serde_json::to_string_pretty(&output)?,
    )?;
    print(output)?;
    if s.stage() != Stage::Planned {
        std::process::exit(2);
    }
    Ok(())
}
fn validate_prepared(root: &Path) -> Result<(Session, String)> {
    let export = root.join("export");
    let baseline = acceptance_fixture::verify_export(&export)?;
    let s = Session::open(&root.join("session"))?;
    let status = s.status();
    let plan = s.artifact("plan")?;
    // Check that a caller did not supply a production session. Session itself
    // binds the whole export and selected source. The source is synthetic.
    if s.stage() != Stage::Planned
        || status["application"] != PACKAGE
        || status["source_revision_claimed"] != fixture::REV
        || status["baseline_sha256"] != baseline
        || plan["objective"] != fixture::OBJECTIVE
        || plan["observed"]
            .as_array()
            .is_none_or(|v| v.len() != 1 || v[0]["path"] != fixture::PATH)
    {
        return Err("not a prepared synthetic provider acceptance session".into());
    }
    Ok((s, baseline))
}
fn confirm(root: &Path, sha: &str) -> Result<()> {
    let (mut s, baseline) = validate_prepared(root)?;
    let export = root.join("export");
    let (router, budget, options) = provider_config::configure(3)?;
    let provider = provider_label()?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let mut hold = provider_config::reserve(budget, s.head_sha256(), "live-implement")?;
    let result = rt.block_on(s.implement(&export, &router, hold.budget_mut(), sha, options));
    let ledger = hold.finish()?;
    let result = result?;
    let matches_reference = acceptance_fixture::expected_patch(&s, false)?;
    if acceptance_fixture::verify_export(&export)? != baseline {
        return Err("fixture changed".into());
    }
    let output = json!({"fixture":"seaf-live-provider-uat/1","provider_claimed":provider,"result":result,
        "status":s.status(),"ledger":ledger,"exact_reference_match":matches_reference,"source_unchanged":true,
        "tests_executed":false,"release_eligible":false,"independent_production_acceptance":false});
    acceptance_fixture::write(
        &root.join("implementation.json"),
        &serde_json::to_string_pretty(&output)?,
    )?;
    print(output)?;
    // An alternative may be correct, but is not the exact reference. It needs
    // human review; do not turn a structurally valid proposal into a pass.
    if !matches_reference {
        std::process::exit(2);
    }
    Ok(())
}
fn main() -> Result<()> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    match (a.first().map(String::as_str), a.len()) {
        (Some("prepare"), 2) => prepare(Path::new(&a[1])),
        (Some("implement"), 3) => confirm(Path::new(&a[1]), &a[2]),
        _ => Err(
            "usage: live_provider_acceptance prepare NEW_ROOT | implement ROOT REVIEWED_PLAN_SHA"
                .into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaf_ai_provider::Budget;
    use seaf_coding_agent::{spec_fixture, Options};
    #[test]
    fn prepared_scope_is_synthetic_and_changed_export_is_rejected() {
        let root = std::env::temp_dir().join(format!(
            "seaf-live-scope-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        acceptance_fixture::new_dir(&root).unwrap();
        let export = root.join("export");
        acceptance_fixture::export(&export).unwrap();
        let mut s = acceptance_fixture::new_session(&root.join("session"), &export).unwrap();
        assert!(validate_prepared(&root).is_err());
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(s.prepare(
            &export,
            &spec_fixture::router(),
            &mut Budget::new(4, 100_000, 0),
            Options::default(),
        ))
        .unwrap();
        assert!(validate_prepared(&root).is_ok());
        std::fs::write(export.join("src/math.rs"), "fn changed() {}").unwrap();
        assert!(validate_prepared(&root).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
