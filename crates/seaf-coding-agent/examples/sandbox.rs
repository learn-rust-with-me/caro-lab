//! Operator-facing inspect and explicitly confirmed sandbox execution.
use seaf_coding_agent::sandbox::{self, Approval, Config};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match (args.first().map(String::as_str), args.len()) {
        (Some("inspect"), 4) => {
            let (p,i) = sandbox::load_inputs(Path::new(&args[2]),Path::new(&args[3]))?;
            println!("{}", serde_json::to_string_pretty(&sandbox::inspect(Path::new(&args[1]), &p, &i)?)?);
        }
        (Some("run"), 13) => {
            let (p,i) = sandbox::load_inputs(Path::new(&args[2]),Path::new(&args[3]))?;
            let report = sandbox::run(Path::new(&args[1]),Path::new(&args[4]),&p,&i,
                Approval {baseline_sha256:&args[5],plan_sha256:&args[6],implementation_sha256:&args[7]},
                Config {image_id:args[8].clone(),package:args[9].clone(),cpus:args[10].parse()?,
                    memory_mib:args[11].parse()?,pids:128,seconds:args[12].parse()?})?;
            println!("{}",serde_json::to_string_pretty(&report)?);
            if report.status != "sandbox_commands_completed_review_required" { std::process::exit(1); }
        }
        _ => return Err("usage: sandbox inspect EXPORT PLAN_JSON IMPLEMENTATION_JSON | run EXPORT PLAN_JSON IMPLEMENTATION_JSON NEW_OUTPUT BASELINE_SHA PLAN_SHA IMPLEMENTATION_SHA IMAGE_ID PACKAGE CPUS MEMORY_MIB SECONDS_PER_STEP".into()),
    }
    Ok(())
}
