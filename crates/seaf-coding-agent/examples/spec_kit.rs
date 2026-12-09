//! Spec Kit-style native workflow. Explicit human digest confirmation between phases.
use seaf_ai_provider::Budget;
#[path = "support/provider_config.rs"]
mod provider_config;
use provider_config::configure;
use seaf_coding_agent::{
    fixture,
    spec::{self, PlanBundle, Preparation, Verdict},
    spec_fixture, Options, Snapshot,
};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
};

fn read_plan(path: &Path) -> Result<PlanBundle, Box<dyn std::error::Error>> {
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err("plan must be a regular file".into());
    }
    let mut text = String::new();
    file.take(32_769).read_to_string(&mut text)?;
    Ok(PlanBundle::from_json(&text)?)
}
fn write_new(root: &Path, name: &str, text: &str) -> std::io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(root.join(name))?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}
fn export(plan: &PlanBundle, digest: &str, out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    plan.confirm(digest)?;
    let docs = plan.documents()?;
    fs::create_dir(out)?;
    write_new(out, "constitution.md", &docs.constitution)?;
    write_new(out, "spec.md", &docs.spec)?;
    write_new(out, "plan.md", &docs.plan)?;
    write_new(out, "tasks.md", &docs.tasks)?;
    write_new(out, "analysis.md", &docs.analysis)?;
    write_new(out, "plan.json", &serde_json::to_string(plan)?)?;
    // Completion marker is written last. A partial directory is not reusable.
    write_new(out, "COMPLETE", digest)?;
    Ok(())
}
fn print_plan(preparation: Preparation) -> Result<(), Box<dyn std::error::Error>> {
    match preparation {
        Preparation::ClarificationRequired(q) => {
            eprintln!(
                "Clarification required: {}",
                serde_json::to_string_pretty(&q)?
            );
            std::process::exit(2);
        }
        Preparation::Ready(plan) => {
            eprintln!(
                "Review plan before confirmation; canonical SHA-256: {}",
                plan.digest()?
            );
            println!("{}", serde_json::to_string(&plan)?);
            Ok(())
        }
    }
}
fn print_implementation(report: spec::Implementation) -> Result<(), Box<dyn std::error::Error>> {
    let revise = matches!(report.verdict, Verdict::Revise);
    println!("{}", serde_json::to_string_pretty(&report)?);
    if revise {
        std::process::exit(2);
    }
    Ok(())
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    match (args.first().map(String::as_str), args.len()) {
        (Some("demo-plan"), 1) => print_plan(rt.block_on(spec::prepare(&spec_fixture::router(),
            &mut Budget::new(4, 100_000, 0), &fixture::snapshot(), fixture::OBJECTIVE, Options::default()))?),
        (Some("prepare"), 5..=8) => {
            let (router, mut budget, options) = configure(4)?;
            let snapshot = Snapshot::capture(Path::new(&args[1]), &args[2], &args[4..])?;
            print_plan(rt.block_on(spec::prepare(&router, &mut budget, &snapshot, &args[3], options))?)
        }
        (Some("export"), 4) => export(&read_plan(Path::new(&args[1]))?, &args[2], Path::new(&args[3])),
        (Some("demo-implement"), 3) => {
            let plan = read_plan(Path::new(&args[1]))?;
            print_implementation(rt.block_on(spec::implement(&spec_fixture::router(), &mut Budget::new(3, 100_000, 0),
                &fixture::snapshot(), &plan, &args[2], Options::default()))?)
        }
        (Some("implement"), 4) => {
            let plan = read_plan(Path::new(&args[2]))?;
            plan.confirm(&args[3])?;
            let snapshot = Snapshot::capture(Path::new(&args[1]), plan.revision(), &plan.paths())?;
            let (router, mut budget, options) = configure(3)?;
            print_implementation(rt.block_on(spec::implement(&router, &mut budget, &snapshot, &plan, &args[3], options))?)
        }
        _ => Err("usage: spec_kit demo-plan | prepare ROOT SHA OBJECTIVE PATH [PATH...] | export PLAN DIGEST NEW_DIR | demo-implement PLAN DIGEST | implement ROOT PLAN DIGEST".into()),
    }
}
