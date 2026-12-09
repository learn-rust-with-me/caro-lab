//! GUI persistence policy; disk formats stay in existing adapters.
use super::{batch_checkpoint, diversity, history_view, preferences, session, storage, Game};
use crate::preferences::Preferences;
use crate::session::Session;
use serde_json::{json, Value};
use std::{
    io,
    time::{Duration, Instant},
};

const SAVE_INTERVAL: Duration = Duration::from_secs(5);

/// Synchronous writer boundary; tests substitute a fault-injecting store.
trait Store {
    fn commit_history(&mut self, record: &Value) -> io::Result<()>;
    fn save_session(&mut self, session: Option<Session>) -> io::Result<()>;
    fn save_preferences(&mut self, prefs: &Preferences) -> io::Result<()>;
}

struct DiskStore;

impl Store for DiskStore {
    fn commit_history(&mut self, record: &Value) -> io::Result<()> {
        storage::commit_history(&batch_checkpoint::root(), record)
    }

    fn save_session(&mut self, session: Option<Session>) -> io::Result<()> {
        session::save(session)
    }

    fn save_preferences(&mut self, prefs: &Preferences) -> io::Result<()> {
        preferences::save(prefs)
    }
}

// Adapter for the future async path; do not spawn it while the synchronous
// runtime still owns desktop writes. T007/T008 perform the actual handoff.
impl caro_storage::snapshot_writer::SnapshotStore<Session, Preferences> for DiskStore {
    fn write_session(&mut self, value: &Option<Session>) -> io::Result<()> {
        Store::save_session(self, value.clone())
    }

    fn write_preferences(&mut self, value: &Preferences) -> io::Result<()> {
        Store::save_preferences(self, value)
    }
}

pub(super) struct PersistenceController {
    pending_history: Option<Value>,
    preferences: Preferences,
    checkpoint: Option<Session>,
    preferences_retry: Instant,
    checkpoint_tick: Instant,
}

impl Default for PersistenceController {
    fn default() -> Self {
        Self {
            pending_history: None,
            preferences: Default::default(),
            checkpoint: None,
            preferences_retry: Instant::now(),
            checkpoint_tick: Instant::now(),
        }
    }
}

impl PersistenceController {
    pub(super) fn has_pending_history(&self) -> bool {
        self.pending_history.is_some()
    }

    #[cfg(test)]
    pub(super) fn with_pending_for_test(record: Value) -> Self {
        Self {
            pending_history: Some(record),
            ..Self::default()
        }
    }

    fn record(&mut self, record: Value, store: &mut impl Store) -> io::Result<()> {
        if self.has_pending_history() {
            return Err(io::Error::other("History write already pending"));
        }
        let result = store.commit_history(&record);
        if result.is_err() {
            self.pending_history = Some(record);
        }
        result
    }

    fn retry_history(&mut self, store: &mut impl Store) -> io::Result<bool> {
        let Some(record) = &self.pending_history else {
            return Ok(false);
        };
        store.commit_history(record)?;
        self.pending_history = None;
        Ok(true)
    }

    fn session_due(&self, current: &Option<Session>, now: Instant) -> bool {
        let structural = match (&self.checkpoint, current) {
            (Some(a), Some(b)) => {
                let mut a = a.clone();
                a.remaining = b.remaining;
                &a != b
            }
            (None, None) => false,
            _ => true,
        };
        structural
            || (current != &self.checkpoint
                && now.duration_since(self.checkpoint_tick) >= SAVE_INTERVAL)
    }

    fn sync_session(
        &mut self,
        current: Option<Session>,
        store: &mut impl Store,
        force: bool,
    ) -> io::Result<()> {
        if current == self.checkpoint || (!force && !self.session_due(&current, Instant::now())) {
            return Ok(());
        }
        let result = store.save_session(current.clone());
        if result.is_ok() {
            self.checkpoint = current;
        }
        if !force {
            self.checkpoint_tick = Instant::now();
        }
        result
    }

    fn sync_preferences(
        &mut self,
        current: Preferences,
        store: &mut impl Store,
        force: bool,
    ) -> io::Result<()> {
        if current == self.preferences || (!force && Instant::now() < self.preferences_retry) {
            return Ok(());
        }
        let result = store.save_preferences(&current);
        if result.is_ok() {
            self.preferences = current;
        } else if !force {
            self.preferences_retry = Instant::now() + SAVE_INTERVAL;
        }
        result
    }

    /// Advance each saved snapshot only on success, in shutdown order.
    fn flush(
        &mut self,
        current: Option<Session>,
        prefs: Preferences,
        store: &mut impl Store,
    ) -> io::Result<()> {
        self.retry_history(store)?;
        self.sync_session(current, store, true)?;
        self.sync_preferences(prefs, store, true)
    }
}

impl Game {
    pub(super) fn restore_persistence(&mut self) -> bool {
        self.persistence.preferences = preferences::load();
        self.watch_delay = self.persistence.preferences.watch_delay;
        self.light = self.persistence.preferences.light;
        self.english = self.persistence.preferences.english;
        self.heat = self.persistence.preferences.heat;
        self.settings_open = self.persistence.preferences.settings_open;
        self.chart_window = self.persistence.preferences.chart_window;
        self.workers = self
            .persistence
            .preferences
            .workers
            .clamp(1, caro_selfplay::worker_limit());
        if let Some(s) = session::load() {
            if s.clone().restore(self) {
                self.persistence.checkpoint = Some(s);
                self.notice = if self.self_play {
                    "Đã khôi phục Bot × Bot; bấm Tiếp tục.".into()
                } else {
                    "Đã khôi phục ván đang chơi.".into()
                };
                return true;
            }
        }
        false
    }

    pub(super) fn save(&mut self, reason: &str) {
        let key = format!(
            "{:?}:{}:{}",
            self.rule,
            self.no_center,
            diversity::canonical(&self.history)
        );
        let duplicate = self.self_play
            && history_view::duplicate(&key).unwrap_or_else(|e| {
                eprintln!("Canonical lookup failed: {e}");
                false
            });
        let v = json!({"schema_version":1,"canonical_key":if self.self_play{Some(key)}else{None},"duplicate":duplicate,"plan":self.plan.as_ref().map(|p|p.metadata()),"date":chrono::Local::now().format("%Y-%m-%d").to_string(),"reason":reason,"opening_phase":self.phase,"winner_actor":if self.winner==0{0}else if self.winner==self.first_color{1}else{2},"colors_assigned":!self.swap||self.phase==4,"opening_player_is_human":self.human_first,"remaining_ms":self.remaining,"swap2":self.swap,"first_color":self.first_color,"time":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs(),"mode":if self.self_play{"BotvBot"}else if self.pvp{"PvP"}else{"PvE"},"match_id":self.match_id,"human_first":self.human()==1,"level":self.level,"rule":self.rule_name(),"no_center":self.no_center,"winner":self.winner,"moves":self.history});
        let result = self.persistence.record(v, &mut DiskStore);
        self.notice = if result.is_ok() {
            "Đã lưu ván đấu.".into()
        } else {
            "Chưa hoàn tất lưu lịch sử; giữ bản ghi để thử lại.".into()
        };
        self.invalidate_history();
    }

    fn current_preferences(&self) -> preferences::Preferences {
        preferences::Preferences {
            light: self.light,
            english: self.english,
            heat: self.heat,
            settings_open: self.settings_open,
            chart_window: self.chart_window,
            workers: self.workers,
            watch_delay: self.watch_delay,
        }
    }

    pub(super) fn retry_pending_history(&mut self) -> bool {
        self.retry_pending_history_with(&mut DiskStore)
    }

    fn retry_pending_history_with(&mut self, store: &mut impl Store) -> bool {
        match self.persistence.retry_history(store) {
            Ok(true) => {
                self.invalidate_history();
                self.notice = "History recovered.".into();
                true
            }
            Ok(false) => true,
            Err(e) => {
                self.notice = format!("History commit pending: {e}");
                false
            }
        }
    }

    pub(super) fn autosave(&mut self) {
        if self.persistence.has_pending_history() {
            return;
        }
        let prefs = self.current_preferences();
        if let Err(e) = self
            .persistence
            .sync_preferences(prefs, &mut DiskStore, false)
        {
            self.notice = format!("Settings save: {e}");
        }
        let current = Session::capture(self);
        if let Err(e) = self
            .persistence
            .sync_session(current, &mut DiskStore, false)
        {
            self.notice = format!("Lỗi lưu ván đang chơi: {e}");
        }
    }

    pub(super) fn flush_shutdown(&mut self) -> io::Result<()> {
        let current = Session::capture(self);
        let prefs = self.current_preferences();
        self.persistence.flush(current, prefs, &mut DiskStore)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeStore {
        calls: Vec<&'static str>,
        fail_on: Option<&'static str>,
        histories: Vec<Value>,
        sessions: Vec<Option<Session>>,
        settings: Vec<Preferences>,
    }

    impl FakeStore {
        fn attempt(&mut self, kind: &'static str) -> io::Result<()> {
            self.calls.push(kind);
            if self.fail_on == Some(kind) {
                Err(io::Error::other("injected write failure"))
            } else {
                Ok(())
            }
        }
    }

    impl Store for FakeStore {
        fn commit_history(&mut self, record: &Value) -> io::Result<()> {
            self.attempt("history")?;
            self.histories.push(record.clone());
            Ok(())
        }

        fn save_session(&mut self, session: Option<Session>) -> io::Result<()> {
            self.attempt("session")?;
            self.sessions.push(session);
            Ok(())
        }

        fn save_preferences(&mut self, prefs: &Preferences) -> io::Result<()> {
            self.attempt("preferences")?;
            self.settings.push(prefs.clone());
            Ok(())
        }
    }

    fn sample_session() -> Session {
        let g = Game {
            history: vec![112],
            limit: 300_000,
            remaining: [299_000, 300_000],
            ..Default::default()
        };
        Session::capture(&g).unwrap()
    }

    fn changed_preferences(state: &PersistenceController) -> Preferences {
        Preferences {
            light: !state.preferences.light,
            ..state.preferences.clone()
        }
    }

    fn deliver(game: &mut Game, message: crate::Msg, store: &mut FakeStore) {
        // Exercise the production update ordering and actual retry policy
        // with deterministic writes; no desktop or disk adapter is needed.
        let _ = game.update_with_persistence(
            message,
            |game| game.retry_pending_history_with(store),
            |_| {},
        );
    }


    #[test]
    fn async_snapshot_scheduler_uses_desktop_types_and_fake_store() {
        use caro_storage::snapshot_writer::{DriveEvent, SnapshotKind, SnapshotScheduler};
        use std::sync::{Arc, Mutex};

        #[derive(Clone)]
        struct SharedStore(Arc<Mutex<FakeStore>>);

        impl caro_storage::snapshot_writer::SnapshotStore<Session, Preferences> for SharedStore {
            fn write_session(&mut self, value: &Option<Session>) -> io::Result<()> {
                self.0.lock().unwrap().save_session(value.clone())
            }

            fn write_preferences(&mut self, value: &Preferences) -> io::Result<()> {
                self.0.lock().unwrap().save_preferences(value)
            }
        }

        let original = sample_session();
        let prefs = Preferences::default();
        let store = SharedStore(Arc::new(Mutex::new(FakeStore::default())));
        let (mut scheduler, worker) = SnapshotScheduler::spawn(
            Some(original.clone()),
            prefs.clone(),
            Duration::ZERO,
            store.clone(),
        )
        .unwrap();
        let mut changed = original;
        changed.remaining[0] -= 1;
        scheduler.offer_session(&Some(changed.clone())).unwrap();
        assert_eq!(scheduler.generation(), 0);
        assert_eq!(scheduler.drive(Duration::ZERO, false), DriveEvent::Idle);
        let desired = Preferences {
            light: !prefs.light,
            ..prefs
        };
        scheduler.offer_preferences(&desired).unwrap();
        assert_eq!(
            scheduler.drive(Duration::ZERO, false),
            DriveEvent::Submitted(SnapshotKind::Preferences)
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match scheduler.drive(Duration::ZERO, false) {
                DriveEvent::Saved(SnapshotKind::Preferences) => break,
                DriveEvent::Pending => {
                    assert!(Instant::now() < deadline);
                    std::thread::yield_now();
                }
                _ => panic!("unexpected preference result"),
            }
        }
        assert_eq!(scheduler.saved_preferences(), &desired);
        let now = Duration::from_secs(5);
        assert_eq!(
            scheduler.drive(now, false),
            DriveEvent::Submitted(SnapshotKind::Session)
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match scheduler.drive(now, false) {
                DriveEvent::Saved(SnapshotKind::Session) => break,
                DriveEvent::Pending => {
                    assert!(Instant::now() < deadline);
                    std::thread::yield_now();
                }
                _ => panic!("unexpected session result"),
            }
        }
        assert_eq!(scheduler.saved_session(), &Some(changed.clone()));
        assert!(scheduler.close_admission());
        worker.join().unwrap();
        let recorded = store.0.lock().unwrap();
        assert_eq!(recorded.calls, ["preferences", "session"]);
        assert_eq!(recorded.sessions, [Some(changed)]);
        assert_eq!(recorded.settings, [desired]);
    }

    #[test]
    fn deferred_bot_survives_failed_retries_and_applies_exactly_once() {
        let mut game = Game {
            human_first: false,
            limit: 0,
            remaining: [0; 2],
            persistence: PersistenceController::with_pending_for_test(
                json!({"match_id":"pending"}),
            ),
            ..Default::default()
        };
        let mut store = FakeStore {
            fail_on: Some("history"),
            ..Default::default()
        };
        let (epoch, _, ticket) = game.tasks.begin_bot();
        drop(ticket);
        deliver(&mut game, crate::Msg::Bot(epoch, Some(112)), &mut store);
        deliver(&mut game, crate::Msg::Bot(epoch, Some(113)), &mut store);
        deliver(&mut game, crate::Msg::New, &mut store);
        assert!(game.persistence.has_pending_history());
        assert!(game.tasks.busy());
        assert!(game.history.is_empty());
        assert!(!game.confirm_new);
        assert!(store.histories.is_empty());
        store.fail_on = None;
        // Completion takes precedence over New, which refers to the old board.
        deliver(&mut game, crate::Msg::New, &mut store);
        assert_eq!(game.history, vec![112]);
        assert_eq!(game.b[112], 1);
        assert!(!game.confirm_new);
        assert!(!game.tasks.busy());
        assert!(!game.persistence.has_pending_history());
        assert_eq!(store.histories, vec![json!({"match_id":"pending"})]);
        deliver(&mut game, crate::Msg::Bot(epoch, Some(113)), &mut store);
        assert_eq!(game.history, vec![112]);
        assert_eq!(game.b[113], 0);
    }

    #[test]
    fn batch_completion_and_stop_bypass_failed_history_and_confirmation() {
        use std::sync::atomic::Ordering;
        let mut game = Game {
            done: true,
            self_play: true,
            headless: true,
            confirm_new: true,
            persistence: PersistenceController::with_pending_for_test(
                json!({"match_id":"pending"}),
            ),
            ..Default::default()
        };
        let mut store = FakeStore {
            fail_on: Some("history"),
            ..Default::default()
        };
        let (request, cancel, ticket) = game.tasks.begin_batch();
        deliver(&mut game, crate::Msg::StopSelf, &mut store);
        assert!(cancel.load(Ordering::Relaxed));
        assert!(game.tasks.batch_running());
        deliver(
            &mut game,
            crate::Msg::BatchDone(request, "Batch stopped".into()),
            &mut store,
        );
        assert!(!game.tasks.batch_running());
        assert!(game.persistence.has_pending_history());
        assert!(game.notice.contains("Batch stopped"));
        assert!(store.calls.is_empty());
        let (next, _, next_ticket) = game.tasks.begin_batch();
        assert_ne!(request, next);
        deliver(
            &mut game,
            crate::Msg::BatchDone(request, "Duplicate".into()),
            &mut store,
        );
        assert!(game.tasks.batch_running());
        assert!(!game.notice.contains("Duplicate"));
        drop((ticket, next_ticket));
    }

    #[test]
    fn close_discards_deferred_move_and_keeps_pending_record() {
        let mut game = Game {
            persistence: PersistenceController::with_pending_for_test(
                json!({"match_id":"pending"}),
            ),
            ..Default::default()
        };
        let mut store = FakeStore {
            fail_on: Some("history"),
            ..Default::default()
        };
        let (epoch, cancel, ticket) = game.tasks.begin_bot();
        deliver(&mut game, crate::Msg::Bot(epoch, Some(112)), &mut store);
        // Keep the real ticket alive to exercise the drain without disk I/O.
        deliver(
            &mut game,
            crate::Msg::CloseRequested(iced::window::Id::unique()),
            &mut store,
        );
        assert!(game.tasks.closing());
        assert!(cancel.load(std::sync::atomic::Ordering::Relaxed));
        assert!(game.tasks.take_deferred_bot().is_none());
        assert!(game.persistence.has_pending_history());
        assert!(game.history.is_empty());
        assert_eq!(game.tasks.work_snapshot().total(), 1);
        drop(ticket);
    }

    #[test]
    fn pending_record_blocks_replacement_and_inner_board_mutations() {
        let record = json!({"match_id":"first"});
        let mut game = Game {
            persistence: PersistenceController::with_pending_for_test(record.clone()),
            ..Default::default()
        };
        let mut store = FakeStore::default();
        assert!(game
            .persistence
            .record(json!({"match_id":"second"}), &mut store)
            .is_err());
        assert!(store.calls.is_empty());
        let match_id = game.match_id.clone();
        let _ = game.update_inner(crate::Msg::New);
        assert_eq!(game.match_id, match_id);
        assert!(game.history.is_empty());
        assert!(game.persistence.retry_history(&mut store).unwrap());
        assert_eq!(store.histories, vec![record]);
    }

    #[test]
    fn failed_record_is_retained_until_successful_retry() {
        let mut state = PersistenceController::default();
        let mut store = FakeStore {
            fail_on: Some("history"),
            ..Default::default()
        };
        let record = json!({"match_id":"sample","moves":[112]});
        assert!(state.record(record.clone(), &mut store).is_err());
        assert!(state.has_pending_history());
        assert!(state.retry_history(&mut store).is_err());
        assert!(state.has_pending_history());
        store.fail_on = None;
        assert!(state.retry_history(&mut store).unwrap());
        assert!(!state.retry_history(&mut store).unwrap());
        assert!(!state.has_pending_history());
        assert_eq!(store.histories, vec![record]);
        assert_eq!(store.calls, vec!["history", "history", "history"]);
    }

    #[test]
    fn clock_only_save_waits_but_structural_changes_do_not() {
        let original = sample_session();
        let state = PersistenceController {
            checkpoint: Some(original.clone()),
            ..Default::default()
        };
        let mut clock = original.clone();
        clock.remaining[0] -= 100;
        let start = state.checkpoint_tick;
        assert!(!state.session_due(&Some(original.clone()), start + SAVE_INTERVAL));
        assert!(!state.session_due(&Some(clock.clone()), start));
        assert!(!state.session_due(&Some(clock.clone()), start + Duration::from_millis(4999)));
        assert!(state.session_due(&Some(clock), start + SAVE_INTERVAL));
        let mut moved = original;
        moved.moves.push(113);
        assert!(state.session_due(&Some(moved), start));
        assert!(state.session_due(&None, start));
    }

    #[test]
    fn failed_structural_save_remains_immediately_eligible() {
        let mut state = PersistenceController::default();
        let current = Some(sample_session());
        let mut store = FakeStore {
            fail_on: Some("session"),
            ..Default::default()
        };
        assert!(state
            .sync_session(current.clone(), &mut store, false)
            .is_err());
        assert!(state.checkpoint.is_none());
        store.fail_on = None;
        state
            .sync_session(current.clone(), &mut store, false)
            .unwrap();
        assert_eq!(state.checkpoint, current);
        state.sync_session(None, &mut store, false).unwrap();
        assert!(state.checkpoint.is_none());
        assert_eq!(store.sessions, vec![current, None]);
    }

    #[test]
    fn preferences_failure_backs_off_and_force_bypasses_timer() {
        let mut state = PersistenceController::default();
        let prefs = changed_preferences(&state);
        let mut store = FakeStore {
            fail_on: Some("preferences"),
            ..Default::default()
        };
        assert!(state
            .sync_preferences(prefs.clone(), &mut store, false)
            .is_err());
        assert_ne!(state.preferences, prefs);
        state.preferences_retry = Instant::now() + SAVE_INTERVAL;
        store.fail_on = None;
        state
            .sync_preferences(prefs.clone(), &mut store, false)
            .unwrap();
        assert_eq!(store.calls, vec!["preferences"]);
        state
            .sync_preferences(prefs.clone(), &mut store, true)
            .unwrap();
        assert_eq!(state.preferences, prefs);
        assert_eq!(store.calls, vec!["preferences", "preferences"]);
    }

    #[test]
    fn history_failure_blocks_all_later_shutdown_writes() {
        let mut state = PersistenceController::with_pending_for_test(json!({"match_id":"x"}));
        let current = Some(sample_session());
        let prefs = changed_preferences(&state);
        let mut store = FakeStore {
            fail_on: Some("history"),
            ..Default::default()
        };
        assert!(state.flush(current, prefs, &mut store).is_err());
        assert_eq!(store.calls, vec!["history"]);
        assert!(state.has_pending_history());
        assert!(state.checkpoint.is_none());
    }

    #[test]
    fn shutdown_retries_only_outstanding_writes_in_order() {
        let record = json!({"match_id":"x"});
        let mut state = PersistenceController::with_pending_for_test(record.clone());
        let current = Some(sample_session());
        let prefs = changed_preferences(&state);
        let mut store = FakeStore {
            fail_on: Some("session"),
            ..Default::default()
        };
        assert!(state
            .flush(current.clone(), prefs.clone(), &mut store)
            .is_err());
        assert!(!state.has_pending_history());
        assert!(state.checkpoint.is_none());
        store.fail_on = Some("preferences");
        assert!(state
            .flush(current.clone(), prefs.clone(), &mut store)
            .is_err());
        assert_eq!(state.checkpoint, current);
        assert_ne!(state.preferences, prefs);
        store.fail_on = None;
        state
            .flush(current.clone(), prefs.clone(), &mut store)
            .unwrap();
        state
            .flush(current.clone(), prefs.clone(), &mut store)
            .unwrap();
        assert_eq!(
            store.calls,
            vec![
                "history",
                "session",
                "session",
                "preferences",
                "preferences"
            ]
        );
        assert_eq!(store.histories, vec![record]);
        assert_eq!(store.sessions, vec![current]);
        assert_eq!(store.settings, vec![prefs]);
    }

    #[test]
    fn forced_flush_saves_clock_change_without_waiting() {
        let original = sample_session();
        let mut state = PersistenceController {
            checkpoint: Some(original.clone()),
            ..Default::default()
        };
        let mut current = original;
        current.remaining[0] -= 100;
        let prefs = state.preferences.clone();
        let mut store = FakeStore::default();
        state
            .flush(Some(current.clone()), prefs, &mut store)
            .unwrap();
        assert_eq!(store.sessions, vec![Some(current)]);
        assert_eq!(store.calls, vec!["session"]);
    }
}
