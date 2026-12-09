//! SEAF cooperative resource guard, based on Caro's existing self-play memory sampler.
use std::time::Instant;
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

/// Enabled only for a bounded learning session. No hard OS-level quota.
pub fn check(deadline: Option<Instant>) -> Result<(), String> {
    let Some(deadline) = deadline else {
        return Ok(());
    };
    if Instant::now() >= deadline {
        return Err("learning_time_budget_exhausted".into());
    }
    if sample().is_some_and(Memory::pressured) {
        return Err("learning_memory_pressure".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deadline_and_memory_thresholds() {
        assert!(check(None).is_ok());
        assert!(check(Some(Instant::now())).is_err());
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
}
