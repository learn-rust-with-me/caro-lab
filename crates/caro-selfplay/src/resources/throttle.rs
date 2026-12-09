//! Cooperative CPU yielding between fresh searches, not an OS quota.
use super::{cpu_sample, CpuUsage};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const WAIT_MS: u64 = 200;
const SLICE_MS: u64 = 25;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ThrottleSnapshot {
    pub events: u64,
    /// Aggregate elapsed worker-wait time, not batch wall-clock time.
    pub waited_ms: u64,
}

#[derive(Default)]
pub(crate) struct ThrottleStats {
    events: AtomicU64,
    waited_ms: AtomicU64,
}

impl ThrottleStats {
    fn record(&self, elapsed: Duration) {
        self.events.fetch_add(1, Ordering::Relaxed);
        self.waited_ms.fetch_add(
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
            Ordering::Relaxed,
        );
    }

    pub(crate) fn reset(&self) {
        self.events.store(0, Ordering::Relaxed);
        self.waited_ms.store(0, Ordering::Relaxed);
    }

    pub(crate) fn snapshot(&self) -> ThrottleSnapshot {
        ThrottleSnapshot {
            events: self.events.load(Ordering::Relaxed),
            waited_ms: self.waited_ms.load(Ordering::Relaxed),
        }
    }
}

#[derive(Default)]
pub(crate) struct CpuThrottle {
    active: bool,
}

impl CpuThrottle {
    fn pressured(&mut self, sample: Option<CpuUsage>) -> bool {
        let Some(cpu) = sample.filter(|m| {
            (0.0..=100.0).contains(&m.process_percent)
                && (0.0..=100.0).contains(&m.system_percent)
        }) else {
            self.active = false;
            return false;
        };
        if self.active {
            if cpu.process_percent <= 40.0 && cpu.system_percent <= 75.0 {
                self.active = false;
            }
        } else if cpu.process_percent >= 50.0 || cpu.system_percent >= 85.0 {
            self.active = true;
        }
        self.active
    }

    pub(crate) fn before_search(&mut self, cancel: &AtomicBool, stats: &ThrottleStats) -> bool {
        self.wait_with(cpu_sample(), cancel, stats, std::thread::sleep)
    }

    fn wait_with(
        &mut self,
        sample: Option<CpuUsage>,
        cancel: &AtomicBool,
        stats: &ThrottleStats,
        mut sleep: impl FnMut(Duration),
    ) -> bool {
        if cancel.load(Ordering::Relaxed) {
            return false;
        }
        if self.pressured(sample) {
            let start = Instant::now();
            let mut slept = false;
            for _ in 0..WAIT_MS / SLICE_MS {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                sleep(Duration::from_millis(SLICE_MS));
                slept = true;
            }
            if slept {
                stats.record(start.elapsed());
            }
        }
        !cancel.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cpu(process_percent: f64, system_percent: f64) -> CpuUsage {
        CpuUsage {
            process_percent,
            system_percent,
        }
    }

    #[test]
    fn threshold_and_hysteresis() {
        let mut t = CpuThrottle::default();
        assert!(!t.pressured(Some(cpu(49.0, 84.0))));
        assert!(t.pressured(Some(cpu(50.0, 10.0))));
        assert!(t.pressured(Some(cpu(45.0, 76.0))));
        assert!(t.pressured(Some(cpu(40.0, 76.0))));
        assert!(!t.pressured(Some(cpu(40.0, 75.0))));
        assert!(t.pressured(Some(cpu(0.0, 85.0))));
        assert!(!t.pressured(Some(cpu(0.0, 75.0))));
    }

    #[test]
    fn unavailable_or_invalid_sample_clears_pressure() {
        let mut t = CpuThrottle::default();
        for invalid in [None, Some(cpu(f64::NAN, 90.0)), Some(cpu(101.0, 90.0))] {
            assert!(t.pressured(Some(cpu(80.0, 90.0))));
            assert!(!t.pressured(invalid));
            assert!(!t.pressured(Some(cpu(45.0, 80.0))));
        }
    }

    #[test]
    fn bounded_wait_slices_and_event_count() {
        let mut t = CpuThrottle::default();
        let stats = ThrottleStats::default();
        let cancel = AtomicBool::new(false);
        let mut slices = Vec::new();
        assert!(t.wait_with(Some(cpu(50.0, 85.0)), &cancel, &stats, |d| {
            slices.push(d);
        }));
        assert_eq!(slices, vec![Duration::from_millis(25); 8]);
        assert_eq!(stats.snapshot().events, 1);
        assert!(t.wait_with(Some(cpu(0.0, 0.0)), &cancel, &stats, |_| {
            panic!("low CPU must not wait");
        }));
        assert_eq!(stats.snapshot().events, 1);
    }

    #[test]
    fn cancellation_during_wait_stops_before_another_slice() {
        let mut t = CpuThrottle::default();
        let stats = ThrottleStats::default();
        let cancel = AtomicBool::new(false);
        let mut calls = 0;
        assert!(!t.wait_with(Some(cpu(80.0, 95.0)), &cancel, &stats, |_| {
            calls += 1;
            cancel.store(true, Ordering::Relaxed);
        }));
        assert_eq!(calls, 1);
        assert_eq!(stats.snapshot().events, 1);
    }

    #[test]
    fn pre_cancelled_search_does_not_wait() {
        let mut t = CpuThrottle::default();
        let stats = ThrottleStats::default();
        let cancel = AtomicBool::new(true);
        assert!(!t.wait_with(Some(cpu(90.0, 95.0)), &cancel, &stats, |_| {
            panic!("cancelled worker must not wait");
        }));
        assert_eq!(stats.snapshot(), ThrottleSnapshot::default());
    }

    #[test]
    fn aggregate_counters_reset_per_batch() {
        let stats = ThrottleStats::default();
        std::thread::scope(|s| {
            for _ in 0..2 {
                s.spawn(|| stats.record(Duration::from_millis(25)));
            }
        });
        assert_eq!(
            stats.snapshot(),
            ThrottleSnapshot {
                events: 2,
                waited_ms: 50,
            }
        );
        stats.reset();
        assert_eq!(stats.snapshot(), ThrottleSnapshot::default());
    }
}
