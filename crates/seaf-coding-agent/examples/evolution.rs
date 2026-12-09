//! Durable evolution CLI. Explicit stage-by-stage operator control.
#[path = "support/provider_config.rs"]
mod provider_config;
use seaf_ai_provider::Budget;
use seaf_coding_agent::{
    evolution::{Session, Stage, VERSION},
    fixture,
    sandbox::Config,
    spec_fixture, Options,
};
use std::{fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn config(a: &[String]) -> Result<Config> {
    if a.len() != 5 {
        return Err("expected IMAGE_ID PACKAGE CPUS MEMORY_MIB SECONDS".into());
    }
    Ok(Config {
        image_id: a[0].clone(),
        package: a[1].clone(),
        cpus: a[2].parse()?,
        memory_mib: a[3].parse()?,
        pids: 128,
        seconds: a[4].parse()?,
    })
}
fn print(v: serde_json::Value) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(&v)?);
    Ok(())
}
fn demo(root: &Path) -> Result<()> {
    // Trusted, known fixture only. No generated code is applied or executed.
    fs::create_dir(root)?;
    let export = root.join("export");
    fs::create_dir(&export)?;
    fs::create_dir(export.join("src"))?;
    fs::write(
        export.join("Cargo.toml"),
        "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )?;
    fs::write(
        export.join("Cargo.lock"),
        "version = 4\n\n[[package]]\nname = \"fixture\"\nversion = \"0.1.0\"\n",
    )?;
    fs::write(export.join(fixture::PATH), fixture::SOURCE)?;
    let mut s = Session::create(
        &root.join("session"),
        &export,
        "fixture",
        fixture::REV,
        fixture::OBJECTIVE,
        &[fixture::PATH.into()],
    )?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let router = spec_fixture::router();
    let p = rt.block_on(s.prepare(
        &export,
        &router,
        &mut Budget::new(4, 100_000, 0),
        Options::default(),
    ))?;
    let digest = p["plan_sha256"].as_str().ok_or("fixture plan missing")?;
    // Only this built-in fixture auto-confirms its known plan; real CLI stages
    // require the operator to supply the reviewed digest separately.
    rt.block_on(s.implement(
        &export,
        &router,
        &mut Budget::new(3, 100_000, 0),
        digest,
        Options::default(),
    ))?;
    print(s.status())
}
fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match(a.first().map(String::as_str),a.len()){
        (Some("--version"),1)=>{println!("seaf-evolution {VERSION}");Ok(())}
        (Some("demo"),2)=>demo(Path::new(&a[1])),
        (Some("init"),7..=10)=>print(Session::create(Path::new(&a[1]),Path::new(&a[2]),&a[3],&a[4],&a[5],&a[6..])?.status()),
        (Some("status"),2)=>print(Session::open(Path::new(&a[1]))?.status()),
        (Some("show"),3)=>print(Session::open(Path::new(&a[1]))?.artifact(&a[2])?),
        (Some("prepare"),3)=>{
            let mut s=Session::open(Path::new(&a[1]))?;
            let (router,budget,options)=provider_config::configure(4)?;
            let rt=tokio::runtime::Builder::new_current_thread().enable_all().build()?;
            if s.stage()!=Stage::Initialized{return Err("session is not initialized".into());}
            let mut hold=provider_config::reserve(budget,s.head_sha256(),"prepare")?;
            let result=rt.block_on(s.prepare(Path::new(&a[2]),&router,hold.budget_mut(),options));
            hold.finish()?;
            print(result?)?;
            if s.stage()!=Stage::Planned{std::process::exit(2);}
            Ok(())
        }
        (Some("implement"),4)=>{
            let mut s=Session::open(Path::new(&a[1]))?;
            let (router,budget,options)=provider_config::configure(3)?;
            let rt=tokio::runtime::Builder::new_current_thread().enable_all().build()?;
            if s.stage()!=Stage::Planned{return Err("session is not planned".into());}
            let mut hold=provider_config::reserve(budget,s.head_sha256(),"implement")?;
            let result=rt.block_on(s.implement(Path::new(&a[2]),&router,hold.budget_mut(),&a[3],options));
            hold.finish()?;
            print(result?)?;
            if s.stage()!=Stage::Proposed{std::process::exit(2);}
            Ok(())
        }
        (Some("ticket"),8)=>print(Session::open(Path::new(&a[1]))?.sandbox_ticket(Path::new(&a[2]),&config(&a[3..])?)?),
        (Some("sandbox"),9)=>{
            let mut s=Session::open(Path::new(&a[1]))?;
            print(s.run_sandbox(Path::new(&a[2]),config(&a[4..])?,&a[3])?)?;
            if s.stage()!=Stage::SandboxCompleted{std::process::exit(1);}
            Ok(())
        }
        (Some("handoff"),4)=>print(Session::open(Path::new(&a[1]))?.handoff(&a[2],&a[3])?),
        (Some("reject"),4)=>print(Session::open(Path::new(&a[1]))?.reject(&a[2],&a[3])?),
        _=>Err("usage: evolution --version | demo NEW_ROOT | init SESSION EXPORT APP SOURCE_SHA OBJECTIVE PATH [PATH...] | status SESSION | show SESSION plan|implementation|sandbox|handoff|status | prepare SESSION EXPORT | implement SESSION EXPORT REVIEWED_PLAN_SHA | ticket SESSION EXPORT IMAGE_ID PACKAGE CPUS MEMORY_MIB SECONDS | sandbox SESSION EXPORT REVIEWED_TICKET_SHA IMAGE_ID PACKAGE CPUS MEMORY_MIB SECONDS | handoff SESSION HEAD_SHA REVIEWER | reject SESSION HEAD_SHA REASON".into())
    }
}
