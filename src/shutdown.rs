//! Track actual asynchronous work, including stale cancelled blocking jobs.
use iced::window;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub(super) enum WorkKind {
    Bot,
    Batch,
    Review,
    History,
    Coach,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct WorkSnapshot([usize; 5]);

impl WorkSnapshot {
    pub(super) fn total(self) -> usize {
        self.0.iter().sum()
    }

    pub(super) fn describe(self) -> String {
        let [bot, batch, review, history, coach] = self.0;
        format!("Bot: {bot} | Self-play: {batch} | Review: {review} | History: {history} | Coach: {coach}")
    }
}

#[derive(Default)]
pub(super) struct Shutdown {
    window: Option<window::Id>,
    active: Arc<Mutex<WorkSnapshot>>,
    retry_at: Option<Instant>,
    close_sent: bool,
}

/// Move this ticket into the blocking closure itself, not just its join
/// future. Dropping a join handle does not stop a running blocking worker.
pub(super) struct Ticket {
    active: Arc<Mutex<WorkSnapshot>>,
    kind: WorkKind,
}

impl Drop for Ticket {
    fn drop(&mut self) {
        let mut snapshot = self.active.lock().unwrap_or_else(|e| e.into_inner());
        snapshot.0[self.kind as usize] -= 1;
    }
}

impl Shutdown {
    pub(super) fn ticket(&self, kind: WorkKind) -> Ticket {
        self.active.lock().unwrap_or_else(|e| e.into_inner()).0[kind as usize] += 1;
        Ticket {
            active: self.active.clone(),
            kind,
        }
    }

    pub(super) fn snapshot(&self) -> WorkSnapshot {
        *self.active.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn active(&self) -> usize {
        self.snapshot().total()
    }

    pub(super) fn closing(&self) -> bool {
        self.window.is_some()
    }

    pub(super) fn request(&mut self, id: window::Id) -> bool {
        if self.closing() {
            return false;
        }
        self.window = Some(id);
        true
    }

    pub(super) fn ready(&self, now: Instant) -> Option<window::Id> {
        if self.close_sent || self.active() != 0 || self.retry_at.is_some_and(|at| now < at) {
            return None;
        }
        self.window
    }

    pub(super) fn defer(&mut self, now: Instant) {
        self.retry_at = Some(now + Duration::from_secs(5));
    }

    pub(super) fn mark_closed(&mut self) {
        self.close_sent = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drain_waits_for_all_tickets_including_stale_work() {
        let mut state = Shutdown::default();
        let stale = state.ticket(WorkKind::Bot);
        let current = state.ticket(WorkKind::Batch);
        let now = Instant::now();
        let id = window::Id::unique();
        assert!(state.request(id));
        assert!(!state.request(window::Id::unique()));
        assert_eq!(state.active(), 2);
        assert!(state.ready(now).is_none());
        drop(current);
        assert!(state.ready(now).is_none());
        std::thread::spawn(move || drop(stale)).join().unwrap();
        assert_eq!(state.active(), 0);
        assert_eq!(state.ready(now), Some(id));
        state.mark_closed();
        assert!(state.closing());
        assert!(state.ready(now).is_none());
    }

    #[test]
    fn write_failure_defers_close_and_does_not_forget_request() {
        let mut state = Shutdown::default();
        let id = window::Id::unique();
        let now = Instant::now();
        assert!(state.request(id));
        assert_eq!(state.ready(now), Some(id));
        state.defer(now);
        assert!(state.ready(now + Duration::from_secs(4)).is_none());
        assert_eq!(state.ready(now + Duration::from_secs(5)), Some(id));
    }

    #[test]
    fn pending_or_panicking_worker_releases_ticket() {
        let state = Shutdown::default();
        drop(state.ticket(WorkKind::History));
        assert_eq!(state.active(), 0);
        let ticket = state.ticket(WorkKind::Review);
        let result = std::thread::spawn(move || {
            let _ticket = ticket;
            panic!("simulated worker failure");
        })
        .join();
        assert!(result.is_err());
        assert_eq!(state.active(), 0);
    }

    #[test]
    fn typed_counts_include_every_kind_and_drain_on_drop() {
        let mut state = Shutdown::default();
        let bot = state.ticket(WorkKind::Bot);
        let batch = state.ticket(WorkKind::Batch);
        let review = state.ticket(WorkKind::Review);
        let history = state.ticket(WorkKind::History);
        let coach = state.ticket(WorkKind::Coach);
        let extra_bot = state.ticket(WorkKind::Bot);
        assert_eq!(state.snapshot(), WorkSnapshot([2, 1, 1, 1, 1]));
        let now = Instant::now();
        let id = window::Id::unique();
        assert!(state.request(id));
        drop((bot, batch, review, history, coach));
        assert_eq!(state.snapshot(), WorkSnapshot([1, 0, 0, 0, 0]));
        assert!(state.ready(now).is_none());
        drop(extra_bot);
        assert_eq!(state.snapshot(), WorkSnapshot::default());
        assert_eq!(state.ready(now), Some(id));
    }
}
