//! Bounded parallel computation; only the coordinator writes the journal.
use crate::{diversity::Plan, engine, Rule, N};
use std::{io, sync::atomic::{AtomicBool, Ordering}, time::Instant};

pub fn workers() -> usize {
    let available = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let requested = std::env::var("CARO_SELFPLAY_WORKERS").ok()
        .and_then(|v| v.parse::<usize>().ok()).unwrap_or(1);
    requested.clamp(1, available.min(2))
}
pub fn worker_limit() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(2)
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

/// Fixed workers, bounded look-ahead, ordered delivery. Only coordinator writes.
pub(crate) struct Pool {
    jobs: Vec<std::sync::mpsc::SyncSender<u32>>,
    results: std::sync::mpsc::Receiver<(usize, u32, Option<Computed>)>,
    stop: std::sync::Arc<AtomicBool>,
    handles: Vec<std::thread::JoinHandle<()>>,
    pending: std::collections::BTreeMap<u32, Option<Computed>>,
    idle: Vec<usize>,
    next: Option<u32>,
    inflight: usize,
}
impl Pool {
    pub(crate) fn new(seed: u64, count: usize, rule: Rule, nc: bool) -> io::Result<Self> {
        use std::sync::{mpsc, Arc};
        if !(1..=8).contains(&count) { return Err(io::Error::new(io::ErrorKind::InvalidInput, "Invalid worker count")); }
        let (tx, results) = mpsc::sync_channel(count);
        let mut pool = Self { jobs: Vec::new(), results, stop: Arc::new(AtomicBool::new(false)), handles: Vec::new(), pending: Default::default(), idle: Vec::new(), next: None, inflight: 0 };
        for i in 0..count {
            let (send, recv) = mpsc::sync_channel(1);
            let tx = tx.clone();
            let stop = pool.stop.clone();
            let handle = std::thread::Builder::new().name(format!("caro-selfplay-{i}")).spawn(move || {
                while let Ok(index) = recv.recv() {
                    if stop.load(Ordering::Relaxed) { break; }
                    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| compute(seed,index,rule,nc,&stop))) {
                        Ok(game) => { if tx.send((i,index,game)).is_err() { break; } }
                        Err(_) => { stop.store(true,Ordering::Relaxed); break; }
                    }
                }
            })?;
            pool.jobs.push(send);
            pool.handles.push(handle);
            pool.idle.push(i);
        }
        Ok(pool)
    }
    fn dispatch(&mut self, end: u32) -> io::Result<()> {
        // Bound all unconsumed games, including finished games and jobs in flight.
        while self.pending.len()+self.inflight < self.jobs.len()*2 {
            let Some(index)=self.next.filter(|&n| n<end) else { break; };
            let Some(worker)=self.idle.pop() else { break; };
            self.jobs[worker].send(index).map_err(|_|io::Error::new(io::ErrorKind::BrokenPipe,"Worker unavailable"))?;
            self.next=Some(index+1);
            self.inflight+=1;
        }
        Ok(())
    }
    pub(crate) fn take(&mut self, index:u32, end:u32, cancel:&AtomicBool)->io::Result<Option<Computed>> {
        use std::sync::mpsc::RecvTimeoutError;
        let mut memory = crate::resources::Guard::new();
        if self.next.is_none(){self.next=Some(index);}
        loop {
            memory.check()?;
            if cancel.load(Ordering::Relaxed){self.stop.store(true,Ordering::Relaxed);return Ok(None);}
            if self.stop.load(Ordering::Relaxed){return Err(io::Error::other("Worker stopped unexpectedly"));}
            if let Some(game)=self.pending.remove(&index){self.dispatch(end)?;return Ok(game);}
            self.dispatch(end)?;
            if self.inflight==0{return Err(io::Error::new(io::ErrorKind::InvalidData,"Missing scheduled match"));}
            match self.results.recv_timeout(std::time::Duration::from_millis(50)) {
                Ok((worker,idx,game))=>{
                    if worker>=self.jobs.len() || self.idle.contains(&worker) || idx<index || self.pending.contains_key(&idx){return Err(io::Error::new(io::ErrorKind::InvalidData,"Invalid worker result"));}
                    self.inflight-=1;self.idle.push(worker);self.pending.insert(idx,game);
                }
                Err(RecvTimeoutError::Timeout)=>continue,
                Err(RecvTimeoutError::Disconnected)=>return Err(io::Error::new(io::ErrorKind::BrokenPipe,"Workers disconnected")),
            }
        }
    }
}
impl Drop for Pool {
    fn drop(&mut self) {
        self.stop.store(true,Ordering::Relaxed);
        self.jobs.clear();
        // At most one outstanding result per worker; channel has capacity for all.
        for handle in self.handles.drain(..) { let _ = handle.join(); }
    }
}
#[cfg(test)]
fn wave(seed:u64,first:u32,count:usize,rule:Rule,nc:bool,cancel:&AtomicBool)->io::Result<Vec<Option<Computed>>> {
    { let mut pool=Pool::new(seed,count,rule,nc)?; (first..first+count as u32).map(|i|pool.take(i,first+count as u32,cancel)).collect() }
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
    fn empty_range_rejected() {
        let mut pool = Pool::new(42,2,Rule::Free,false).unwrap();
        assert!(pool.take(0,0,&AtomicBool::new(false)).is_err());
    }
    #[test]
    #[ignore = "expensive full-game search"]
    fn parallel_matches_sequential() {
        let cancel = AtomicBool::new(false);
        let mut pool = Pool::new(42,2,Rule::Free,false).unwrap();
        let a: Vec<_> = (0..5).map(|i|pool.take(i,5,&cancel).unwrap()).collect();
        for (i, game) in a.into_iter().enumerate() {
            let b = compute(42, i as u32, Rule::Free, false, &cancel).unwrap();
            assert_eq!(game.unwrap().moves.iter().map(|m| m.0).collect::<Vec<_>>(), b.moves.iter().map(|m| m.0).collect::<Vec<_>>());
        }
    }
}
