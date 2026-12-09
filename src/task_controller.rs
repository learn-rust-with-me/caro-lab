//! Logical request state and the actual lifetime of asynchronous GUI work.
use crate::shutdown::{Shutdown, Ticket, WorkKind, WorkSnapshot};
use iced::window;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Instant;

type Cancel = Arc<AtomicBool>;

#[derive(Default)]
pub(super) struct TaskController {
    shutdown: Shutdown,
    epoch: u64,
    busy: bool,
    bot_cancel: Cancel,
    batch_running: bool,
    batch_cancel: Cancel,
    review_epoch: u64,
    review_pending: bool,
    review_cancel: Cancel,
    coach_sequence: u64,
    coach_request: Option<(u64, u64)>,
}

impl TaskController {
    pub(super) fn busy(&self) -> bool {
        self.busy
    }

    pub(super) fn batch_running(&self) -> bool {
        self.batch_running
    }

    pub(super) fn review_pending(&self) -> bool {
        self.review_pending
    }

    pub(super) fn coach_pending(&self) -> bool {
        self.coach_request.is_some()
    }

    #[cfg(test)]
    pub(super) fn epoch_for_test(&self) -> u64 {
        self.epoch
    }

    #[cfg(test)]
    pub(super) fn coach_request_for_test(&self) -> Option<u64> {
        self.coach_request.map(|(request, _)| request)
    }

    pub(super) fn advance_epoch(&mut self) {
        self.bot_cancel.store(true, Ordering::Relaxed);
        self.busy = false;
        self.epoch = self.epoch.wrapping_add(1);
    }

    pub(super) fn begin_bot(&mut self) -> (u64, Cancel, Ticket) {
        debug_assert!(!self.busy);
        self.busy = true;
        self.bot_cancel = Default::default();
        (
            self.epoch,
            self.bot_cancel.clone(),
            self.shutdown.ticket(WorkKind::Bot),
        )
    }

    pub(super) fn finish_bot(&mut self, epoch: u64) -> bool {
        if !self.busy || epoch != self.epoch {
            return false;
        }
        self.advance_epoch();
        true
    }

    pub(super) fn begin_batch(&mut self) -> (u64, Cancel, Ticket) {
        debug_assert!(!self.batch_running);
        self.advance_epoch();
        self.batch_running = true;
        self.batch_cancel = Default::default();
        (
            self.epoch,
            self.batch_cancel.clone(),
            self.shutdown.ticket(WorkKind::Batch),
        )
    }

    pub(super) fn cancel_batch(&self) {
        self.batch_cancel.store(true, Ordering::Relaxed);
    }

    pub(super) fn finish_batch(&mut self, epoch: u64) -> bool {
        if !self.batch_running || epoch != self.epoch {
            return false;
        }
        self.batch_running = false;
        true
    }

    pub(super) fn begin_review(&mut self) -> (u64, Cancel, Ticket) {
        debug_assert!(!self.review_pending);
        self.review_epoch = self.review_epoch.wrapping_add(1);
        self.review_pending = true;
        self.review_cancel = Default::default();
        (
            self.review_epoch,
            self.review_cancel.clone(),
            self.shutdown.ticket(WorkKind::Review),
        )
    }

    pub(super) fn cancel_review(&self) {
        self.review_cancel.store(true, Ordering::Relaxed);
    }

    pub(super) fn finish_review(&mut self, epoch: u64) -> bool {
        if !self.review_pending || epoch != self.review_epoch {
            return false;
        }
        self.review_pending = false;
        true
    }

    pub(super) fn begin_coach(&mut self) -> (u64, Ticket) {
        debug_assert!(!self.coach_pending());
        self.coach_sequence = self.coach_sequence.wrapping_add(1);
        self.coach_request = Some((self.coach_sequence, self.epoch));
        (self.coach_sequence, self.shutdown.ticket(WorkKind::Coach))
    }

    pub(super) fn finish_coach(&mut self, request: u64) -> bool {
        let Some((pending, epoch)) = self.coach_request else {
            return false;
        };
        if request != pending {
            return false;
        }
        self.coach_request = None;
        epoch == self.epoch
    }

    pub(super) fn history_ticket(&self) -> Ticket {
        self.shutdown.ticket(WorkKind::History)
    }

    pub(super) fn work_snapshot(&self) -> WorkSnapshot {
        self.shutdown.snapshot()
    }

    pub(super) fn cancel_all(&mut self) {
        self.advance_epoch();
        self.cancel_batch();
        self.cancel_review();
    }

    pub(super) fn closing(&self) -> bool {
        self.shutdown.closing()
    }

    pub(super) fn request_close(&mut self, id: window::Id) -> bool {
        self.shutdown.request(id)
    }

    pub(super) fn ready_to_close(&self, now: Instant) -> Option<window::Id> {
        self.shutdown.ready(now)
    }

    pub(super) fn defer_close(&mut self, now: Instant) {
        self.shutdown.defer(now);
    }

    pub(super) fn mark_closed(&mut self) {
        self.shutdown.mark_closed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_bot_result_cannot_complete_replacement() {
        let mut state = TaskController::default();
        let (old, old_cancel, old_ticket) = state.begin_bot();
        state.advance_epoch();
        let (new, new_cancel, new_ticket) = state.begin_bot();
        assert!(old_cancel.load(Ordering::Relaxed));
        assert!(!new_cancel.load(Ordering::Relaxed));
        assert!(!state.finish_bot(old));
        assert!(state.busy());
        assert_eq!(state.work_snapshot().total(), 2);
        assert!(state.finish_bot(new));
        assert!(!state.finish_bot(new));
        assert!(!state.busy());
        drop((old_ticket, new_ticket));
        assert_eq!(state.work_snapshot().total(), 0);
    }

    #[test]
    fn batch_stop_keeps_request_pending_until_matching_completion() {
        let mut state = TaskController::default();
        let (old, cancel, ticket) = state.begin_batch();
        state.cancel_batch();
        assert!(cancel.load(Ordering::Relaxed));
        assert!(state.batch_running());
        assert!(state.finish_batch(old));
        let (new, fresh, new_ticket) = state.begin_batch();
        assert!(!fresh.load(Ordering::Relaxed));
        assert!(!state.finish_batch(old));
        assert!(state.batch_running());
        assert!(state.finish_batch(new));
        assert!(!state.finish_batch(new));
        drop((ticket, new_ticket));
    }

    #[test]
    fn cancelled_review_can_return_partial_result_once() {
        let mut state = TaskController::default();
        let (old, cancel, old_ticket) = state.begin_review();
        state.cancel_review();
        assert!(cancel.load(Ordering::Relaxed));
        assert!(state.review_pending());
        assert!(state.finish_review(old));
        let (new, fresh, new_ticket) = state.begin_review();
        assert!(!fresh.load(Ordering::Relaxed));
        assert!(!state.finish_review(old));
        assert!(state.review_pending());
        assert!(state.finish_review(new));
        assert!(!state.finish_review(new));
        drop((old_ticket, new_ticket));
    }

    #[test]
    fn duplicate_coach_completion_does_not_clear_new_request_at_same_epoch() {
        let mut state = TaskController::default();
        let (old, old_ticket) = state.begin_coach();
        assert!(state.finish_coach(old));
        let (new, new_ticket) = state.begin_coach();
        assert_ne!(old, new);
        assert!(!state.finish_coach(old));
        assert!(state.coach_pending());
        assert!(state.finish_coach(new));
        assert!(!state.coach_pending());
        drop((old_ticket, new_ticket));
    }

    #[test]
    fn matching_coach_completion_after_board_change_releases_without_advice() {
        let mut state = TaskController::default();
        let (request, ticket) = state.begin_coach();
        state.advance_epoch();
        assert!(state.coach_pending());
        assert!(!state.finish_coach(request));
        assert!(!state.coach_pending());
        drop(ticket);
    }
}
