//! Actual engine self-play stress with cooperative deadline and audited results.
//! Never uses a live data directory. Caller may retain the temporary evidence.
use serde_json::json;
use std::{
    io,
    process::ExitCode,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::{Duration, Instant},
};
fn run() -> io::Result<bool> {
    let usage = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Usage: stress GAMES(1..1000) WORKERS(1..2) DEADLINE_SECONDS(1..86400)",
        )
    };
    let mut args = std::env::args().skip(1);
    let count = args
        .next()
        .ok_or_else(usage)?
        .parse::<u32>()
        .map_err(io::Error::other)?;
    let workers = args
        .next()
        .ok_or_else(usage)?
        .parse::<usize>()
        .map_err(io::Error::other)?;
    let seconds = args
        .next()
        .ok_or_else(usage)?
        .parse::<u64>()
        .map_err(io::Error::other)?;
    if args.next().is_some()
        || !(1..=1000).contains(&count)
        || !(1..=caro_selfplay::worker_limit()).contains(&workers)
        || !(1..=86400).contains(&seconds)
    {
        return Err(usage());
    }
    let root = std::env::temp_dir().join(format!("caro-engine-stress-{}", caro_selfplay::id()));
    std::fs::create_dir(&root)?;
    let lock = caro_storage::lock_project(&root)?;
    let progress = caro_selfplay::Progress::new(count);
    let cancel = Arc::new(AtomicBool::new(false));
    let monitor_cancel = Arc::clone(&cancel);
    let start = Instant::now();
    let limit = Duration::from_secs(seconds);
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let monitor = std::thread::spawn(move || {
        let mut peak: Option<u64> = None;
        let mut min_available: Option<u64> = None;
        let mut cpu: Option<(f64, f64)> = None;
        loop {
            if let Some(m) = caro_selfplay::resources::sample() {
                peak = Some(peak.map_or(m.rss, |v| v.max(m.rss)));
                min_available = Some(min_available.map_or(m.available, |v| v.min(m.available)));
            }
            if let Some(x) = caro_selfplay::resources::cpu_sample() {
                let old = cpu.unwrap_or((0., 0.));
                cpu = Some((old.0.max(x.process_percent), old.1.max(x.system_percent)));
            }
            if start.elapsed() >= limit {
                monitor_cancel.store(true, Ordering::Relaxed);
            }
            match stop_rx.recv_timeout(Duration::from_millis(200)) {
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                _ => break,
            }
        }
        (peak, min_available, cpu)
    });
    let result = caro_selfplay::run_batch_with_workers(
        &root,
        count,
        caro_engine::Rule::Free,
        false,
        &cancel,
        &progress,
        caro_selfplay::BatchOptions {
            resume: false,
            workers,
        },
    );
    let elapsed = start.elapsed().as_secs_f64();
    let _ = stop_tx.send(());
    let (peak, available, cpu) = monitor
        .join()
        .map_err(|_| io::Error::other("Stress monitor failed"))?;
    drop(lock);
    let audited = caro_storage::dataset_audit::audit(&root);
    let snapshot = progress.snapshot();
    let complete = matches!(result, Ok(true)) && snapshot.completed == count;
    let consistent = audited
        .as_ref()
        .is_ok_and(|r| r.training_ready() && r.matches.valid == u64::from(count));
    let memory_ok = peak.is_some_and(|v| v < caro_selfplay::resources::PROCESS_LIMIT)
        && available.is_some_and(|v| v >= caro_selfplay::resources::AVAILABLE_RESERVE);
    let passed = complete && consistent && memory_ok;
    let report = json!({
        "schema_version":1,"profile":"actual-engine","status":if passed{"pass"}else{"incomplete_or_failed"},
        "requested_games":count,"completed_games":snapshot.completed,"workers":workers,
        "elapsed_seconds":elapsed,"games_per_minute":f64::from(snapshot.completed)*60.0/elapsed.max(0.001),
        "cooperative_deadline_seconds":seconds,"deadline_requested":cancel.load(Ordering::Relaxed),
        "rss_sampled_peak_bytes":peak,"available_sampled_min_bytes":available,
        "cpu_process_sampled_peak_pct":cpu.map(|x|x.0),"cpu_system_sampled_peak_pct":cpu.map(|x|x.1),
        "soft_memory_budget_pass":memory_ok,"completed":complete,"dataset_consistent":consistent,
        "engine_error":result.err().map(|e|e.to_string()),"audit":audited.as_ref().ok().map(|r|r.json()),
        "audit_error":audited.err().map(|e|e.to_string()),"evidence_directory":root.display().to_string()
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(io::Error::other)?
    );
    Ok(passed)
}
fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("Stress failed: {e}");
            ExitCode::FAILURE
        }
    }
}
