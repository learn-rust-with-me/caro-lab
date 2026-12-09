#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use seaf_coding_agent::quality::benchmark::linux::{execute, Inputs};
    use std::path::Path;
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 13 {
        return Err("usage: benchmark_runner SUITE SUITE_SHA BINDING BASELINE_ELF BASELINE_SHA CANDIDATE_ELF CANDIDATE_SHA IMAGE_ID NEW_OUTPUT MEMORY_MIB MOVE_SECONDS TOTAL_SECONDS MAX_REQUESTS".into());
    }
    let report = execute(Inputs {
        suite: Path::new(&a[0]),
        suite_sha: &a[1],
        binding: Path::new(&a[2]),
        baseline: Path::new(&a[3]),
        baseline_sha: &a[4],
        candidate: Path::new(&a[5]),
        candidate_sha: &a[6],
        image: &a[7],
        output: Path::new(&a[8]),
        memory: a[9].parse()?,
        seconds_per_move: a[10].parse()?,
        total_seconds: a[11].parse()?,
        max_requests: a[12].parse()?,
    })?;
    println!(
        "{}",
        serde_json::to_string_pretty(&report["match_summary"])?
    );
    Ok(())
}
#[cfg(not(target_os = "linux"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Err("benchmark runner requires Linux rootless Podman".into())
}
