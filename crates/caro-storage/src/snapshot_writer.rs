//! Bounded, ACK-driven snapshot scheduling for the desktop persistence worker.
//!
//! This module does not start the application writer or handle history yet.
//! Callers must gate structural game mutations BEFORE applying them, drive
//! polling on the GUI thread with a monotonic clock, and join outside update.
use crate::serial_writer::{
    spawn_serial_writer, AdmissionError, WorkerFault, WriterClient, WriterPoll, WriterThread,
};
use serde::Serialize;
use std::{
    io::{self, Write},
    sync::Arc,
    time::Duration,
};

const SESSION_BYTES: usize = 1024 * 1024;
const PREFERENCES_BYTES: usize = 64 * 1024;
// Reserve space for the existing version/generation JSON envelope, including
// the longest u64 generation. Conservative: rejects just below the disk cap.
const ENVELOPE_RESERVE: usize = 128;
const CLOCK_INTERVAL: Duration = Duration::from_secs(5);
const MAX_ATTEMPTS: u8 = 5;

pub trait SnapshotSession: Clone + Eq + Serialize + Send + Sync + 'static {
    /// Compare everything except the clock fields.
    fn same_structure(&self, other: &Self) -> bool;
}

pub trait SnapshotStore<S, P>: Send + 'static {
    fn write_session(&mut self, session: &Option<S>) -> io::Result<()>;
    fn write_preferences(&mut self, preferences: &P) -> io::Result<()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotKind {
    Session,
    Preferences,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotFault {
    Transport(WorkerFault),
    Admission(AdmissionError),
    Protocol,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferError {
    StructuralPending,
    OversizedOrInvalid,
    GenerationExhausted,
    Closed,
    Fault(SnapshotFault),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryInfo {
    pub attempts: u8,
    pub error: io::ErrorKind,
    /// None means blocked until explicit retry.
    pub ready_at: Option<Duration>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriveEvent {
    Idle,
    Pending,
    Submitted(SnapshotKind),
    Saved(SnapshotKind),
    Retry(SnapshotKind, RetryInfo),
    Fault(SnapshotFault),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    kind: SnapshotKind,
    generation: u64,
}

enum Command<S, P> {
    Session {
        generation: u64,
        value: Arc<Option<S>>,
    },
    Preferences(Arc<P>),
}

impl<S, P> Command<S, P> {
    fn stamp(&self) -> Stamp {
        match self {
            Self::Session { generation, .. } => Stamp {
                kind: SnapshotKind::Session,
                generation: *generation,
            },
            Self::Preferences(_) => Stamp {
                kind: SnapshotKind::Preferences,
                generation: 0,
            },
        }
    }
}

struct LimitedCounter(usize);

impl Write for LimitedCounter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self
            .0
            .checked_sub(bytes.len())
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn check_size(value: &impl Serialize, cap: usize) -> Result<(), OfferError> {
    serde_json::to_writer(LimitedCounter(cap - ENVELOPE_RESERVE), value)
        .map_err(|_| OfferError::OversizedOrInvalid)
}

fn transient(kind: io::ErrorKind) -> bool {
    matches!(
        kind,
        io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
    )
}

fn backoff(attempts: u8) -> Duration {
    let shift = u32::from(attempts.saturating_sub(1).min(5));
    Duration::from_millis((250_u64 << shift).min(5000))
}

struct Operation<S, P> {
    command: Arc<Command<S, P>>,
    attempts: u8,
    ready_at: Option<Duration>,
    error: Option<io::ErrorKind>,
}

impl<S, P> Operation<S, P> {
    fn new(command: Command<S, P>, now: Duration) -> Self {
        Self {
            command: Arc::new(command),
            attempts: 0,
            ready_at: Some(now),
            error: None,
        }
    }

    fn retry_info(&self) -> Option<RetryInfo> {
        Some(RetryInfo {
            attempts: self.attempts,
            error: self.error?,
            ready_at: self.ready_at,
        })
    }

    fn fail(&mut self, kind: io::ErrorKind, now: Duration) -> RetryInfo {
        self.error = Some(kind);
        self.ready_at = (transient(kind) && self.attempts < MAX_ATTEMPTS)
            .then(|| now.saturating_add(backoff(self.attempts)));
        RetryInfo {
            attempts: self.attempts,
            error: kind,
            ready_at: self.ready_at,
        }
    }
}

struct Flight<S, P> {
    id: u64,
    operation: Operation<S, P>,
}

struct State<S, P> {
    desired_session: Arc<Option<S>>,
    saved_session: Arc<Option<S>>,
    desired_preferences: Arc<P>,
    saved_preferences: Arc<P>,
    generation: u64,
    saved_generation: u64,
    last_session_ack: Duration,
    session_retry: Option<Operation<S, P>>,
    preferences_retry: Option<Operation<S, P>>,
    flight: Option<Flight<S, P>>,
    fault: Option<SnapshotFault>,
    closed: bool,
}

impl<S: SnapshotSession, P: Clone + Eq + Serialize + Send + Sync + 'static> State<S, P> {
    fn new(session: Option<S>, preferences: P, now: Duration) -> Result<Self, OfferError> {
        check_size(&session, SESSION_BYTES)?;
        check_size(&preferences, PREFERENCES_BYTES)?;
        let session = Arc::new(session);
        let preferences = Arc::new(preferences);
        Ok(Self {
            desired_session: Arc::clone(&session),
            saved_session: session,
            desired_preferences: Arc::clone(&preferences),
            saved_preferences: preferences,
            generation: 0,
            saved_generation: 0,
            last_session_ack: now,
            session_retry: None,
            preferences_retry: None,
            flight: None,
            fault: None,
            closed: false,
        })
    }

    fn admit(&self) -> Result<(), OfferError> {
        if let Some(fault) = self.fault {
            return Err(OfferError::Fault(fault));
        }
        if self.closed {
            return Err(OfferError::Closed);
        }
        Ok(())
    }

    fn structural_pending(&self) -> bool {
        self.generation != self.saved_generation
            || self.session_retry.is_some()
            || self.flight.as_ref().is_some_and(|flight| {
                flight.operation.command.stamp().kind == SnapshotKind::Session
            })
    }

    fn offer_session(&mut self, value: &Option<S>) -> Result<(), OfferError> {
        self.admit()?;
        if self.desired_session.as_ref() == value {
            return Ok(());
        }
        let structural = match (self.desired_session.as_ref(), value) {
            (Some(a), Some(b)) => !a.same_structure(b),
            (None, None) => false,
            _ => true,
        };
        if structural && self.structural_pending() {
            return Err(OfferError::StructuralPending);
        }
        check_size(value, SESSION_BYTES)?;
        if structural {
            self.generation = self
                .generation
                .checked_add(1)
                .ok_or(OfferError::GenerationExhausted)?;
        }
        self.desired_session = Arc::new(value.clone());
        Ok(())
    }

    fn offer_preferences(&mut self, value: &P) -> Result<(), OfferError> {
        self.admit()?;
        if self.desired_preferences.as_ref() != value {
            check_size(value, PREFERENCES_BYTES)?;
            self.desired_preferences = Arc::new(value.clone());
        }
        Ok(())
    }

    fn session_dirty(&self) -> bool {
        self.generation != self.saved_generation || self.desired_session != self.saved_session
    }

    fn session_due(&self, now: Duration, force: bool) -> bool {
        self.session_dirty()
            && (force
                || self.generation != self.saved_generation
                || now.saturating_sub(self.last_session_ack) >= CLOCK_INTERVAL)
    }

    fn slot(&self, kind: SnapshotKind) -> &Option<Operation<S, P>> {
        match kind {
            SnapshotKind::Session => &self.session_retry,
            SnapshotKind::Preferences => &self.preferences_retry,
        }
    }

    fn slot_mut(&mut self, kind: SnapshotKind) -> &mut Option<Operation<S, P>> {
        match kind {
            SnapshotKind::Session => &mut self.session_retry,
            SnapshotKind::Preferences => &mut self.preferences_retry,
        }
    }

    fn take_ready(
        &mut self,
        kind: SnapshotKind,
        now: Duration,
        force: bool,
    ) -> Option<Operation<S, P>> {
        if let Some(retry) = self.slot(kind) {
            if retry.ready_at.is_some_and(|at| now >= at) {
                return self.slot_mut(kind).take();
            }
            return None;
        }
        let command = match kind {
            SnapshotKind::Session if self.session_due(now, force) => Command::Session {
                generation: self.generation,
                value: Arc::clone(&self.desired_session),
            },
            SnapshotKind::Preferences if self.desired_preferences != self.saved_preferences => {
                Command::Preferences(Arc::clone(&self.desired_preferences))
            }
            _ => return None,
        };
        Some(Operation::new(command, now))
    }

    fn next(&mut self, now: Duration, force: bool) -> Option<Operation<S, P>> {
        if self.flight.is_some() || self.fault.is_some() || self.closed {
            return None;
        }
        if force {
            // A final session save must resolve before final preferences.
            if self.session_dirty() || self.session_retry.is_some() {
                return self.take_ready(SnapshotKind::Session, now, true);
            }
            return self.take_ready(SnapshotKind::Preferences, now, true);
        }
        // A blocked preferences operation must not prevent session autosave.
        self.take_ready(SnapshotKind::Preferences, now, false)
            .or_else(|| self.take_ready(SnapshotKind::Session, now, false))
    }

    fn restore(&mut self, operation: Operation<S, P>) {
        *self.slot_mut(operation.command.stamp().kind) = Some(operation);
    }

    fn submitted(&mut self, id: u64, mut operation: Operation<S, P>) {
        operation.attempts += 1;
        self.flight = Some(Flight { id, operation });
    }

    fn fault(&mut self, fault: SnapshotFault) -> DriveEvent {
        self.fault = Some(fault);
        DriveEvent::Fault(fault)
    }

    fn complete(
        &mut self,
        id: u64,
        command: &Arc<Command<S, P>>,
        result: io::Result<Stamp>,
        now: Duration,
    ) -> DriveEvent {
        let Some(flight) = &self.flight else {
            return self.fault(SnapshotFault::Protocol);
        };
        let stamp = flight.operation.command.stamp();
        if flight.id != id
            || !Arc::ptr_eq(command, &flight.operation.command)
            || (stamp.kind == SnapshotKind::Session && stamp.generation != self.generation)
            || result.as_ref().is_ok_and(|ack| *ack != stamp)
        {
            // Unknown outcome; preserve the exact flight and fail closed.
            return self.fault(SnapshotFault::Protocol);
        }
        let mut operation = self.flight.take().expect("matching flight").operation;
        match result {
            Ok(_) => {
                match operation.command.as_ref() {
                    Command::Session { generation, value } => {
                        self.saved_generation = *generation;
                        self.saved_session = Arc::clone(value);
                        self.last_session_ack = now;
                    }
                    Command::Preferences(value) => {
                        self.saved_preferences = Arc::clone(value);
                    }
                }
                DriveEvent::Saved(stamp.kind)
            }
            Err(error) => {
                let info = operation.fail(error.kind(), now);
                self.restore(operation);
                DriveEvent::Retry(stamp.kind, info)
            }
        }
    }

    fn retry_explicit(&mut self, kind: SnapshotKind, now: Duration) -> bool {
        if self.admit().is_err() {
            return false;
        }
        let Some(operation) = self.slot_mut(kind).as_mut() else {
            return false;
        };
        if operation.ready_at.is_some() {
            return false;
        }
        operation.attempts = 0;
        operation.ready_at = Some(now);
        true
    }

    fn is_clean(&self) -> bool {
        self.fault.is_none()
            && self.flight.is_none()
            && self.session_retry.is_none()
            && self.preferences_retry.is_none()
            && !self.session_dirty()
            && self.desired_preferences == self.saved_preferences
    }
}

/// A single writer client plus bounded desired/saved/failed snapshots.
/// No GUI blocking wait, implicit retry of unknown outcomes, or raw error text.
pub struct SnapshotScheduler<S, P> {
    state: State<S, P>,
    writer: WriterClient<Command<S, P>, Stamp>,
}

impl<S: SnapshotSession, P: Clone + Eq + Serialize + Send + Sync + 'static> SnapshotScheduler<S, P> {
    /// Initial values are restored, acknowledged snapshots, not new writes.
    pub fn spawn(
        session: Option<S>,
        preferences: P,
        now: Duration,
        mut store: impl SnapshotStore<S, P>,
    ) -> io::Result<(Self, WriterThread)> {
        let state = State::new(session, preferences, now)
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
        let (writer, thread) = spawn_serial_writer(move |command: &Command<S, P>| {
            match command {
                Command::Session { value, .. } => store.write_session(value)?,
                Command::Preferences(value) => store.write_preferences(value)?,
            }
            Ok(command.stamp())
        })?;
        Ok((Self { state, writer }, thread))
    }

    /// Rejection leaves the caller's proposed snapshot and old desired intact.
    pub fn offer_session(&mut self, value: &Option<S>) -> Result<(), OfferError> {
        self.state.offer_session(value)
    }

    pub fn offer_preferences(&mut self, value: &P) -> Result<(), OfferError> {
        self.state.offer_preferences(value)
    }

    pub fn structural_pending(&self) -> bool {
        self.state.structural_pending()
    }

    pub fn generation(&self) -> u64 {
        self.state.generation
    }

    pub fn desired_session(&self) -> &Option<S> {
        &self.state.desired_session
    }

    pub fn saved_session(&self) -> &Option<S> {
        &self.state.saved_session
    }

    pub fn desired_preferences(&self) -> &P {
        &self.state.desired_preferences
    }

    pub fn saved_preferences(&self) -> &P {
        &self.state.saved_preferences
    }

    pub fn retry_info(&self, kind: SnapshotKind) -> Option<RetryInfo> {
        self.state.slot(kind).as_ref()?.retry_info()
    }

    pub fn retry_explicit(&mut self, kind: SnapshotKind, now: Duration) -> bool {
        self.state.retry_explicit(kind, now)
    }

    pub fn is_clean(&self) -> bool {
        self.state.is_clean()
    }

    /// Call only after the final history/session/preferences drain.
    /// The owner must still observe thread exit and join outside GUI update.
    pub fn close_admission(&mut self) -> bool {
        if !self.is_clean() {
            return false;
        }
        self.state.closed = true;
        self.writer.close_admission();
        true
    }

    /// At most one poll and one submit per call. 'force' selects session-first
    /// final ordering; it never bypasses retry deadlines or blocked failures.
    pub fn drive(&mut self, now: Duration, force: bool) -> DriveEvent {
        if let Some(fault) = self.state.fault {
            return DriveEvent::Fault(fault);
        }
        match self.writer.poll() {
            WriterPoll::Failed(fault) => {
                return self.state.fault(SnapshotFault::Transport(fault));
            }
            WriterPoll::Pending => return DriveEvent::Pending,
            WriterPoll::Completed(done) => {
                return self.state.complete(
                    done.id.get(),
                    &done.command,
                    done.result,
                    now,
                );
            }
            WriterPoll::Idle => {}
        }
        if self.state.flight.is_some() {
            return self.state.fault(SnapshotFault::Protocol);
        }
        let Some(operation) = self.state.next(now, force) else {
            return DriveEvent::Idle;
        };
        let kind = operation.command.stamp().kind;
        match self.writer.try_submit(Arc::clone(&operation.command)) {
            Ok(id) => {
                self.state.submitted(id.get(), operation);
                DriveEvent::Submitted(kind)
            }
            Err(rejected) => {
                self.state.restore(operation);
                if rejected.reason == AdmissionError::Full {
                    DriveEvent::Pending
                } else {
                    self.state.fault(SnapshotFault::Admission(rejected.reason))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZERO: Duration = Duration::ZERO;
    const SESSION: SnapshotKind = SnapshotKind::Session;
    const PREFS: SnapshotKind = SnapshotKind::Preferences;

    // The tuple models structural state and a clock, respectively.
    #[derive(Clone, PartialEq, Eq)]
    struct Sample(u8, u64);

    impl Serialize for Sample {
        fn serialize<T: serde::Serializer>(&self, serializer: T) -> Result<T::Ok, T::Error> {
            (self.0, self.1).serialize(serializer)
        }
    }

    impl SnapshotSession for Sample {
        fn same_structure(&self, other: &Self) -> bool {
            self.0 == other.0
        }
    }

    type TestState = State<Sample, String>;
    type TestCommand = Command<Sample, String>;

    fn state() -> TestState {
        TestState::new(Some(Sample(1, 100)), "initial".into(), ZERO).unwrap()
    }

    fn begin(
        s: &mut TestState,
        id: u64,
        now: Duration,
        force: bool,
    ) -> Arc<TestCommand> {
        let operation = s.next(now, force).expect("eligible operation");
        let command = Arc::clone(&operation.command);
        s.submitted(id, operation);
        command
    }

    fn ack(
        s: &mut TestState,
        id: u64,
        command: &Arc<TestCommand>,
        now: Duration,
    ) -> DriveEvent {
        s.complete(id, command, Ok(command.stamp()), now)
    }

    #[test]
    fn normal_preferences_first_and_saved_only_after_ack() {
        let mut s = state();
        s.offer_preferences(&"new".into()).unwrap();
        s.offer_session(&Some(Sample(2, 99))).unwrap();
        let command = begin(&mut s, 1, ZERO, false);
        assert_eq!(command.stamp().kind, PREFS);
        assert_eq!(s.saved_preferences.as_str(), "initial");
        assert!(s.next(ZERO, false).is_none());
        assert_eq!(ack(&mut s, 1, &command, ZERO), DriveEvent::Saved(PREFS));
        assert_eq!(s.saved_preferences.as_str(), "new");
        let command = begin(&mut s, 2, ZERO, false);
        assert_eq!(command.stamp().kind, SESSION);
        assert_eq!(s.saved_generation, 0);
        assert_eq!(ack(&mut s, 2, &command, ZERO), DriveEvent::Saved(SESSION));
        assert!(s.is_clean());
    }

    #[test]
    fn clock_coalescing_keeps_inflight_snapshot_immutable() {
        let mut s = state();
        s.offer_session(&Some(Sample(1, 90))).unwrap();
        assert!(s.next(Duration::from_secs(4), false).is_none());
        let now = Duration::from_secs(5);
        let command = begin(&mut s, 1, now, false);
        s.offer_session(&Some(Sample(1, 80))).unwrap();
        assert_eq!(s.generation, 0);
        assert_eq!(ack(&mut s, 1, &command, now), DriveEvent::Saved(SESSION));
        assert!(s.saved_session.as_ref() == &Some(Sample(1, 90)));
        assert!(s.desired_session.as_ref() == &Some(Sample(1, 80)));
        assert!(s.next(Duration::from_secs(9), false).is_none());
        let next = begin(&mut s, 2, Duration::from_secs(10), false);
        assert!(!Arc::ptr_eq(&next, &command));
    }

    #[test]
    fn tombstone_must_be_acknowledged_before_new_live_session() {
        let mut s = state();
        s.offer_session(&None).unwrap();
        let command = begin(&mut s, 1, ZERO, false);
        assert_eq!(
            s.offer_session(&Some(Sample(2, 100))),
            Err(OfferError::StructuralPending)
        );
        assert_eq!(ack(&mut s, 1, &command, ZERO), DriveEvent::Saved(SESSION));
        assert!(s.saved_session.is_none());
        s.offer_session(&Some(Sample(2, 100))).unwrap();
        assert_eq!(s.generation, 2);
    }

    #[test]
    fn structural_changes_gate_even_during_clock_write() {
        let mut s = state();
        s.offer_session(&Some(Sample(1, 90))).unwrap();
        let command = begin(&mut s, 1, ZERO, true);
        assert_eq!(
            s.offer_session(&Some(Sample(2, 90))),
            Err(OfferError::StructuralPending)
        );
        assert_eq!(ack(&mut s, 1, &command, ZERO), DriveEvent::Saved(SESSION));
        s.offer_session(&Some(Sample(2, 90))).unwrap();
        assert_eq!(s.generation, 1);
    }

    #[test]
    fn generation_exhaustion_keeps_desired_unchanged() {
        let mut s = state();
        s.generation = u64::MAX;
        s.saved_generation = u64::MAX;
        assert_eq!(
            s.offer_session(&None),
            Err(OfferError::GenerationExhausted)
        );
        assert!(s.desired_session.is_some());
        assert!(s.is_clean());
    }

    #[test]
    fn wrong_kind_and_generation_do_not_advance_saved() {
        for stamp in [
            Stamp {
                kind: PREFS,
                generation: 1,
            },
            Stamp {
                kind: SESSION,
                generation: 0,
            },
        ] {
            let mut s = state();
            s.offer_session(&None).unwrap();
            let command = begin(&mut s, 1, ZERO, false);
            assert_eq!(
                s.complete(1, &command, Ok(stamp), ZERO),
                DriveEvent::Fault(SnapshotFault::Protocol)
            );
            assert!(s.saved_session.is_some());
            assert!(s.flight.is_some());
            assert!(s.next(ZERO, false).is_none());
        }
    }

    #[test]
    fn stale_id_and_duplicate_ack_never_release_new_flight() {
        let mut s = state();
        s.offer_preferences(&"one".into()).unwrap();
        let first = begin(&mut s, 1, ZERO, false);
        assert_eq!(ack(&mut s, 1, &first, ZERO), DriveEvent::Saved(PREFS));
        s.offer_preferences(&"two".into()).unwrap();
        let second = begin(&mut s, 2, ZERO, false);
        assert_eq!(
            ack(&mut s, 1, &first, ZERO),
            DriveEvent::Fault(SnapshotFault::Protocol)
        );
        assert!(Arc::ptr_eq(
            &s.flight.as_ref().unwrap().operation.command,
            &second
        ));
        assert_eq!(s.saved_preferences.as_str(), "one");
    }

    #[test]
    fn retry_is_bounded_and_reuses_identical_command() {
        let mut s = state();
        s.offer_session(&None).unwrap();
        let mut now = ZERO;
        let mut original = None;
        for attempt in 1..=MAX_ATTEMPTS {
            let command = begin(&mut s, u64::from(attempt), now, false);
            if let Some(first) = &original {
                assert!(Arc::ptr_eq(first, &command));
            } else {
                original = Some(Arc::clone(&command));
            }
            let result = s.complete(
                u64::from(attempt),
                &command,
                Err(io::ErrorKind::TimedOut.into()),
                now,
            );
            let DriveEvent::Retry(SESSION, info) = result else {
                panic!("expected retry");
            };
            assert_eq!(info.attempts, attempt);
            assert!(s.saved_session.is_some());
            if attempt < MAX_ATTEMPTS {
                let deadline = now + backoff(attempt);
                assert_eq!(info.ready_at, Some(deadline));
                assert!(s.next(deadline - Duration::from_millis(1), false).is_none());
                now = deadline;
            } else {
                assert_eq!(info.ready_at, None);
                assert!(s.next(Duration::MAX, true).is_none());
            }
        }
        assert!(s.retry_explicit(SESSION, now));
        let retry = begin(&mut s, 6, now, false);
        assert!(Arc::ptr_eq(&original.unwrap(), &retry));
        assert_eq!(s.flight.as_ref().unwrap().operation.attempts, 1);
    }

    #[test]
    fn permanent_preferences_failure_does_not_starve_session() {
        let mut s = state();
        s.offer_preferences(&"first".into()).unwrap();
        s.offer_session(&None).unwrap();
        let prefs = begin(&mut s, 1, ZERO, false);
        let result = s.complete(
            1,
            &prefs,
            Err(io::ErrorKind::InvalidData.into()),
            ZERO,
        );
        assert!(matches!(
            result,
            DriveEvent::Retry(PREFS, RetryInfo { ready_at: None, .. })
        ));
        s.offer_preferences(&"second".into()).unwrap();
        let session = begin(&mut s, 2, ZERO, false);
        assert_eq!(session.stamp().kind, SESSION);
        assert_eq!(ack(&mut s, 2, &session, ZERO), DriveEvent::Saved(SESSION));
        assert!(s.retry_explicit(PREFS, ZERO));
        let retry = begin(&mut s, 3, ZERO, false);
        assert!(Arc::ptr_eq(&retry, &prefs));
        assert_eq!(ack(&mut s, 3, &retry, ZERO), DriveEvent::Saved(PREFS));
        assert_eq!(s.saved_preferences.as_str(), "first");
        assert_eq!(s.desired_preferences.as_str(), "second");
    }

    #[test]
    fn force_session_first_does_not_override_backoff() {
        let mut s = state();
        s.offer_preferences(&"new".into()).unwrap();
        s.offer_session(&Some(Sample(1, 90))).unwrap();
        let command = begin(&mut s, 1, ZERO, true);
        assert_eq!(command.stamp().kind, SESSION);
        assert!(matches!(
            s.complete(1, &command, Err(io::ErrorKind::WouldBlock.into()), ZERO),
            DriveEvent::Retry(SESSION, _)
        ));
        assert!(s.next(Duration::from_millis(249), true).is_none());
        let retry = begin(&mut s, 2, Duration::from_millis(250), true);
        assert!(Arc::ptr_eq(&command, &retry));
    }

    #[test]
    fn oversized_snapshot_is_rejected_before_admission() {
        let mut s = state();
        let value = "a".repeat(PREFERENCES_BYTES);
        assert_eq!(
            s.offer_preferences(&value),
            Err(OfferError::OversizedOrInvalid)
        );
        assert!(s.is_clean());
        assert!(check_size(&"a".repeat(SESSION_BYTES), SESSION_BYTES).is_err());
    }

    struct PanicStore;

    impl SnapshotStore<Sample, String> for PanicStore {
        fn write_session(&mut self, _: &Option<Sample>) -> io::Result<()> {
            panic!("injected writer failure");
        }

        fn write_preferences(&mut self, _: &String) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn panic_preserves_unknown_flight_and_disallows_restart() {
        let (mut scheduler, worker) =
            SnapshotScheduler::spawn(Some(Sample(1, 100)), String::new(), ZERO, PanicStore).unwrap();
        scheduler.offer_session(&None).unwrap();
        assert_eq!(scheduler.drive(ZERO, false), DriveEvent::Submitted(SESSION));
        assert!(worker.join().is_err());
        assert_eq!(
            scheduler.drive(ZERO, false),
            DriveEvent::Fault(SnapshotFault::Transport(WorkerFault::Disconnected))
        );
        assert!(scheduler.saved_session().is_some());
        assert!(scheduler.desired_session().is_none());
        assert!(scheduler.state.flight.is_some());
        assert!(!scheduler.retry_explicit(SESSION, ZERO));
        assert!(!scheduler.close_admission());
    }
}
