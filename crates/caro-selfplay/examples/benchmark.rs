//! Isolated self-play benchmark; never writes to production history.
use std::{io, sync::atomic::AtomicBool, time::Instant};
fn main() -> io::Result<()> {
    let count = std::env::args()
        .nth(1)
        .map(|s| s.parse::<u32>().map_err(io::Error::other))
        .transpose()?
        .unwrap_or(2)
        .clamp(1, 20);
    let root = std::env::temp_dir().join(format!("caro-bench-{}", caro_selfplay::id()));
    println!("workers,games,elapsed_seconds,games_per_minute,rss_before_bytes,rss_after_bytes,rss_sampled_peak_bytes,cpu_process_sampled_peak_pct,cpu_system_sampled_peak_pct");
    for workers in 1..=caro_selfplay::worker_limit() {
        let dir = root.join(workers.to_string());
        let _lock = caro_storage::lock_project(&dir)?;
        let progress = caro_selfplay::Progress::new(count);
        let before = caro_selfplay::resources::sample().map(|m| m.rss);
        let start = Instant::now();
        let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();
        let monitor = std::thread::spawn(move || {
            let mut peak = before;
            let mut cpu: Option<(f64, f64)> = None;
            loop {
                if let Some(m) = caro_selfplay::resources::sample() {
                    peak = Some(peak.unwrap_or(0).max(m.rss));
                }
                if let Some(x) = caro_selfplay::resources::cpu_sample() {
                    let old = cpu.unwrap_or((0., 0.));
                    cpu = Some((old.0.max(x.process_percent), old.1.max(x.system_percent)));
                }
                match stop_rx.recv_timeout(std::time::Duration::from_millis(200)) {
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    _ => break,
                }
            }
            (peak, cpu)
        });
        let result = caro_selfplay::run_batch_with_workers(
            &dir,
            count,
            caro_engine::Rule::Free,
            false,
            &AtomicBool::new(false),
            &progress,
            caro_selfplay::BatchOptions {
                resume: false,
                workers,
            },
        );
        let _ = stop_tx.send(());
        let (peak, cpu) = monitor
            .join()
            .map_err(|_| io::Error::other("Memory monitor failed"))?;
        let completed = result?;
        let elapsed = start.elapsed().as_secs_f64();
        let after = caro_selfplay::resources::sample().map(|m| m.rss);
        let games = progress.snapshot().completed;
        println!(
            "{workers},{games},{elapsed:.3},{:.3},{},{},{},{},{}",
            games as f64 * 60.0 / elapsed.max(0.001),
            before.map(|v| v.to_string()).unwrap_or_default(),
            after.map(|v| v.to_string()).unwrap_or_default(),
            peak.into_iter()
                .chain(after)
                .max()
                .map(|v| v.to_string())
                .unwrap_or_default(),
            cpu.map(|v| format!("{:.2}", v.0)).unwrap_or_default(),
            cpu.map(|v| format!("{:.2}", v.1)).unwrap_or_default()
        );
        if !completed {
            return Err(io::Error::other("Benchmark interrupted"));
        }
    }
    eprintln!("Benchmark data retained in {}", root.display());
    Ok(())
}
