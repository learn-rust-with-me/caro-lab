#[cfg(test)]
mod crash_tests;
mod parallel;
pub mod resources;
#[cfg(test)]
#[path = "../../../tests/support/process_crash.rs"]
mod test_process;
mod worker_checkpoint;
use caro_engine::{Rule, N};
pub use parallel::{worker_limit, workers};
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
pub fn id() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-{}-{}",
        chrono::Local::now()
            .timestamp_nanos_opt()
            .unwrap_or_default(),
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    )
}
/// Caller must hold the project data lock for the entire batch.
pub fn run_batch(
    root: &std::path::Path,
    count: u32,
    r: Rule,
    nc: bool,
    cancel: &AtomicBool,
    progress: &Progress,
    resume: bool,
) -> std::io::Result<bool> {
    run_batch_with_workers(
        root,
        count,
        r,
        nc,
        cancel,
        progress,
        BatchOptions {
            resume,
            workers: workers(),
        },
    )
}

/// Scheduling options for a batch. These do not change search strength.
#[derive(Debug, Clone, Copy)]
pub struct BatchOptions {
    pub resume: bool,
    pub workers: usize,
}

/// Opt-in recovery for GUI batches. The caller must keep the project-data
/// lock for the entire invocation, including recovery waits.
pub fn run_batch_recovering(
    root: &std::path::Path,
    count: u32,
    r: Rule,
    nc: bool,
    cancel: &AtomicBool,
    progress: &Progress,
    options: BatchOptions,
) -> std::io::Result<bool> {
    use resources::recovery;
    use resources::RecoveryState;
    progress.recovery.reset();
    let has_pending = pending(root);
    let invalid = if options.resume && !has_pending {
        Some("No recoverable batch")
    } else if !options.resume && has_pending {
        Some("Resume the existing batch first")
    } else if !options.resume && !(1..=10000).contains(&count) {
        Some("Invalid batch count")
    } else {
        None
    };
    if let Some(message) = invalid {
        progress.recovery.set_state(RecoveryState::Failed);
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            message,
        ));
    }
    recovery::run_with_recovery(
        options.resume,
        cancel,
        &progress.recovery,
        |resume| {
            run_batch_with_workers(
                root,
                count,
                r,
                nc,
                cancel,
                progress,
                BatchOptions { resume, ..options },
            )
        },
        || pending(root),
        recovery::wait_for_memory,
    )
}

pub fn run_batch_with_workers(
    root: &std::path::Path,
    count: u32,
    r: Rule,
    nc: bool,
    cancel: &AtomicBool,
    progress: &Progress,
    options: BatchOptions,
) -> std::io::Result<bool> {
    use crate::journal::{Journal, Projection};
    let BatchOptions {
        resume,
        workers: requested,
    } = options;
    let mut memory = resources::Guard::new();
    let mut cpu = resources::CpuThrottle::default();
    memory.check()?;
    let journal = Journal::open(root, count, r, nc, resume)?;
    let invalid = || std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid batch journal");
    let count = journal.header["count"].as_u64().ok_or_else(invalid)? as u32;
    let seed = journal.header["seed"].as_u64().ok_or_else(invalid)?;
    let r = match journal.header["rule"].as_str() {
        Some("Free") => Rule::Free,
        Some("Blocked") => Rule::Blocked,
        Some("Exact") => Rule::Exact,
        Some("Renju") => Rule::Renju,
        _ => return Err(invalid()),
    };
    let nc = journal.header["nc"].as_bool().ok_or_else(invalid)?;
    let run = journal.header["run"]
        .as_str()
        .ok_or_else(invalid)?
        .to_owned();
    let worker_dir = worker_checkpoint::directory(root, &run)?;
    progress.total.store(count, Ordering::Relaxed);
    progress.reset_results();
    progress.throttle.reset();
    progress.worker_stats.reset(0);
    progress.duplicates.store(0, Ordering::Relaxed);
    progress.completed.store(0, Ordering::Relaxed);
    progress.current.store(0, Ordering::Relaxed);
    progress.ply.store(0, Ordering::Relaxed);
    let mut projection = Projection::new(root)?;
    let seen =
        storage::disk_index::DiskIndex::open(&root.join("checkpoints/canonical-scratch.sqlite"))?;
    storage::visit_valid_indexed(
        &root.join("history"),
        |id| seen.insert("match-id", id),
        |v| {
            memory.check()?;
            if cancel.load(Ordering::Relaxed) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Interrupted,
                    "Self-play cancelled during history scan",
                ));
            }
            if v["mode"] == "BotvBot" && v["batch_run"].as_str() != Some(run.as_str()) {
                if let Some(k) = v["canonical_key"].as_str() {
                    seen.insert("canonical", k)?;
                }
            }
            Ok(())
        },
    )?;
    seen.flush()?;
    let mut index = 0u32;
    let mut moves = Vec::new();
    let mut timings = Vec::new();
    let mut b = [0; N * N];
    let mut winner = 0u8;
    for event in journal.events()? {
        memory.check()?;
        if cancel.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let e = event?;
        let v = &e["record"];
        if index >= count || v["match_id"].as_str() != Some(format!("{run}-{index}").as_str()) {
            return Err(invalid());
        }
        match e["kind"].as_str() {
            Some("move") => {
                let side = (moves.len() % 2 + 1) as u8;
                let p = v["pos"]
                    .as_u64()
                    .filter(|&p| p < (N * N) as u64)
                    .ok_or_else(invalid)? as usize;
                if winner != 0
                    || v["ply"].as_u64() != Some(moves.len() as u64 + 1)
                    || v["side"].as_u64() != Some(side as u64)
                    || !engine::legal_for(&b, p, side, r, nc)
                {
                    return Err(invalid());
                }
                b[p] = side;
                moves.push(p);
                timings.push(v["elapsed_ms"].as_u64().unwrap_or(0));
                if engine::win(&b, p, side, r) {
                    winner = side;
                }
            }
            Some("match") => {
                if v["moves"] != json!(moves)
                    || v["winner"] != json!(winner)
                    || v["batch_index"] != json!(index)
                {
                    return Err(invalid());
                }
                if v["reason"] == "board" && !crate::storage::valid_record(v) {
                    return Err(invalid());
                }
                if v["reason"] != "board" && v["reason"] != "no_legal_move" {
                    return Err(invalid());
                }
                if v["reason"] == "no_legal_move"
                    && (winner != 0
                        || (0..N * N)
                            .any(|p| engine::legal_for(&b, p, (moves.len() % 2 + 1) as u8, r, nc)))
                {
                    return Err(invalid());
                }
                if let Some(k) = v["canonical_key"].as_str() {
                    seen.insert("canonical", k)?;
                }
                if v["duplicate"] == true {
                    progress.duplicates.fetch_add(1, Ordering::Relaxed);
                }
                index += 1;
                moves.clear();
                timings.clear();
                b = [0; N * N];
                winner = 0;
            }
            _ => return Err(invalid()),
        }
        projection.apply(&e)?;
        if e["kind"] == "match" {
            worker_checkpoint::discard_committed(&worker_dir, index - 1);
            progress.record_result(index, v["winner"].as_u64().unwrap_or(0) as u8);
        }
    }
    progress.recovered.store(index, Ordering::Relaxed);
    progress.completed.store(index, Ordering::Relaxed);
    let workers = requested.clamp(1, worker_limit());
    progress.worker_stats.reset(workers);
    let mut pool = if workers > 1 {
        Some(parallel::Pool::new_checkpointed(
            seed,
            workers,
            r,
            nc,
            Some(worker_dir.clone()),
            progress.throttle.clone(),
            progress.worker_stats.clone(),
        )?)
    } else {
        None
    };
    while index < count {
        memory.check()?;
        if cancel.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let match_id = format!("{run}-{index}");
        let plan = crate::diversity::Plan::new(seed, index as u64, r, nc);
        progress.current.store(index + 1, Ordering::Relaxed);
        progress.ply.store(moves.len() as u32, Ordering::Relaxed);
        // Resume a partially committed game sequentially; schedule fresh games in order.
        let precomputed = if moves.is_empty() {
            if let Some(pool) = pool.as_mut() {
                let game = pool.take(index, count, cancel)?;
                if cancel.load(Ordering::Relaxed) {
                    return Ok(false);
                }
                Some(game.ok_or_else(invalid)?)
            } else {
                None
            }
        } else {
            None
        };
        // A partial durable prefix or one-worker run reuses the same checkpoint.
        // The worker pool is not dispatched for the already-partial first game.
        let (checkpoint, mut cached) = if precomputed.is_none() {
            let (c, mut cached) =
                worker_checkpoint::Checkpoint::open(&worker_dir, seed, index, r, nc)?;
            c.reconcile(&mut cached, &moves, &timings)?;
            (Some(c), cached)
        } else {
            (None, Vec::new())
        };
        let mut reason = "board";
        while winner == 0 && moves.len() < N * N {
            memory.check()?;
            if cancel.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let ply = moves.len();
            let side = (ply % 2 + 1) as u8;
            let fresh = precomputed.is_none() && ply >= cached.len();
            if fresh && !cpu.before_search(cancel, &progress.throttle) {
                return Ok(false);
            }
            let start = std::time::Instant::now();
            let chosen = match &precomputed {
                Some(game) => game.moves.get(ply).copied(),
                None => cached.get(ply).copied().or_else(|| {
                    plan.choose_controlled(
                        b,
                        side,
                        r,
                        nc,
                        ply,
                        Some(&engine::SearchControl {
                            cancel,
                            deadline: None,
                        }),
                    )
                    .map(|p| (p, start.elapsed().as_millis() as u64))
                }),
            };
            if cancel.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let Some((p, elapsed_ms)) = chosen else {
                if (0..N * N).any(|p| engine::legal_for(&b, p, side, r, nc)) {
                    return Err(invalid());
                }
                reason = "no_legal_move";
                break;
            };
            if !engine::legal_for(&b, p, side, r, nc) {
                return Err(invalid());
            }
            if cancel.load(Ordering::Relaxed) {
                return Ok(false);
            }
            if fresh {
                if let Some(c) = &checkpoint {
                    c.append(ply + 1, p, elapsed_ms)?;
                }
                cached.push((p, elapsed_ms));
            }
            let date = chrono::Local::now().format("%Y-%m-%d").to_string();
            let event = json!({"kind":"move","date":date,"record":{"match_id":match_id,"batch_run":run,"mode":"batch","ply":ply+1,"side":side,"pos":p,"coord":crate::coord(p),"elapsed_ms":elapsed_ms,"level":3,"rule":format!("{r:?}"),"no_center":nc,"plan":plan.metadata(),"source":if ply<plan.opening.len(){"book"}else{"search"}}});
            journal.push(&event)?;
            projection.apply(&event)?;
            b[p] = side;
            moves.push(p);
            timings.push(elapsed_ms);
            progress.ply.store(moves.len() as u32, Ordering::Relaxed);
            if engine::win(&b, p, side, r) {
                winner = side;
            }
        }
        let key = format!("{r:?}:{nc}:{}", crate::diversity::canonical(&moves));
        let duplicate = reason == "board" && !seen.insert("canonical", &key)?;
        let date = chrono::Local::now().format("%Y-%m-%d").to_string();
        let event = json!({"kind":"match","date":date,"record":{"schema_version":1,"match_id":match_id,"batch_run":run,"date":date,"mode":"BotvBot","level":3,"rule":format!("{r:?}"),"no_center":nc,"winner":winner,"reason":reason,"moves":moves,"plan":plan.metadata(),"batch_seed":seed,"batch_index":index,"canonical_key":key,"duplicate":duplicate}});
        journal.push(&event)?;
        projection.apply(&event)?;
        worker_checkpoint::discard_committed(&worker_dir, index);
        progress.record_result(index + 1, winner);
        if duplicate {
            progress.duplicates.fetch_add(1, Ordering::Relaxed);
        }
        index += 1;
        progress.completed.store(index, Ordering::Relaxed);
        moves.clear();
        timings.clear();
        b = [0; N * N];
        winner = 0;
    }
    drop(pool);
    journal.finish()?;
    let _ = std::fs::remove_dir(&worker_dir);
    Ok(true)
}

#[derive(Default)]
pub struct Progress {
    throttle: std::sync::Arc<resources::ThrottleStats>,
    worker_stats: std::sync::Arc<resources::WorkerStats>,
    recovery: resources::recovery::RecoveryStats,
    results: std::sync::Mutex<Results>,
    recovered: std::sync::atomic::AtomicU32,
    total: std::sync::atomic::AtomicU32,
    current: std::sync::atomic::AtomicU32,
    ply: std::sync::atomic::AtomicU32,
    completed: std::sync::atomic::AtomicU32,
    duplicates: std::sync::atomic::AtomicU32,
}
#[derive(Debug, Clone, Default)]
pub struct Results {
    pub counts: [u32; 3],
    pub recent: std::collections::VecDeque<(u32, u8)>,
}
impl Progress {
    pub fn recovery_snapshot(&self) -> resources::RecoverySnapshot {
        self.recovery.snapshot()
    }

    pub fn worker_snapshot(&self) -> resources::WorkerSnapshot {
        self.worker_stats.snapshot()
    }

    pub fn throttle_snapshot(&self) -> resources::ThrottleSnapshot {
        self.throttle.snapshot()
    }

    fn reset_results(&self) {
        *self.results.lock().unwrap_or_else(|e| e.into_inner()) = Results::default();
    }
    fn record_result(&self, index: u32, winner: u8) {
        let mut r = self.results.lock().unwrap_or_else(|e| e.into_inner());
        if winner > 2 {
            return;
        }
        r.counts[winner as usize] += 1;
        if r.recent.len() >= 12 {
            r.recent.pop_front();
        }
        r.recent.push_back((index, winner));
    }
    pub fn results(&self) -> Results {
        self.results
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
    pub fn new(total: u32) -> Self {
        Self {
            total: std::sync::atomic::AtomicU32::new(total),
            ..Default::default()
        }
    }
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            recovered: self.recovered.load(Ordering::Relaxed),
            total: self.total.load(Ordering::Relaxed),
            current: self.current.load(Ordering::Relaxed),
            ply: self.ply.load(Ordering::Relaxed),
            completed: self.completed.load(Ordering::Relaxed),
            duplicates: self.duplicates.load(Ordering::Relaxed),
        }
    }
}
#[derive(Debug, Clone, Copy)]
pub struct Snapshot {
    pub recovered: u32,
    pub total: u32,
    pub current: u32,
    pub ply: u32,
    pub completed: u32,
    pub duplicates: u32,
}
mod journal;
use caro_engine as engine;
use caro_engine::diversity;
use caro_storage as storage;
pub use journal::pending;
fn coord(p: usize) -> String {
    format!("{}{}", (b'A' + (p % N) as u8) as char, p / N + 1)
}

#[cfg(test)]
mod progress_result_tests {
    use super::*;
    #[test]
    fn bounded_recent_results() {
        let p = Progress::new(20);
        for i in 1..=20 {
            p.record_result(i, (i % 3) as u8);
        }
        let r = p.results();
        assert_eq!(r.counts.iter().sum::<u32>(), 20);
        assert_eq!(r.recent.len(), 12);
        assert_eq!(r.recent.front(), Some(&(9, 0)));
        p.reset_results();
        assert_eq!(p.results().counts, [0; 3]);
    }
}
