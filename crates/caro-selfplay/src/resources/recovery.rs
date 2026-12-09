//! Bounded recovery after a complete batch attempt has unwound.
use super::{Memory, MIB};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const MAX_EPISODES: u32 = 2;
const MAX_SAMPLES: usize = 60;
const HEALTHY_SAMPLES: u8 = 3;
const RECOVERY_RSS: u64 = 1536 * MIB;
const RECOVERY_AVAILABLE: u64 = 2048 * MIB;

#[derive(Debug)]
struct MemoryPressure;

impl std::fmt::Display for MemoryPressure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("8 GiB profile: memory pressure; release RAM before resuming.")
    }
}

impl std::error::Error for MemoryPressure {}

pub(crate) fn pressure_error() -> io::Error {
    io::Error::new(io::ErrorKind::OutOfMemory, MemoryPressure)
}

fn is_pressure(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::OutOfMemory
        && e.get_ref().is_some_and(|cause| cause.is::<MemoryPressure>())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RecoveryState {
    #[default]
    Idle,
    Running,
    WaitingForMemory,
    Retrying,
    Completed,
    Paused,
    MemoryPaused,
    Failed,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RecoverySnapshot {
    pub state: RecoveryState,
    pub episodes: u32,
    pub retries: u32,
    pub waited_ms: u64,
}

#[derive(Default)]
pub(crate) struct RecoveryStats(Mutex<RecoverySnapshot>);

impl RecoveryStats {
    pub(crate) fn reset(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = RecoverySnapshot::default();
    }

    pub(crate) fn set_state(&self, state: RecoveryState) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).state = state;
    }

    pub(crate) fn snapshot(&self) -> RecoverySnapshot {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn begin_wait(&self) {
        let mut s = self.0.lock().unwrap_or_else(|e| e.into_inner());
        s.state = RecoveryState::WaitingForMemory;
        s.episodes += 1;
    }

    fn record_wait(&self, elapsed: Duration) {
        let mut s = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
        s.waited_ms = s.waited_ms.saturating_add(ms);
    }

    fn retry(&self) {
        let mut s = self.0.lock().unwrap_or_else(|e| e.into_inner());
        s.state = RecoveryState::Retrying;
        s.retries += 1;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WaitOutcome {
    Ready,
    Cancelled,
    Exhausted,
}

fn wait_with(
    cancel: &AtomicBool,
    mut sample: impl FnMut() -> Option<Memory>,
    mut sleep: impl FnMut(Duration),
    max_samples: usize,
) -> WaitOutcome {
    let mut healthy = 0;
    for i in 0..max_samples {
        if cancel.load(Ordering::Relaxed) {
            return WaitOutcome::Cancelled;
        }
        if sample().is_some_and(|m| m.rss <= RECOVERY_RSS && m.available >= RECOVERY_AVAILABLE) {
            healthy += 1;
        } else {
            healthy = 0;
        }
        if cancel.load(Ordering::Relaxed) {
            return WaitOutcome::Cancelled;
        }
        if healthy >= HEALTHY_SAMPLES {
            return WaitOutcome::Ready;
        }
        if i + 1 < max_samples {
            for _ in 0..10 {
                if cancel.load(Ordering::Relaxed) {
                    return WaitOutcome::Cancelled;
                }
                sleep(Duration::from_millis(100));
            }
        }
    }
    if cancel.load(Ordering::Relaxed) {
        WaitOutcome::Cancelled
    } else {
        WaitOutcome::Exhausted
    }
}

pub(crate) fn wait_for_memory(cancel: &AtomicBool) -> WaitOutcome {
    wait_with(cancel, super::sample, std::thread::sleep, MAX_SAMPLES)
}

/// Caller holds the existing exclusive project lock and validates the
/// initial fresh/resume request. An attempt must release its local resources
/// before returning; only this typed pressure error permits automatic retry.
pub(crate) fn run_with_recovery(
    mut resume: bool,
    cancel: &AtomicBool,
    stats: &RecoveryStats,
    mut attempt: impl FnMut(bool) -> io::Result<bool>,
    mut pending: impl FnMut() -> bool,
    mut wait: impl FnMut(&AtomicBool) -> WaitOutcome,
) -> io::Result<bool> {
    stats.reset();
    stats.set_state(RecoveryState::Running);
    loop {
        if cancel.load(Ordering::Relaxed) {
            stats.set_state(RecoveryState::Paused);
            return Ok(false);
        }
        let pressure = match attempt(resume) {
            Ok(done) => {
                stats.set_state(if done {
                    RecoveryState::Completed
                } else {
                    RecoveryState::Paused
                });
                return Ok(done);
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted && cancel.load(Ordering::Relaxed) => {
                stats.set_state(RecoveryState::Paused);
                return Ok(false);
            }
            Err(e) if is_pressure(&e) => e,
            Err(e) => {
                stats.set_state(RecoveryState::Failed);
                return Err(e);
            }
        };
        if cancel.load(Ordering::Relaxed) {
            stats.set_state(RecoveryState::Paused);
            return Ok(false);
        }
        if stats.snapshot().episodes >= MAX_EPISODES {
            stats.set_state(RecoveryState::MemoryPaused);
            return Err(pressure);
        }
        stats.begin_wait();
        let start = Instant::now();
        let outcome = wait(cancel);
        stats.record_wait(start.elapsed());
        if cancel.load(Ordering::Relaxed) || outcome == WaitOutcome::Cancelled {
            stats.set_state(RecoveryState::Paused);
            return Ok(false);
        }
        if outcome == WaitOutcome::Exhausted {
            stats.set_state(RecoveryState::MemoryPaused);
            return Err(pressure);
        }
        // Never turn an existing resume request into a fresh batch.
        // Under the exclusive lock, a new pending journal belongs to us.
        resume = resume || pending();
        stats.retry();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rule;
    use std::cell::Cell;

    fn healthy() -> Memory {
        Memory {
            rss: RECOVERY_RSS,
            available: RECOVERY_AVAILABLE,
        }
    }

    #[test]
    fn recovery_requires_three_consecutive_healthy_samples() {
        let samples = [
            Some(healthy()),
            Some(healthy()),
            None,
            Some(healthy()),
            Some(Memory {
                rss: RECOVERY_RSS + 1,
                available: RECOVERY_AVAILABLE,
            }),
            Some(healthy()),
            Some(healthy()),
            Some(healthy()),
        ];
        let mut samples = samples.into_iter();
        let mut waits = 0;
        let result = wait_with(
            &AtomicBool::new(false),
            || samples.next().flatten(),
            |d| {
                assert_eq!(d, Duration::from_millis(100));
                waits += 1;
            },
            8,
        );
        assert_eq!(result, WaitOutcome::Ready);
        assert_eq!(waits, 70);
    }

    #[test]
    fn missing_samples_exhaust_without_infinite_wait() {
        let mut waits = 0;
        let result = wait_with(&AtomicBool::new(false), || None, |_| waits += 1, MAX_SAMPLES);
        assert_eq!(result, WaitOutcome::Exhausted);
        assert_eq!(waits, (MAX_SAMPLES - 1) * 10);
    }

    #[test]
    fn wait_is_cancelled_between_sleep_slices() {
        let cancel = AtomicBool::new(false);
        let mut waits = 0;
        let result = wait_with(
            &cancel,
            || None,
            |_| {
                waits += 1;
                cancel.store(true, Ordering::Relaxed);
            },
            MAX_SAMPLES,
        );
        assert_eq!(result, WaitOutcome::Cancelled);
        assert_eq!(waits, 1);
    }

    #[test]
    fn retry_cap_and_fresh_then_resume() {
        let cancel = AtomicBool::new(false);
        let stats = RecoveryStats::default();
        let journal = Cell::new(false);
        let mut resumes = Vec::new();
        let err = run_with_recovery(
            false,
            &cancel,
            &stats,
            |resume| {
                resumes.push(resume);
                if resumes.len() == 2 {
                    journal.set(true);
                }
                Err(pressure_error())
            },
            || journal.get(),
            |_| WaitOutcome::Ready,
        )
        .unwrap_err();
        assert!(is_pressure(&err));
        assert_eq!(resumes, vec![false, false, true]);
        let s = stats.snapshot();
        assert_eq!(s.state, RecoveryState::MemoryPaused);
        assert_eq!(s.episodes, MAX_EPISODES);
        assert_eq!(s.retries, MAX_EPISODES);
    }

    #[test]
    fn unrelated_errors_are_not_retried() {
        let stats = RecoveryStats::default();
        for kind in [io::ErrorKind::InvalidData, io::ErrorKind::OutOfMemory] {
            let err = run_with_recovery(
                true,
                &AtomicBool::new(false),
                &stats,
                |_| Err(io::Error::new(kind, "not the memory guard")),
                || panic!("must not inspect checkpoint"),
                |_| panic!("must not retry"),
            )
            .unwrap_err();
            assert_eq!(err.kind(), kind);
            assert_eq!(stats.snapshot().state, RecoveryState::Failed);
            assert_eq!(stats.snapshot().episodes, 0);
        }
    }

    #[test]
    fn cancel_or_exhaustion_does_not_restart_attempt() {
        let cancel = AtomicBool::new(false);
        let stats = RecoveryStats::default();
        let mut attempts = 0;
        let paused = run_with_recovery(
            true,
            &cancel,
            &stats,
            |_| {
                attempts += 1;
                Err(pressure_error())
            },
            || panic!("must not resume"),
            |c| {
                c.store(true, Ordering::Relaxed);
                WaitOutcome::Cancelled
            },
        )
        .unwrap();
        assert!(!paused);
        assert_eq!(attempts, 1);
        assert_eq!(stats.snapshot().state, RecoveryState::Paused);
        cancel.store(false, Ordering::Relaxed);
        let err = run_with_recovery(
            true,
            &cancel,
            &stats,
            |_| {
                attempts += 1;
                Err(pressure_error())
            },
            || panic!("must not resume"),
            |_| WaitOutcome::Exhausted,
        )
        .unwrap_err();
        assert!(is_pressure(&err));
        assert_eq!(attempts, 2);
        assert_eq!(stats.snapshot().state, RecoveryState::MemoryPaused);
        assert_eq!(stats.snapshot().retries, 0);
    }

    #[test]
    fn interrupted_history_scan_is_a_pause_if_cancelled() {
        let cancel = AtomicBool::new(false);
        let stats = RecoveryStats::default();
        let done = run_with_recovery(
            true,
            &cancel,
            &stats,
            |_| {
                cancel.store(true, Ordering::Relaxed);
                Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"))
            },
            || panic!("must not resume"),
            |_| panic!("must not wait"),
        )
        .unwrap();
        assert!(!done);
        assert_eq!(stats.snapshot().state, RecoveryState::Paused);
    }

    #[test]
    fn pressure_retry_replays_same_durable_worker_checkpoint() {
        use crate::journal::Journal;
        use crate::test_process::{self, Temp};
        use crate::worker_checkpoint::Checkpoint;
        let _serial = test_process::parent_case_guard();
        let temp = Temp::new();
        let root = temp.0.join("data");
        let progress = crate::Progress::new(1);
        let cancel = AtomicBool::new(false);
        let stats = RecoveryStats::default();
        let mut run = String::new();
        {
            let _lock = crate::storage::lock_project(&root).unwrap();
            let done = run_with_recovery(
                false,
                &cancel,
                &stats,
                |resume| {
                    if !resume {
                        let j = Journal::open(&root, 1, Rule::Free, false, false)?;
                        run = j.header["run"].as_str().unwrap().to_owned();
                        let seed = j.header["seed"].as_u64().unwrap();
                        let dir = crate::worker_checkpoint::directory(&root, &run)?;
                        let (c, m) = Checkpoint::open(&dir, seed, 0, Rule::Free, false)?;
                        assert!(m.is_empty());
                        for (i, p) in [0, 30, 1, 32, 2, 34, 3, 36, 4].into_iter().enumerate() {
                            c.append(i + 1, p, 1)?;
                        }
                        return Err(pressure_error());
                    }
                    let j = Journal::open(&root, 0, Rule::Free, false, true)?;
                    assert_eq!(j.header["run"].as_str(), Some(run.as_str()));
                    crate::run_batch_with_workers(
                        &root,
                        1,
                        Rule::Free,
                        false,
                        &cancel,
                        &progress,
                        crate::BatchOptions {
                            resume,
                            workers: 1,
                        },
                    )
                },
                || crate::pending(&root),
                |_| WaitOutcome::Ready,
            )
            .unwrap();
            assert!(done);
        }
        assert_eq!(stats.snapshot().state, RecoveryState::Completed);
        assert_eq!(stats.snapshot().retries, 1);
        assert!(!crate::pending(&root));
        assert!(root
            .join("checkpoints")
            .join(format!("selfplay-{run}.jsonl"))
            .exists());
        assert_eq!(progress.snapshot().completed, 1);
        let report =
            test_process::after_release(|| crate::storage::dataset_audit::audit(&root)).unwrap();
        assert!(report.training_ready(), "{report:?}");
        assert_eq!(report.history.valid, 1);
        assert_eq!(report.matches.valid, 1);
        assert_eq!(report.moves.valid, 9);
    }
}
