//! Bounded parallel computation; only the coordinator writes the journal.
use crate::{
    diversity::Plan,
    engine,
    resources::{Admission, CpuThrottle, ThrottleStats, WorkerStats},
    Rule, N,
};
use std::{
    io,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub fn workers() -> usize {
    let available = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let requested = std::env::var("CARO_SELFPLAY_WORKERS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(1);
    requested.clamp(1, available.min(2))
}
pub fn worker_limit() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(2)
}

pub(crate) struct Computed {
    pub moves: Vec<(usize, u64)>,
}

#[cfg(test)]
fn compute(seed: u64, index: u32, rule: Rule, nc: bool, cancel: &AtomicBool) -> Option<Computed> {
    compute_checkpointed(
        seed,
        index,
        rule,
        nc,
        cancel,
        None,
        &ThrottleStats::default(),
    )
    .expect("in-memory compute")
}

fn compute_checkpointed(
    seed: u64,
    index: u32,
    rule: Rule,
    nc: bool,
    cancel: &AtomicBool,
    dir: Option<&std::path::Path>,
    stats: &ThrottleStats,
) -> io::Result<Option<Computed>> {
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let plan = Plan::new(seed, index as u64, rule, nc);
    let (checkpoint, mut moves) = match dir {
        Some(dir) => {
            let (c, m) = crate::worker_checkpoint::Checkpoint::open(dir, seed, index, rule, nc)?;
            (Some(c), m)
        }
        None => (None, Vec::new()),
    };
    let mut board = [0; N * N];
    for (i, &(p, _)) in moves.iter().enumerate() {
        board[p] = (i % 2 + 1) as u8;
    }
    if let Some(&(p, _)) = moves.last() {
        if engine::win(&board, p, ((moves.len() - 1) % 2 + 1) as u8, rule) {
            return Ok(Some(Computed { moves }));
        }
    }
    let mut cpu = CpuThrottle::default();
    while moves.len() < N * N {
        if !cpu.before_search(cancel, stats) {
            return Ok(None);
        }
        let ply = moves.len();
        let side = (ply % 2 + 1) as u8;
        let start = Instant::now();
        let chosen = plan.choose_controlled(
            board,
            side,
            rule,
            nc,
            ply,
            Some(&engine::SearchControl {
                cancel,
                deadline: None,
            }),
        );
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let Some(p) = chosen else {
            if (0..N * N).any(|p| engine::legal_for(&board, p, side, rule, nc)) {
                return Err(io::Error::other(
                    "Worker search returned no move while legal moves remain",
                ));
            }
            break;
        };
        if !engine::legal_for(&board, p, side, rule, nc) {
            return Err(io::Error::other("Worker search returned an illegal move"));
        }
        let elapsed = start.elapsed().as_millis() as u64;
        if let Some(c) = &checkpoint {
            c.append(ply + 1, p, elapsed)?;
        }
        moves.push((p, elapsed));
        board[p] = side;
        if engine::win(&board, p, side, rule) {
            break;
        }
    }
    if cancel.load(Ordering::Relaxed) {
        Ok(None)
    } else {
        Ok(Some(Computed { moves }))
    }
}

/// Fixed threads with adaptive admission and ordered, bounded delivery.
pub(crate) struct Pool {
    jobs: Vec<std::sync::mpsc::SyncSender<u32>>,
    results: std::sync::mpsc::Receiver<(usize, u32, io::Result<Option<Computed>>)>,
    stop: std::sync::Arc<AtomicBool>,
    handles: Vec<std::thread::JoinHandle<()>>,
    pending: std::collections::BTreeMap<u32, io::Result<Option<Computed>>>,
    idle: Vec<usize>,
    next: Option<u32>,
    inflight: usize,
    admission: Admission,
    worker_stats: std::sync::Arc<WorkerStats>,
    next_sample: Instant,
}
impl Pool {
    #[cfg(test)]
    pub(crate) fn new(seed: u64, count: usize, rule: Rule, nc: bool) -> io::Result<Self> {
        Self::new_checkpointed(
            seed,
            count,
            rule,
            nc,
            None,
            Default::default(),
            Default::default(),
        )
    }
    pub(crate) fn new_checkpointed(
        seed: u64,
        count: usize,
        rule: Rule,
        nc: bool,
        dir: Option<std::path::PathBuf>,
        stats: std::sync::Arc<ThrottleStats>,
        worker_stats: std::sync::Arc<WorkerStats>,
    ) -> io::Result<Self> {
        use std::sync::{mpsc, Arc};
        if !(1..=2).contains(&count) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid worker count",
            ));
        }
        worker_stats.reset(count);
        let (tx, results) = mpsc::sync_channel(count);
        let mut pool = Self {
            jobs: Vec::new(),
            results,
            stop: Arc::new(AtomicBool::new(false)),
            handles: Vec::new(),
            pending: Default::default(),
            idle: Vec::new(),
            next: None,
            inflight: 0,
            admission: Admission::new(count),
            worker_stats,
            next_sample: Instant::now(),
        };
        for i in 0..count {
            let (send, recv) = mpsc::sync_channel(1);
            let tx = tx.clone();
            let stop = pool.stop.clone();
            let dir = dir.clone();
            let stats = stats.clone();
            let handle = std::thread::Builder::new()
                .name(format!("caro-selfplay-{i}"))
                .spawn(move || {
                    while let Ok(index) = recv.recv() {
                        if stop.load(Ordering::Relaxed) {
                            break;
                        }
                        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            compute_checkpointed(
                                seed,
                                index,
                                rule,
                                nc,
                                &stop,
                                dir.as_deref(),
                                &stats,
                            )
                        })) {
                            Ok(game) => {
                                if tx.send((i, index, game)).is_err() {
                                    break;
                                }
                            }
                            Err(_) => {
                                stop.store(true, Ordering::Relaxed);
                                break;
                            }
                        }
                    }
                })?;
            pool.jobs.push(send);
            pool.handles.push(handle);
            pool.idle.push(i);
        }
        Ok(pool)
    }
    fn publish(&self) {
        self.worker_stats
            .update(self.admission.target(), self.inflight, self.pending.len());
    }

    fn refresh_admission(&mut self) {
        let now = Instant::now();
        if now >= self.next_sample {
            self.admission.observe(crate::resources::sample());
            self.next_sample = now + Duration::from_millis(500);
            self.publish();
        }
    }

    fn dispatch(&mut self, end: u32) -> io::Result<()> {
        // A reduced target drains existing work, rather than cancelling it.
        while self.inflight < self.admission.target()
            && self.pending.len() + self.inflight < self.jobs.len() * 2
        {
            let Some(index) = self.next.filter(|&n| n < end) else {
                break;
            };
            let Some(worker) = self.idle.pop() else {
                break;
            };
            self.jobs[worker]
                .send(index)
                .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "Worker unavailable"))?;
            self.next = Some(index + 1);
            self.inflight += 1;
        }
        self.publish();
        Ok(())
    }
    pub(crate) fn take(
        &mut self,
        index: u32,
        end: u32,
        cancel: &AtomicBool,
    ) -> io::Result<Option<Computed>> {
        use std::sync::mpsc::RecvTimeoutError;
        let mut memory = crate::resources::Guard::new();
        if self.next.is_none() {
            self.next = Some(index);
        }
        loop {
            memory.check()?;
            if cancel.load(Ordering::Relaxed) {
                self.stop.store(true, Ordering::Relaxed);
                return Ok(None);
            }
            if self.stop.load(Ordering::Relaxed) {
                return Err(io::Error::other("Worker stopped unexpectedly"));
            }
            self.refresh_admission();
            if let Some(game) = self.pending.remove(&index) {
                self.publish();
                if game.is_ok() {
                    self.dispatch(end)?;
                }
                return game;
            }
            self.dispatch(end)?;
            if self.inflight == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Missing scheduled match",
                ));
            }
            match self
                .results
                .recv_timeout(Duration::from_millis(50))
            {
                Ok((worker, idx, game)) => {
                    if worker >= self.jobs.len()
                        || self.idle.contains(&worker)
                        || idx < index
                        || self.pending.contains_key(&idx)
                    {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "Invalid worker result",
                        ));
                    }
                    self.inflight -= 1;
                    self.idle.push(worker);
                    self.pending.insert(idx, game);
                    self.publish();
                }
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(io::Error::new(
                        io::ErrorKind::BrokenPipe,
                        "Workers disconnected",
                    ))
                }
            }
        }
    }
}
impl Drop for Pool {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.jobs.clear();
        // At most one outstanding result per worker; channel has capacity for all.
        for handle in self.handles.drain(..) {
            let _ = handle.join();
        }
        self.worker_stats.finish();
    }
}
#[cfg(test)]
fn wave(
    seed: u64,
    first: u32,
    count: usize,
    rule: Rule,
    nc: bool,
    cancel: &AtomicBool,
) -> io::Result<Vec<Option<Computed>>> {
    {
        let mut pool = Pool::new(seed, count, rule, nc)?;
        (first..first + count as u32)
            .map(|i| pool.take(i, first + count as u32, cancel))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adaptive_dispatch_drains_without_preempting_and_resumes() {
        use crate::resources::{Memory, MIB};
        use std::sync::{mpsc, Arc};
        let (a_tx, a_rx) = mpsc::sync_channel(1);
        let (b_tx, b_rx) = mpsc::sync_channel(1);
        let (_tx, results) = mpsc::sync_channel(2);
        let stats = Arc::new(WorkerStats::default());
        stats.reset(2);
        let mut pool = Pool {
            jobs: vec![a_tx, b_tx],
            results,
            stop: Arc::new(AtomicBool::new(false)),
            handles: Vec::new(),
            pending: Default::default(),
            idle: vec![0, 1],
            next: Some(0),
            inflight: 0,
            admission: Admission::new(2),
            worker_stats: stats.clone(),
            next_sample: Instant::now(),
        };
        pool.dispatch(5).unwrap();
        assert_eq!(b_rx.try_recv().unwrap(), 0);
        assert!(a_rx.try_recv().is_err());
        for _ in 0..3 {
            pool.admission.observe(Some(Memory {
                rss: 1000 * MIB,
                available: 4096 * MIB,
            }));
        }
        pool.dispatch(5).unwrap();
        assert_eq!(a_rx.try_recv().unwrap(), 1);
        pool.admission.observe(None);
        pool.dispatch(5).unwrap();
        assert_eq!(pool.inflight, 2);
        assert_eq!(stats.snapshot().target, 1);
        assert!(!pool.stop.load(Ordering::Relaxed));
        // Simulate result 1 arriving before result 0.
        pool.inflight -= 1;
        pool.idle.push(0);
        pool.pending.insert(1, Ok(None));
        pool.dispatch(5).unwrap();
        assert_eq!(pool.next, Some(2));
        pool.inflight -= 1;
        pool.idle.push(1);
        pool.pending.insert(0, Ok(None));
        pool.dispatch(5).unwrap();
        assert_eq!(b_rx.try_recv().unwrap(), 2);
        assert_eq!(pool.pending.keys().copied().collect::<Vec<_>>(), vec![0, 1]);
        assert_eq!(stats.snapshot().inflight, 1);
        assert_eq!(stats.snapshot().buffered, 2);
        assert!(pool.pending.len() + pool.inflight <= pool.jobs.len() * 2);
        assert!(!pool.stop.load(Ordering::Relaxed));
        drop(pool);
        assert_eq!(stats.snapshot().inflight, 0);
        assert_eq!(stats.snapshot().buffered, 0);
    }

    #[test]
    fn cancelled_wave_has_no_results() {
        let cancel = AtomicBool::new(true);
        let results = wave(42, 0, 2, Rule::Free, false, &cancel).unwrap();
        assert!(results.iter().all(Option::is_none));
    }
    #[test]
    fn empty_range_rejected() {
        let mut pool = Pool::new(42, 2, Rule::Free, false).unwrap();
        assert!(pool.take(0, 0, &AtomicBool::new(false)).is_err());
    }
    #[test]
    #[ignore = "expensive full-game search"]
    fn parallel_matches_sequential() {
        let cancel = AtomicBool::new(false);
        let mut pool = Pool::new(42, 2, Rule::Free, false).unwrap();
        let a: Vec<_> = (0..5).map(|i| pool.take(i, 5, &cancel).unwrap()).collect();
        for (i, game) in a.into_iter().enumerate() {
            let b = compute(42, i as u32, Rule::Free, false, &cancel).unwrap();
            assert_eq!(
                game.unwrap().moves.iter().map(|m| m.0).collect::<Vec<_>>(),
                b.moves.iter().map(|m| m.0).collect::<Vec<_>>()
            );
        }
    }
}

#[cfg(test)]
mod checkpoint_tests {
    use super::*;

    #[test]
    fn completed_checkpoint_is_returned_without_more_search() {
        let dir = std::env::temp_dir().join(crate::id());
        let (c, _) =
            crate::worker_checkpoint::Checkpoint::open(&dir, 42, 0, Rule::Free, false).unwrap();
        let positions = [0, 30, 1, 32, 2, 34, 3, 36, 4];
        for (i, p) in positions.into_iter().enumerate() {
            c.append(i + 1, p, 5).unwrap();
        }
        let stats = ThrottleStats::default();
        let game = compute_checkpointed(
            42,
            0,
            Rule::Free,
            false,
            &AtomicBool::new(false),
            Some(&dir),
            &stats,
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            game.moves.iter().map(|m| m.0).collect::<Vec<_>>(),
            positions
        );
        assert!(compute_checkpointed(
            42,
            0,
            Rule::Free,
            false,
            &AtomicBool::new(true),
            Some(&dir),
            &stats,
        )
        .unwrap()
        .is_none());
        assert_eq!(stats.snapshot(), Default::default());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
