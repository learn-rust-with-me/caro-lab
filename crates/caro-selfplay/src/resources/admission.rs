//! RAM-based admission for an existing pool. No CPU quota or preemption.
use super::{Memory, MIB};
use std::sync::Mutex;

const REDUCE_RSS: u64 = 1536 * MIB;
const REDUCE_AVAILABLE: u64 = 2048 * MIB;
const RESTORE_RSS: u64 = 1280 * MIB;
const RESTORE_AVAILABLE: u64 = 2560 * MIB;
const HEALTHY_SAMPLES: u8 = 3;

pub(crate) struct Admission {
    max: usize,
    target: usize,
    healthy: u8,
}

impl Admission {
    pub(crate) fn new(max: usize) -> Self {
        Self {
            max: max.clamp(1, 2),
            target: 1,
            healthy: 0,
        }
    }

    pub(crate) fn target(&self) -> usize {
        self.target
    }

    pub(crate) fn observe(&mut self, memory: Option<Memory>) {
        let Some(m) = memory else {
            self.target = 1;
            self.healthy = 0;
            return;
        };
        if m.rss >= REDUCE_RSS || m.available < REDUCE_AVAILABLE {
            self.target = 1;
            self.healthy = 0;
        } else if m.rss <= RESTORE_RSS && m.available >= RESTORE_AVAILABLE {
            self.healthy = self.healthy.saturating_add(1);
            if self.healthy >= HEALTHY_SAMPLES {
                self.target = self.max;
            }
        } else {
            self.healthy = 0;
        }
    }
}

/// Pool admission is a scheduling target, not a count of OS CPU threads.
/// In-flight may temporarily exceed target while existing games drain.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorkerSnapshot {
    pub configured: usize,
    pub target: usize,
    pub inflight: usize,
    pub buffered: usize,
    pub reductions: u64,
    pub restorations: u64,
}

#[derive(Default)]
pub(crate) struct WorkerStats(Mutex<WorkerSnapshot>);

impl WorkerStats {
    pub(crate) fn reset(&self, configured: usize) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = WorkerSnapshot {
            configured,
            target: usize::from(configured > 0),
            ..Default::default()
        };
    }

    pub(crate) fn update(&self, target: usize, inflight: usize, buffered: usize) {
        let mut s = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if target < s.target {
            s.reductions = s.reductions.saturating_add(1);
        } else if target > s.target {
            s.restorations = s.restorations.saturating_add(1);
        }
        s.target = target;
        s.inflight = inflight;
        s.buffered = buffered;
    }

    pub(crate) fn finish(&self) {
        let mut s = self.0.lock().unwrap_or_else(|e| e.into_inner());
        s.inflight = 0;
        s.buffered = 0;
    }

    pub(crate) fn snapshot(&self) -> WorkerSnapshot {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory(rss: u64, available: u64) -> Memory {
        Memory {
            rss: rss * MIB,
            available: available * MIB,
        }
    }

    #[test]
    fn recovery_requires_three_consecutive_healthy_samples() {
        let mut a = Admission::new(2);
        let healthy = Some(memory(1280, 2560));
        a.observe(healthy);
        a.observe(healthy);
        assert_eq!(a.target(), 1);
        a.observe(Some(memory(1400, 2300)));
        for _ in 0..2 {
            a.observe(healthy);
            assert_eq!(a.target(), 1);
        }
        a.observe(healthy);
        assert_eq!(a.target(), 2);
        a.observe(Some(memory(1400, 2300)));
        assert_eq!(a.target(), 2);
    }

    #[test]
    fn pressure_or_unknown_memory_reduces_admission() {
        let mut a = Admission::new(2);
        for low in [Some(memory(1536, 4096)), Some(memory(500, 2047)), None] {
            for _ in 0..3 {
                a.observe(Some(memory(1000, 4096)));
            }
            assert_eq!(a.target(), 2);
            a.observe(low);
            assert_eq!(a.target(), 1);
            a.observe(Some(memory(1400, 2300)));
            assert_eq!(a.target(), 1);
        }
    }

    #[test]
    fn single_worker_never_scales_up() {
        let mut a = Admission::new(1);
        for _ in 0..10 {
            a.observe(Some(memory(500, 4096)));
        }
        assert_eq!(a.target(), 1);
    }

    #[test]
    fn coherent_telemetry_counts_transitions_and_clears_live_counts() {
        let s = WorkerStats::default();
        s.reset(2);
        s.update(2, 2, 0);
        s.update(1, 2, 0);
        s.update(1, 1, 1);
        assert_eq!(
            s.snapshot(),
            WorkerSnapshot {
                configured: 2,
                target: 1,
                inflight: 1,
                buffered: 1,
                reductions: 1,
                restorations: 1,
            }
        );
        s.finish();
        assert_eq!(s.snapshot().inflight, 0);
        assert_eq!(s.snapshot().buffered, 0);
        assert_eq!(s.snapshot().reductions, 1);
        s.reset(1);
        assert_eq!(s.snapshot().configured, 1);
        assert_eq!(s.snapshot().restorations, 0);
    }
}
