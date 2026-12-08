//! Bounded parallel computation; only the coordinator writes the journal.
use crate::{diversity::Plan, engine, Rule, N};
use std::{io, sync::atomic::{AtomicBool, Ordering}, time::Instant};

pub fn workers() -> usize {
    let available = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let requested = std::env::var("CARO_SELFPLAY_WORKERS").ok()
        .and_then(|v| v.parse::<usize>().ok()).unwrap_or(1);
    requested.clamp(1, available.min(8))
}

pub(crate) struct Computed {
    pub moves: Vec<(usize, u64)>,
}

fn compute(seed: u64, index: u32, rule: Rule, nc: bool, cancel: &AtomicBool) -> Option<Computed> {
    let plan = Plan::new(seed, index as u64, rule, nc);
    let mut board = [0; N*N];
    let mut moves = Vec::new();
    while moves.len() < N*N {
        if cancel.load(Ordering::Relaxed) { return None; }
        let ply = moves.len();
        let side = (ply % 2 + 1) as u8;
        let start = Instant::now();
        let Some(p) = plan.choose_controlled(board, side, rule, nc, ply, Some(&engine::SearchControl { cancel, deadline: None }))
            .filter(|&p| engine::legal_for(&board, p, side, rule, nc)) else { break; };
        if cancel.load(Ordering::Relaxed) { return None; }
        moves.push((p, start.elapsed().as_millis() as u64));
        board[p] = side;
        if engine::win(&board, p, side, rule) { break; }
    }
    if cancel.load(Ordering::Relaxed) { None } else { Some(Computed { moves }) }
}

/// A fixed set of workers reused across waves. Only the caller commits records.
pub(crate) struct Pool {
    jobs: Vec<std::sync::mpsc::SyncSender<u32>>,
    results: std::sync::mpsc::Receiver<(usize, Option<Computed>)>,
    stop: std::sync::Arc<AtomicBool>,
    handles: Vec<std::thread::JoinHandle<()>>,
}
impl Pool {
    pub(crate) fn new(seed: u64, count: usize, rule: Rule, nc: bool) -> io::Result<Self> {
        use std::sync::{mpsc, Arc};
        if !(1..=8).contains(&count) { return Err(io::Error::new(io::ErrorKind::InvalidInput, "Invalid worker count")); }
        let (tx, results) = mpsc::sync_channel(count);
        let mut pool = Self { jobs: Vec::new(), results, stop: Arc::new(AtomicBool::new(false)), handles: Vec::new() };
        for i in 0..count {
            let (send, recv) = mpsc::sync_channel(1);
            let tx = tx.clone();
            let stop = pool.stop.clone();
            let handle = std::thread::Builder::new().name(format!("caro-selfplay-{i}")).spawn(move || {
                while let Ok(index) = recv.recv() {
                    if stop.load(Ordering::Relaxed) { break; }
                    let game = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| compute(seed,index,rule,nc,&stop)));
                    match game {
                        Ok(game) => { if tx.send((i,game)).is_err() { break; } }
                        Err(_) => { stop.store(true,Ordering::Relaxed); break; }
                    }
                }
            })?;
            pool.jobs.push(send);
            pool.handles.push(handle);
        }
        Ok(pool)
    }
    pub(crate) fn wave(&self, first: u32, count: usize, cancel: &AtomicBool) -> io::Result<Vec<Option<Computed>>> {
        use std::sync::mpsc::RecvTimeoutError;
        if count > self.jobs.len() { return Err(io::Error::new(io::ErrorKind::InvalidInput,"Wave exceeds pool capacity")); }
        let mut out: Vec<Option<Computed>> = (0..count).map(|_|None).collect();
        if cancel.load(Ordering::Relaxed) { self.stop.store(true,Ordering::Relaxed); return Ok(out); }
        for (i, job) in self.jobs.iter().take(count).enumerate() {
            job.send(first+i as u32).map_err(|_|io::Error::new(io::ErrorKind::BrokenPipe,"Worker unavailable"))?;
        }
        let mut received = 0;
        while received < count {
            if cancel.load(Ordering::Relaxed) { self.stop.store(true,Ordering::Relaxed); return Ok((0..count).map(|_|None).collect()); }
            if self.stop.load(Ordering::Relaxed) { return Err(io::Error::new(io::ErrorKind::Other,"Worker stopped unexpectedly")); }
            match self.results.recv_timeout(std::time::Duration::from_millis(50)) {
                Ok((i,game)) if i < count => { out[i]=game; received+=1; }
                Ok(_) => return Err(io::Error::new(io::ErrorKind::InvalidData,"Invalid worker result")),
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Err(io::Error::new(io::ErrorKind::BrokenPipe,"Workers disconnected")),
            }
        }
        Ok(out)
    }
}
impl Drop for Pool {
    fn drop(&mut self) {
        self.stop.store(true,Ordering::Relaxed);
        self.jobs.clear();
        // Each worker sends at most one result per wave; capacity equals worker count.
        for handle in self.handles.drain(..) { let _ = handle.join(); }
    }
}
#[cfg(test)]
fn wave(seed:u64,first:u32,count:usize,rule:Rule,nc:bool,cancel:&AtomicBool)->io::Result<Vec<Option<Computed>>> {
    Pool::new(seed,count,rule,nc)?.wave(first,count,cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelled_wave_has_no_results() {
        let cancel = AtomicBool::new(true);
        let results = wave(42, 0, 2, Rule::Free, false, &cancel).unwrap();
        assert!(results.iter().all(Option::is_none));
    }
    #[test]
    #[ignore = "expensive full-game search"]
    fn parallel_matches_sequential() {
        let cancel = AtomicBool::new(false);
        let a = wave(42, 0, 2, Rule::Free, false, &cancel).unwrap();
        for (i, game) in a.into_iter().enumerate() {
            let b = compute(42, i as u32, Rule::Free, false, &cancel).unwrap();
            assert_eq!(game.unwrap().moves.iter().map(|m| m.0).collect::<Vec<_>>(), b.moves.iter().map(|m| m.0).collect::<Vec<_>>());
        }
    }
}
