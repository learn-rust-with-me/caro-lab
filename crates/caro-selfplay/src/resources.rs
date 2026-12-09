//! Conservative defaults for an 8 GiB desktop. This is a cooperative guard, not an OS quota.
use std::time::{Duration, Instant};
pub const MIB: u64 = 1024 * 1024;
pub const PROCESS_LIMIT: u64 = 2048 * MIB;
pub const AVAILABLE_RESERVE: u64 = 1536 * MIB;
#[derive(Debug, Clone, Copy)]
pub struct Memory {
    pub rss: u64,
    pub available: u64,
}
impl Memory {
    pub fn pressured(self) -> bool {
        self.rss >= PROCESS_LIMIT || self.available < AVAILABLE_RESERVE
    }
}
#[cfg(target_os = "linux")]
pub fn sample() -> Option<Memory> {
    fn kb(path: &str, key: &str) -> Option<u64> {
        std::fs::read_to_string(path)
            .ok()?
            .lines()
            .find_map(|line| {
                line.strip_prefix(key)?
                    .split_whitespace()
                    .next()?
                    .parse::<u64>()
                    .ok()?
                    .checked_mul(1024)
            })
    }
    Some(Memory {
        rss: kb("/proc/self/status", "VmRSS:")?,
        available: kb("/proc/meminfo", "MemAvailable:")?,
    })
}
#[cfg(windows)]
pub fn sample() -> Option<Memory> {
    use std::ffi::c_void;
    #[repr(C)]
    struct Status {
        length: u32,
        load: u32,
        total: u64,
        available: u64,
        total_page: u64,
        available_page: u64,
        total_virtual: u64,
        available_virtual: u64,
        extended: u64,
    }
    #[repr(C)]
    struct Counters {
        cb: u32,
        faults: u32,
        peak_working: usize,
        working: usize,
        peak_paged: usize,
        paged: usize,
        peak_nonpaged: usize,
        nonpaged: usize,
        pagefile: usize,
        peak_pagefile: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(status: *mut Status) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
    }
    #[link(name = "psapi")]
    extern "system" {
        fn GetProcessMemoryInfo(process: *mut c_void, counters: *mut Counters, size: u32) -> i32;
    }
    // Both structures are integer-only C layouts and their size fields are initialized before the calls.
    unsafe {
        let mut status: Status = std::mem::zeroed();
        status.length = std::mem::size_of::<Status>() as u32;
        let mut counters: Counters = std::mem::zeroed();
        counters.cb = std::mem::size_of::<Counters>() as u32;
        let size = counters.cb;
        if GlobalMemoryStatusEx(&mut status) == 0
            || GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) == 0
        {
            return None;
        }
        Some(Memory {
            rss: counters.working as u64,
            available: status.available,
        })
    }
}
#[cfg(not(any(windows, target_os = "linux")))]
pub fn sample() -> Option<Memory> {
    None
}

pub(crate) struct Guard {
    next: Instant,
}
impl Guard {
    pub(crate) fn new() -> Self {
        Self {
            next: Instant::now(),
        }
    }
    pub(crate) fn check(&mut self) -> std::io::Result<()> {
        if Instant::now() < self.next {
            return Ok(());
        }
        self.next = Instant::now() + Duration::from_millis(500);
        if sample().is_some_and(Memory::pressured) {
            return Err(std::io::Error::new(std::io::ErrorKind::OutOfMemory, "8 GiB profile: memory pressure; checkpoint retained. Close other applications before resuming."));
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thresholds() {
        assert!(!Memory {
            rss: PROCESS_LIMIT - 1,
            available: AVAILABLE_RESERVE
        }
        .pressured());
        assert!(Memory {
            rss: PROCESS_LIMIT,
            available: AVAILABLE_RESERVE
        }
        .pressured());
        assert!(Memory {
            rss: 0,
            available: AVAILABLE_RESERVE - 1
        }
        .pressured());
    }
    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn os_sample() {
        assert!(sample().is_some_and(|m| m.rss > 0 && m.available > 0));
    }
}

/// CPU utilization normalized to total logical CPU capacity, sampled at most once per second.
#[derive(Debug, Clone, Copy)]
pub struct CpuUsage {
    pub process_percent: f64,
    pub system_percent: f64,
}
#[derive(Clone, Copy)]
struct CpuTicks {
    total: u64,
    idle: u64,
    process: u64,
}
fn cpu_delta(a: CpuTicks, b: CpuTicks) -> Option<CpuUsage> {
    let total = b.total.checked_sub(a.total)?;
    let idle = b.idle.checked_sub(a.idle)?;
    let process = b.process.checked_sub(a.process)?;
    if total == 0 || idle > total {
        return None;
    }
    Some(CpuUsage {
        process_percent: (100.0 * process as f64 / total as f64).clamp(0., 100.),
        system_percent: 100.0 * (total - idle) as f64 / total as f64,
    })
}
#[cfg(target_os = "linux")]
fn cpu_ticks() -> Option<CpuTicks> {
    let stat = std::fs::read_to_string("/proc/stat").ok()?;
    let mut fields = stat.lines().next()?.split_whitespace();
    if fields.next()? != "cpu" {
        return None;
    }
    let v: Vec<u64> = fields
        .take(8)
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    if v.len() < 5 {
        return None;
    }
    let total = v.iter().try_fold(0u64, |a, b| a.checked_add(*b))?;
    let p = std::fs::read_to_string("/proc/self/stat").ok()?;
    // comm may contain spaces and parentheses; the last ')' ends it.
    let fields: Vec<&str> = p.rsplit_once(')')?.1.split_whitespace().collect();
    let user: u64 = fields.get(11)?.parse().ok()?;
    let kernel: u64 = fields.get(12)?.parse().ok()?;
    Some(CpuTicks {
        total,
        idle: v[3].checked_add(v[4])?,
        process: user.checked_add(kernel)?,
    })
}
#[cfg(windows)]
fn cpu_ticks() -> Option<CpuTicks> {
    use std::ffi::c_void;
    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    impl FileTime {
        fn ticks(&self) -> u64 {
            ((self.high as u64) << 32) | self.low as u64
        }
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
        fn GetProcessTimes(
            process: *mut c_void,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
    }
    unsafe {
        let mut idle: FileTime = std::mem::zeroed();
        let mut k: FileTime = std::mem::zeroed();
        let mut u: FileTime = std::mem::zeroed();
        let mut creation: FileTime = std::mem::zeroed();
        let mut exit: FileTime = std::mem::zeroed();
        let mut pk: FileTime = std::mem::zeroed();
        let mut pu: FileTime = std::mem::zeroed();
        if GetSystemTimes(&mut idle, &mut k, &mut u) == 0
            || GetProcessTimes(
                GetCurrentProcess(),
                &mut creation,
                &mut exit,
                &mut pk,
                &mut pu,
            ) == 0
        {
            return None;
        }
        Some(CpuTicks {
            total: k.ticks().checked_add(u.ticks())?,
            idle: idle.ticks(),
            process: pk.ticks().checked_add(pu.ticks())?,
        })
    }
}
#[cfg(not(any(windows, target_os = "linux")))]
fn cpu_ticks() -> Option<CpuTicks> {
    None
}
pub fn cpu_sample() -> Option<CpuUsage> {
    use std::sync::{Mutex, OnceLock};
    type State = (Instant, Option<CpuTicks>, Option<CpuUsage>);
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    let mut state = STATE
        .get_or_init(|| Mutex::new((Instant::now(), cpu_ticks(), None)))
        .lock()
        .ok()?;
    if state.0.elapsed() >= Duration::from_secs(1) {
        let next = cpu_ticks();
        state.2 = state.1.zip(next).and_then(|(a, b)| cpu_delta(a, b));
        state.1 = next;
        state.0 = Instant::now();
    }
    state.2
}
#[cfg(test)]
mod cpu_tests {
    use super::*;
    #[test]
    fn normalized_delta() {
        let a = CpuTicks {
            total: 100,
            idle: 50,
            process: 10,
        };
        let b = CpuTicks {
            total: 200,
            idle: 80,
            process: 30,
        };
        let x = cpu_delta(a, b).unwrap();
        assert_eq!(x.process_percent, 20.);
        assert_eq!(x.system_percent, 70.);
        assert!(cpu_delta(b, a).is_none());
        assert!(cpu_delta(a, a).is_none());
    }
}

mod throttle;
pub use throttle::ThrottleSnapshot;
pub(crate) use throttle::{CpuThrottle, ThrottleStats};

mod admission;
pub use admission::WorkerSnapshot;
pub(crate) use admission::{Admission, WorkerStats};
