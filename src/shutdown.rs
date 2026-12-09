//! Track actual asynchronous work, including stale cancelled blocking jobs.
use iced::window;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct Shutdown {
    window: Option<window::Id>,
    active: Arc<AtomicUsize>,
    retry_at: Option<Instant>,
    close_sent: bool,
}

/// Move this ticket into the blocking closure itself, not just its join
/// future. Dropping a join handle does not stop a running blocking worker.
pub(super) struct Ticket(Arc<AtomicUsize>);

impl Drop for Ticket {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

impl Shutdown {
    pub(super) fn ticket(&self) -> Ticket {
        self.active.fetch_add(1, Ordering::AcqRel);
        Ticket(self.active.clone())
    }

    pub(super) fn active(&self) -> usize {
        self.active.load(Ordering::Acquire)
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
        let stale = state.ticket();
        let current = state.ticket();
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
        drop(state.ticket());
        assert_eq!(state.active(), 0);
        let ticket = state.ticket();
        let result = std::thread::spawn(move || {
            let _ticket = ticket;
            panic!("simulated worker failure");
        })
        .join();
        assert!(result.is_err());
        assert_eq!(state.active(), 0);
    }
}
