mod coach;
use coach::coach;
mod analysis;
mod arena_view;
mod batch_checkpoint;
mod board_view;
mod deep_review;
mod diversity;
mod engine;
mod history_view;
mod live_review;
mod preferences;
mod selfplay;
mod session;
mod storage;
mod ui;
use engine::{Board, Rule, N};
use iced::{
    widget::{button, column, container, row, scrollable, text},
    Alignment, Color, Element, Length, Task, Theme,
};
use serde_json::{json, Value};
#[derive(Debug, Clone)]
enum Msg {
    WatchStart,
    WatchSpeed(u64),
    WatchAuto,
    LiveToggle,
    LiveArrows,
    LiveChart,
    LiveChartSelect,
    LiveRated(live_review::Key, Option<live_review::Rated>),
    HistoryReady(u64, Result<history_view::Snapshot, String>),
    Workers(usize),
    ConfirmNew,
    CancelNew,
    HistoryPage(i32),
    DeepInspect(usize),
    DeepDone(u64, usize, deep_review::Review),
    ReviewSelect(usize),
    ReviewGuess(usize),
    CancelReview,
    Inspect(usize),
    CloseAnalysis,
    InspectPly(usize, usize),
    ThemeToggle,
    Settings,
    Language,
    ChartWindow(usize),
    Page(u8),
    Play(usize),
    Bot(u64, Option<usize>),
    Level(u8),
    Mode(bool),
    First(bool),
    Rule(Rule),
    Center,
    New,
    Undo,
    Hint,
    Coach,
    Advice(u64, String),
    Replay(usize),
    Step(i32),
    Live,
    Tick,
    Time(u64),
    Heat,
    Swap,
    ColorPick(u8),
    AddPair,
    SelfPlay(bool),
    StopSelf,
    PauseSelf,
    BatchCount(u32),
    Batch(u32),
    ResumeBatch,
    DismissNotice,
    BatchDone(u64, String, Option<(Rule, bool)>),
    LearningStart,
    LearningToggle,
    LearningDone(u64, String),
}
struct Game {
    watch_delay: u64,
    watch_auto: bool,
    watch_stopped: bool,
    watch_results: [u64; 3],
    batch_count: u32,
    live_review: live_review::Live,
    pending_history: Option<Value>,
    preferences_retry: std::time::Instant,
    workers: usize,
    confirm_new: bool,
    history_page: usize,
    history_first: Option<i64>,
    history_last: Option<i64>,
    history_len: usize,
    history_dirty: bool,
    history_loading: bool,
    history_revision: u64,
    history_summary: history_view::Summary,
    preferences: preferences::Preferences,
    checkpoint: Option<session::Session>,
    checkpoint_tick: std::time::Instant,
    deep: Option<(usize, deep_review::Review)>,
    review_pending: bool,
    review_epoch: u64,
    review_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    review_selected: usize,
    review_guess: Option<usize>,
    analysis: Option<(usize, analysis::Audit)>,
    light: bool,
    settings_open: bool,
    english: bool,
    chart_window: usize,
    progress: std::sync::Arc<selfplay::Progress>,
    page: u8,
    headless: bool,
    b: Board,
    history: Vec<usize>,
    level: u8,
    pvp: bool,
    human_first: bool,
    rule: Rule,
    no_center: bool,
    busy: bool,
    done: bool,
    winner: u8,
    line: Vec<usize>,
    advice: String,
    coach_pending: bool,
    hint: Option<usize>,
    epoch: u64,
    records: Vec<Value>,
    replay: Option<(usize, usize)>,
    notice: String,
    limit: u64,
    remaining: [u64; 2],
    last_tick: std::time::Instant,
    heat: bool,
    swap: bool,
    phase: u8,
    first_color: u8,
    self_play: bool,
    paused: bool,
    batch_running: bool,
    auto_learning: bool,
    learning_running: bool,
    learning_state: caro_selfplay::learning::State,
    learning_progress: std::sync::Arc<caro_selfplay::learning::Progress>,
    match_id: String,
    plan: Option<diversity::Plan>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
}
fn history_dir() -> std::path::PathBuf {
    batch_checkpoint::root().join("history")
}
fn clock_text(ms: u64) -> String {
    let s = ms.div_ceil(1000);
    format!("{:02}:{:02}", s / 60, s % 60)
}
fn coord(p: usize) -> String {
    format!("{}{}", (b'A' + (p % N) as u8) as char, p / N + 1)
}
fn mark(s: u8) -> &'static str {
    if s == 1 {
        "X"
    } else {
        "O"
    }
}
impl Default for Game {
    fn default() -> Self {
        Self {
            watch_delay: 250,
            watch_auto: false,
            watch_stopped: false,
            watch_results: [0; 3],
            batch_count: 10,
            live_review: live_review::Live::new(),
            pending_history: None,
            preferences_retry: std::time::Instant::now(),
            workers: caro_selfplay::workers(),
            confirm_new: false,
            history_page: 0,
            history_first: None,
            history_last: None,
            history_len: 0,
            history_dirty: true,
            history_loading: false,
            history_revision: 0,
            history_summary: history_view::Summary::default(),
            preferences: Default::default(),
            checkpoint: None,
            checkpoint_tick: std::time::Instant::now(),
            deep: None,
            review_pending: false,
            review_epoch: 0,
            review_cancel: Default::default(),
            review_selected: 0,
            review_guess: None,
            analysis: None,
            light: false,
            settings_open: true,
            english: false,
            chart_window: 16,
            progress: Default::default(),
            page: 0,
            headless: false,
            b: [0; N * N],
            history: vec![],
            level: 2,
            pvp: false,
            human_first: true,
            rule: Rule::Free,
            no_center: false,
            busy: false,
            done: false,
            winner: 0,
            line: vec![],
            advice: "Chọn gợi ý hoặc phân tích ChatGPT.".into(),
            coach_pending: false,
            hint: None,
            epoch: 0,
            records: vec![],
            replay: None,
            notice: String::new(),
            limit: 0,
            remaining: [0; 2],
            last_tick: std::time::Instant::now(),
            heat: false,
            swap: false,
            phase: 0,
            first_color: 1,
            self_play: false,
            paused: false,
            batch_running: false,
            auto_learning: false,
            learning_running: false,
            learning_state: Default::default(),
            learning_progress: Default::default(),
            match_id: selfplay::id(),
            plan: None,
            cancel: Default::default(),
        }
    }
}
fn main() -> iced::Result {
    let arg = std::env::args_os().nth(1);
    if arg.as_deref() == Some(std::ffi::OsStr::new("--version")) {
        println!("caro-lab {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let data_root = batch_checkpoint::root();
    if arg.as_deref() == Some(std::ffi::OsStr::new("--print-data-dir")) {
        println!("{}", data_root.display());
        return Ok(());
    }
    eprintln!("CARO LAB data directory: {}", data_root.display());
    let _project_lock = match storage::lock_project(&data_root) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Cannot open CARO LAB data: {e}. Close another running instance or check permissions.");
            std::process::exit(1)
        }
    };
    if let Err(e) = storage::recover_history(&data_root) {
        eprintln!("Pending history recovery failed: {e}");
        std::process::exit(1)
    };
    let result = iced::application(
        concat!("CARO LAB ", env!("CARGO_PKG_VERSION"), " | Studio"),
        Game::update,
        Game::view,
    )
    .subscription(|_| {
        iced::Subscription::batch([
            iced::time::every(std::time::Duration::from_millis(200)).map(|_| Msg::Tick),
            iced::keyboard::on_key_press(|key, mods| {
                use iced::keyboard::{key::Named, Key};
                match key {
                    Key::Named(Named::Escape) => Some(Msg::Live),
                    Key::Character(c) if mods.control() && c.as_str() == "n" => Some(Msg::New),
                    Key::Character(c) if mods.control() && c.as_str() == "z" => Some(Msg::Undo),
                    _ => None,
                }
            }),
        ])
    })
    .theme(|g| if g.light { Theme::Light } else { ui::theme() })
    .window_size((1440., 900.))
    .run_with(|| {
        let mut g = Game::default();
        g.preferences = preferences::load();
        g.watch_delay = g.preferences.watch_delay;
        g.auto_learning = g.preferences.auto_learning;
        g.light = g.preferences.light;
        g.english = g.preferences.english;
        g.heat = g.preferences.heat;
        g.settings_open = g.preferences.settings_open;
        g.chart_window = g.preferences.chart_window;
        g.workers = g
            .preferences
            .workers
            .clamp(1, caro_selfplay::worker_limit());
        if let Some(s) = session::load() {
            if s.clone().restore(&mut g) {
                g.checkpoint = Some(s);
                g.notice = if g.self_play {
                    "Đã khôi phục Bot × Bot; bấm Tiếp tục.".into()
                } else {
                    "Đã khôi phục ván đang chơi.".into()
                };
                g.refresh_learning();
                let task = g.bot();
                return (g, task);
            }
        }
        g.refresh_learning();
        (g, Task::none())
    });
    // Keep the lock until process exit, including during shutdown of workers.
    if let Err(e) = result {
        eprintln!("Application error: {e}");
        std::process::exit(1)
    }
    std::process::exit(0)
}
impl Game {
    fn install_history_page(&mut self, rows: Vec<(i64, Value)>, target: usize) {
        self.replay = None;
        self.analysis = None;
        self.deep = None;
        self.history_first = rows.first().map(|r| r.0);
        self.history_last = rows.last().map(|r| r.0);
        self.history_len = rows.len();
        self.history_page = target;
        self.records = rows.into_iter().rev().map(|(_, v)| v).collect();
        self.records
            .extend(self.history_summary.chart.iter().map(|(v, _)| v.clone()));
    }
    fn invalidate_history(&mut self) {
        self.history_dirty = true;
        self.history_revision = self.history_revision.wrapping_add(1);
    }
    fn refresh_history(&mut self) -> Task<Msg> {
        if self.history_loading
            || self.batch_running
            || self.review_pending
            || self.pending_history.is_some()
        {
            return Task::none();
        }
        self.history_loading = true;
        let revision = self.history_revision;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(history_view::snapshot)
                    .await
                    .map_err(|e| format!("History worker: {e}"))?
                    .map_err(|e| e.to_string())
            },
            move |result| Msg::HistoryReady(revision, result),
        )
    }
    fn finish_history(&mut self, revision: u64, result: Result<history_view::Snapshot, String>) {
        self.history_loading = false;
        if revision != self.history_revision
            || self.pending_history.is_some()
            || self.review_pending
        {
            self.history_dirty = true;
            return;
        }
        match result {
            Ok(snapshot) => {
                self.history_summary = snapshot.summary;
                self.install_history_page(snapshot.rows, 0);
                self.history_dirty = false;
            }
            Err(e) => {
                self.history_dirty = true;
                self.notice = format!("History catalog: {e}");
            }
        }
    }
    fn change_history_page(&mut self, target: usize) -> std::io::Result<()> {
        if self.history_dirty || self.history_loading {
            return Ok(());
        }
        let rows = if target > self.history_page {
            history_view::page(self.history_last)?
        } else {
            history_view::previous(
                self.history_first
                    .ok_or_else(|| std::io::Error::other("Missing page cursor"))?,
            )?
        };
        self.install_history_page(rows, target);
        Ok(())
    }
    fn turn(&self) -> u8 {
        (self.history.len() % 2 + 1) as u8
    }
    fn human(&self) -> u8 {
        if self.human_first {
            self.first_color
        } else {
            3 - self.first_color
        }
    }
    fn actor(&self) -> u8 {
        if self.swap {
            caro_core::swap2::actor(self.phase, self.turn(), self.first_color)
        } else {
            self.turn()
        }
    }
    fn human_actor(&self) -> u8 {
        if self.human_first {
            1
        } else {
            2
        }
    }
    fn choosing(&self) -> bool {
        self.swap && (self.phase == 1 || self.phase == 3)
    }
    fn is_human_turn(&self) -> bool {
        !self.self_play && (self.pvp || self.actor() == self.human_actor())
    }
    fn pick(&mut self, color: u8) {
        if let Some(first) = caro_core::swap2::choose_color(self.phase, color) {
            self.first_color = first;
            self.phase = 4;
        }
    }
    fn tick(&mut self) {
        let now = std::time::Instant::now();
        let elapsed = now.duration_since(self.last_tick).as_millis() as u64;
        self.last_tick = now;
        if self.done || self.limit == 0 || self.paused || self.batch_running {
            return;
        }
        let i = (self.actor() - 1) as usize;
        self.remaining[i] = self.remaining[i].saturating_sub(elapsed);
        if self.remaining[i] == 0 {
            self.epoch += 1;
            self.busy = false;
            self.done = true;
            self.winner = if i == 0 {
                3 - self.first_color
            } else {
                self.first_color
            };
            self.save("timeout");
        }
    }

    fn rule_name(&self) -> &'static str {
        if self.rule == Rule::Free {
            "Tự do (>=5)"
        } else if self.rule == Rule::Blocked {
            "Chặn hai đầu (đúng 5)"
        } else if self.rule == Rule::Exact {
            "Đúng 5"
        } else {
            "Renju thử nghiệm"
        }
    }
    fn bot(&mut self) -> Task<Msg> {
        if self.busy || self.pvp || self.done || self.paused || self.is_human_turn() {
            return Task::none();
        }
        if self.self_play
            && !self.headless
            && caro_selfplay::resources::sample().is_some_and(|m| m.pressured())
        {
            self.paused = true;
            self.notice = "RAM thấp: Bot × Bot đã tạm dừng; giải phóng RAM rồi tiếp tục.".into();
            return Task::none();
        }
        if self.choosing() {
            let strength = |side| {
                (0..N * N)
                    .filter(|&p| engine::legal_for(&self.b, p, side, self.rule, false))
                    .map(|p| engine::review_attack(&self.b, p, side, self.rule))
                    .max()
                    .unwrap_or(0)
            };
            let color = if strength(1) > strength(2) { 1 } else { 2 };
            self.pick(color);
            return self.bot();
        }
        self.busy = true;
        let (b, s, l, r, nc, e, watch) = (
            self.b,
            self.turn(),
            if self.self_play { 3 } else { self.level },
            self.rule,
            self.no_center,
            self.epoch,
            self.self_play,
        );
        let plan = self.plan.clone();
        let adaptive = l == 3 && !watch && !self.swap;
        let ply = self.history.len();
        let delay = self.watch_delay;
        Task::perform(
            async move {
                if watch {
                    tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
                }
                tokio::task::spawn_blocking(move || {
                    if let Some(plan) = plan {
                        plan.choose(b, s, r, nc, ply)
                    } else if adaptive {
                        let state = caro_selfplay::learning::load(&batch_checkpoint::root(), r, nc);
                        engine::choose_profile(b, s, l, r, nc, state.weights.profile(), 0)
                    } else {
                        engine::choose(b, s, l, r, nc)
                    }
                })
                .await
                .ok()
                .flatten()
            },
            move |p| Msg::Bot(e, p),
        )
    }
    fn reset_board(&mut self) {
        self.confirm_new = false;
        self.paused = false;
        self.watch_stopped = false;
        self.plan = if self.self_play {
            Some(diversity::Plan::new(
                diversity::fresh_seed(),
                0,
                self.rule,
                self.no_center,
            ))
        } else {
            None
        };
        self.match_id = selfplay::id();
        self.epoch += 1;
        self.b = [0; N * N];
        self.history.clear();
        self.busy = false;
        self.done = false;
        self.winner = 0;
        self.line.clear();
        self.hint = None;
        self.replay = None;
        self.advice = "Ván mới.".into();
        self.phase = 0;
        self.first_color = 1;
        self.remaining = [self.limit; 2];
        self.last_tick = std::time::Instant::now();
    }
    fn reset(&mut self) -> Task<Msg> {
        self.reset_board();
        if self.self_play && !self.headless {
            self.paused = true;
            Task::none()
        } else {
            self.bot()
        }
    }
    fn prepare_watch(&mut self) {
        if !self.self_play || self.headless {
            self.watch_results = [0; 3];
        }
        self.page = 0;
        self.headless = false;
        self.self_play = true;
        self.pvp = false;
        self.level = 3;
        self.swap = false;
        self.limit = 0;
        self.reset_board();
        self.paused = true;
        self.watch_auto = false;
        self.notice = "Bot × Bot: chọn Bắt đầu để thi đấu.".into();
    }
    fn place(&mut self, p: usize) {
        let s = self.turn();
        self.b[p] = s;
        self.history.push(p);
        if self.self_play {
            if let Err(e) = selfplay::append(
                "moves",
                &json!({"match_id":self.match_id,"mode":"watch","ply":self.history.len(),"side":s,"pos":p,"coord":coord(p),"plan":self.plan.as_ref().map(|p|p.metadata()),"source":if self.plan.as_ref().is_some_and(|p|self.history.len()<=p.opening.len()){"book"}else{"search"}}),
            ) {
                self.notice = format!("Lỗi ghi lượt: {e}");
            }
        }
        if self.swap {
            self.phase = caro_core::swap2::after_placement(self.phase, self.history.len());
        }
        self.hint = None;
        self.line = engine::winning_line(&self.b, p, s, self.rule);
        if !self.line.is_empty() || self.history.len() == N * N {
            self.done = true;
            self.winner = if self.line.is_empty() { 0 } else { s };
            if self.self_play && !self.headless {
                record_watch_result(&mut self.watch_results, self.winner);
            }
            self.save("board");
        }
    }
    fn save(&mut self, reason: &str) {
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
        let result = storage::commit_history(&batch_checkpoint::root(), &v);
        if result.is_err() {
            self.pending_history = Some(v.clone());
        }
        self.notice = if result.is_ok() {
            "Đã lưu ván đấu.".into()
        } else {
            "Chưa hoàn tất lưu lịch sử; giữ bản ghi để thử lại.".into()
        };
        self.invalidate_history();
    }
    fn start_batch(&mut self, count: u32, resume: bool) -> Task<Msg> {
        self.self_play = true;
        self.headless = true;
        self.page = 1;
        self.pvp = false;
        self.swap = false;
        self.level = 3;
        self.limit = 0;
        self.epoch += 1;
        self.busy = false;
        self.done = true;
        self.batch_running = true;
        self.progress = std::sync::Arc::new(selfplay::Progress::new(count, self.workers));
        let progress = self.progress.clone();
        self.cancel = Default::default();
        let cancel = self.cancel.clone();
        let (e, r, nc, workers) = (self.epoch, self.rule, self.no_center, self.workers);
        self.notice = if resume {
            "Đang khôi phục phiên Self-play...".into()
        } else {
            format!("Đang chạy {count} ván offline...")
        };
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    selfplay::batch(count, r, nc, cancel, progress, resume, workers)
                })
                .await
                .unwrap_or_else(|e| (format!("Worker lỗi: {e}"), None))
            },
            move |(s, scope)| Msg::BatchDone(e, s, scope),
        )
    }
    fn refresh_learning(&mut self) {
        self.learning_state = caro_selfplay::learning::load(
            &batch_checkpoint::root(),
            self.rule,
            self.no_center,
        );
    }
    fn start_learning(&mut self, r: Rule, nc: bool) -> Task<Msg> {
        // Only the idle, headless arena calls this. Reuse the batch guard and
        // stop token so a training cycle cannot overlap a match or batch.
        self.rule = r;
        self.no_center = nc;
        self.batch_running = true;
        self.learning_running = true;
        self.epoch += 1;
        self.cancel = Default::default();
        self.learning_progress = Default::default();
        let cancel = self.cancel.clone();
        let progress = self.learning_progress.clone();
        let epoch = self.epoch;
        self.notice = "Đang kiểm định ứng viên Champion (tối đa 24 ván)...".into();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || selfplay::learn(r, nc, cancel, progress))
                    .await
                    .unwrap_or_else(|e| format!("Worker lỗi: {e}"))
            },
            move |s| Msg::LearningDone(epoch, s),
        )
    }
    fn update(&mut self, m: Msg) -> Task<Msg> {
        // Completion must not be swallowed by confirmation or pending-write guards.
        let m = match m {
            Msg::LiveRated(key, result) => {
                self.live_review.finish(key, result);
                return live_review::schedule(self);
            }
            Msg::HistoryReady(revision, result) => {
                self.finish_history(revision, result);
                return Task::none();
            }
            Msg::Advice(epoch, advice) => {
                self.coach_pending = false;
                if epoch == self.epoch {
                    self.advice = advice;
                }
                return Task::none();
            }
            other => other,
        };
        if let Some(v) = self.pending_history.clone() {
            if let Err(e) = storage::commit_history(&batch_checkpoint::root(), &v) {
                self.notice = format!("History commit pending: {e}");
                return Task::none();
            }
            self.pending_history = None;
            self.invalidate_history();
            self.notice = "History recovered.".into();
        }
        let scope = (self.rule, self.no_center);
        let task = self.update_inner(m);
        if scope != (self.rule, self.no_center) {
            self.refresh_learning();
        }
        if self.pending_history.is_some() {
            return task;
        }
        let prefs = preferences::Preferences {
            light: self.light,
            english: self.english,
            heat: self.heat,
            settings_open: self.settings_open,
            chart_window: self.chart_window,
            workers: self.workers,
            watch_delay: self.watch_delay,
            auto_learning: self.auto_learning,
        };
        if prefs != self.preferences && std::time::Instant::now() >= self.preferences_retry {
            match preferences::save(&prefs) {
                Ok(()) => self.preferences = prefs,
                Err(e) => {
                    self.notice = format!("Settings save: {e}");
                    self.preferences_retry =
                        std::time::Instant::now() + std::time::Duration::from_secs(5);
                }
            }
        }
        let current = session::Session::capture(self);
        let structural = match (&self.checkpoint, &current) {
            (Some(a), Some(b)) => {
                let mut a = a.clone();
                a.remaining = b.remaining;
                &a != b
            }
            (None, None) => false,
            _ => true,
        };
        if structural
            || (current != self.checkpoint && self.checkpoint_tick.elapsed().as_secs() >= 5)
        {
            match session::save(current.clone()) {
                Ok(()) => {
                    self.checkpoint = current;
                    self.checkpoint_tick = std::time::Instant::now();
                }
                Err(e) => {
                    self.notice = format!("Lỗi lưu ván đang chơi: {e}");
                    self.checkpoint_tick = std::time::Instant::now();
                }
            }
        }
        Task::batch([task, live_review::schedule(self)])
    }
    fn update_inner(&mut self, m: Msg) -> Task<Msg> {
        self.tick();
        if self.confirm_new
            && !matches!(
                &m,
                Msg::ConfirmNew | Msg::CancelNew | Msg::Tick | Msg::Bot(..) | Msg::DeepDone(..)
            )
        {
            return Task::none();
        }
        if self.batch_running
            && !matches!(
                &m,
                Msg::DeepDone(..)
                    | Msg::CancelReview
                    | Msg::BatchDone(..)
                    | Msg::LearningDone(..)
                    | Msg::StopSelf
                    | Msg::Tick
                    | Msg::ThemeToggle
                    | Msg::Language
            )
        {
            return Task::none();
        }
        if self.self_play
            && !self.headless
            && self.busy
            && matches!(
                &m,
                Msg::New
                    | Msg::ConfirmNew
                    | Msg::Mode(_)
                    | Msg::First(_)
                    | Msg::Rule(_)
                    | Msg::Center
                    | Msg::SelfPlay(_)
                    | Msg::Batch(_)
                    | Msg::ResumeBatch
            )
        {
            return Task::none();
        }
        match m {
            Msg::DeepInspect(i)
                if i < self.records.len() && !self.history_loading && !self.review_pending =>
            {
                self.review_epoch += 1;
                let e = self.review_epoch;
                self.review_cancel = Default::default();
                let cancel = self.review_cancel.clone();
                let v = self.records[i].clone();
                self.review_pending = true;
                self.deep = None;
                self.page = 3;
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            deep_review::cached_run(&v, &cancel, 250)
                        })
                        .await
                        .unwrap_or_else(|_| deep_review::Review {
                            rows: vec![],
                            warning: "Worker failed".into(),
                        })
                    },
                    move |r| Msg::DeepDone(e, i, r),
                );
            }
            Msg::DeepDone(e, i, r) if e == self.review_epoch => {
                self.review_pending = false;
                self.review_selected = r.rows.iter().position(Option::is_some).unwrap_or(0);
                self.review_guess = None;
                self.deep = Some((i, r));
            }
            Msg::CancelReview => {
                self.review_cancel
                    .store(true, std::sync::atomic::Ordering::Relaxed);
            }
            Msg::ReviewSelect(i) => {
                self.review_selected = i;
                self.review_guess = None;
            }
            Msg::ReviewGuess(p) => self.review_guess = Some(p),
            Msg::Inspect(i) if i < self.records.len() => {
                self.deep = None;
                self.analysis = Some((i, analysis::audit(&self.records[i])));
                self.page = 3;
            }
            Msg::CloseAnalysis => {
                self.analysis = None;
                self.deep = None;
            }
            Msg::InspectPly(i, n)
                if (self.done || self.limit == 0)
                    && i < self.records.len()
                    && n <= self.records[i]["moves"].as_array().map_or(0, |a| a.len()) =>
            {
                self.page = 0;
                self.replay = Some((i, n));
            }
            Msg::LiveToggle => {
                self.live_review.enabled = !self.live_review.enabled;
                self.live_review.error = false;
            }
            Msg::LiveArrows => self.live_review.arrows = !self.live_review.arrows,
            Msg::LiveChart => self.live_review.chart = !self.live_review.chart,
            Msg::LiveChartSelect => {}
            Msg::Workers(n) => self.workers = n.clamp(1, caro_selfplay::worker_limit()),
            Msg::ThemeToggle => self.light = !self.light,
            Msg::Settings => self.settings_open = !self.settings_open,
            Msg::Language => self.english = !self.english,
            Msg::ChartWindow(n) => self.chart_window = n,
            Msg::Page(p) => {
                self.page = p;
                if (p == 2 || p == 3) && self.history_dirty {
                    return self.refresh_history();
                }
            }
            Msg::WatchSpeed(ms) if matches!(ms, 0 | 250 | 750) => self.watch_delay = ms,
            Msg::WatchAuto if self.self_play && !self.headless => {
                self.watch_auto = !self.watch_auto
            }
            Msg::WatchStart if self.self_play && !self.headless && !self.busy => {
                if self.done {
                    self.reset_board();
                }
                self.paused = false;
                self.watch_stopped = false;
                return self.bot();
            }
            Msg::SelfPlay(true) if !self.busy => {
                if self.self_play && !self.headless && !self.done {
                    self.page = 0;
                    self.replay = None;
                } else {
                    self.prepare_watch();
                }
            }
            Msg::SelfPlay(false) if !self.busy => {
                self.page = 1;
                self.headless = true;
                self.self_play = true;
                self.pvp = false;
                self.level = 3;
                self.swap = false;
                self.limit = 0;
                self.watch_auto = false;
                self.paused = false;
                self.epoch += 1;
                self.busy = false;
                self.done = true;
                self.replay = None;
                self.notice = "Chọn số ván chạy không quan sát.".into();
            }
            Msg::PauseSelf if self.self_play && !self.headless && !self.done => {
                self.paused = !self.paused;
                if !self.paused {
                    return self.bot();
                }
            }
            Msg::StopSelf => {
                if self.batch_running {
                    self.cancel
                        .store(true, std::sync::atomic::Ordering::Relaxed);
                    self.notice = "Đang dừng sau nước tính hiện tại...".into();
                } else if self.self_play {
                    self.watch_stopped = true;
                    self.watch_auto = false;
                    self.paused = false;
                    self.done = true;
                    self.notice = "Đã dừng ván; các lượt đã ghi vẫn được giữ.".into();
                }
            }
            Msg::BatchCount(n) if matches!(n, 1 | 10 | 100) => self.batch_count = n,
            Msg::Batch(count)
                if !self.history_loading
                    && !self.review_pending
                    && self.self_play
                    && self.headless
                    && !batch_checkpoint::pending() =>
            {
                return self.start_batch(count, false)
            }
            Msg::ResumeBatch
                if !self.history_loading && !self.review_pending && batch_checkpoint::pending() =>
            {
                return self.start_batch(0, true)
            }
            Msg::BatchDone(e, s, scope) if e == self.epoch => {
                self.batch_running = false;
                self.invalidate_history();
                self.analysis = None;
                self.deep = None;
                self.replay = None;
                self.notice = s;
                if self.auto_learning
                    && !self.cancel.load(std::sync::atomic::Ordering::Relaxed)
                {
                    if let Some((rule, nc)) = scope {
                        return self.start_learning(rule, nc);
                    }
                }
            }
            Msg::LearningToggle => self.auto_learning = !self.auto_learning,
            Msg::LearningStart
                if self.self_play
                    && self.headless
                    && self.done
                    && !self.busy
                    && !self.history_loading
                    && !self.review_pending
                    && !batch_checkpoint::pending() =>
            {
                return self.start_learning(self.rule, self.no_center);
            }
            Msg::LearningDone(e, s) if e == self.epoch && self.learning_running => {
                self.batch_running = false;
                self.learning_running = false;
                self.refresh_learning();
                self.notice = s;
            }
            Msg::HistoryPage(d) if !self.review_pending && !self.history_loading => {
                if self.history_dirty {
                    return self.refresh_history();
                }
                let target = self.history_page.saturating_add_signed(d as isize);
                if target != self.history_page && (target as u64) * 50 < self.history_summary.total
                {
                    if let Err(e) = self.change_history_page(target) {
                        self.notice = format!("History page: {e}");
                    }
                }
            }
            Msg::DismissNotice => self.notice.clear(),
            Msg::Tick => {
                if self.self_play
                    && !self.headless
                    && self.page == 0
                    && self.watch_auto
                    && self.done
                    && !self.watch_stopped
                    && !self.busy
                    && self.replay.is_none()
                {
                    self.reset_board();
                    return self.bot();
                }
            }
            Msg::Time(v) if !self.self_play => {
                self.limit = v;
                return self.reset();
            }
            Msg::Heat => self.heat = !self.heat,
            Msg::Swap if !self.self_play => {
                self.swap = !self.swap;
                if self.swap {
                    self.rule = Rule::Exact;
                    self.no_center = false;
                } else {
                    self.rule = Rule::Free;
                }
                return self.reset();
            }
            Msg::ColorPick(c)
                if (1..=2).contains(&c)
                    && !self.done
                    && self.choosing()
                    && self.is_human_turn() =>
            {
                self.pick(c);
                return self.bot();
            }
            Msg::AddPair if !self.done && self.phase == 1 && self.swap && self.is_human_turn() => {
                self.phase = 2;
                return self.bot();
            }
            Msg::New => {
                if !self.done && !self.history.is_empty() {
                    self.confirm_new = true;
                } else {
                    return self.reset();
                }
            }
            Msg::ConfirmNew => {
                self.confirm_new = false;
                return self.reset();
            }
            Msg::CancelNew => self.confirm_new = false,
            Msg::Mode(v) => {
                self.page = 0;
                self.headless = false;
                self.self_play = false;
                self.pvp = v;
                return self.reset();
            }
            Msg::First(v) => {
                self.human_first = v;
                return self.reset();
            }
            Msg::Rule(v) => {
                self.swap = false;
                self.rule = v;
                if self.self_play && !self.headless {
                    self.prepare_watch();
                } else if !self.headless {
                    return self.reset();
                }
            }
            Msg::Center => {
                self.swap = false;
                self.no_center = !self.no_center;
                if self.self_play && !self.headless {
                    self.prepare_watch();
                } else if !self.headless {
                    return self.reset();
                }
            }
            Msg::Level(v) if !self.self_play => {
                self.level = v;
                return self.reset();
            }
            Msg::Play(p)
                if self.replay.is_none()
                    && !self.busy
                    && !self.done
                    && self.is_human_turn()
                    && !self.choosing()
                    && engine::legal_for(&self.b, p, self.turn(), self.rule, self.no_center) =>
            {
                self.epoch += 1;
                self.place(p);
                return self.bot();
            }
            Msg::Bot(e, p) if e == self.epoch && self.busy => {
                self.busy = false;
                self.epoch += 1;
                if self.done || self.paused {
                    return Task::none();
                }
                if let Some(p) = p.filter(|&p| {
                    engine::legal_for(&self.b, p, self.turn(), self.rule, self.no_center)
                }) {
                    self.place(p);
                    return self.bot();
                } else {
                    self.watch_auto = false;
                    if self.self_play && !self.headless {
                        self.paused = true;
                    }
                    self.notice = "Bot không trả về nước hợp lệ; hãy tạo ván mới.".into()
                }
            }
            Msg::Undo
                if !self.self_play
                    && !self.swap
                    && self.limit == 0
                    && !self.done
                    && self.replay.is_none() =>
            {
                self.epoch += 1;
                self.busy = false;
                let count = if self.pvp || self.turn() != self.human() {
                    1
                } else {
                    2
                };
                for _ in 0..count {
                    if let Some(p) = self.history.pop() {
                        self.b[p] = 0
                    }
                }
                self.hint = None;
                return self.bot();
            }
            Msg::Hint if !self.choosing() && !self.busy && !self.done && self.replay.is_none() => {
                self.hint = engine::choose(self.b, self.turn(), 1, self.rule, self.no_center);
                if let Some(p) = self.hint {
                    self.advice = format!("Gợi ý {}: {}", mark(self.turn()), coord(p))
                }
            }
            Msg::Coach if self.replay.is_none() && !self.coach_pending => {
                let (b, e, s, r, nc) = (
                    self.b,
                    self.epoch,
                    self.turn(),
                    self.rule_name(),
                    self.no_center,
                );
                self.coach_pending = true;
                self.advice = "Đang phân tích...".into();
                return Task::perform(coach(b, s, r, nc), move |a| Msg::Advice(e, a));
            }
            Msg::Replay(i) if (self.done || self.limit == 0) && i < self.records.len() => {
                self.page = 0;
                self.replay = Some((
                    i,
                    self.records[i]["moves"].as_array().map_or(0, |a| a.len()),
                ))
            }
            Msg::Step(d) => {
                if let Some((i, n)) = self.replay {
                    let max = self.records[i]["moves"].as_array().map_or(0, |a| a.len());
                    self.replay = Some((i, (n as i32 + d).clamp(0, max as i32) as usize))
                }
            }
            Msg::Live => self.replay = None,
            _ => {}
        }
        Task::none()
    }
    fn view(&self) -> Element<'_, Msg> {
        iced::widget::responsive(move |size| self.view_sized(size)).into()
    }
    fn view_sized(&self, size: iced::Size) -> Element<'_, Msg> {
        let compact = size.width < 1280.0;
        let nav_width = if compact { 116.0 } else { 148.0 };
        let side_width = if compact { 300.0 } else { 568.0 };
        let cell_size = ((size.width - nav_width - side_width - 184.0) / 15.0)
            .min((size.height - 352.0) / 15.0)
            .clamp(12.0, 55.0);
        use ui::icons::{action, Icon};
        use ui::{active_panel, control, muted, panel};
        let navigation = column![
            row![Icon::Logo.view(), text("CARO LAB").size(20)]
                .spacing(6)
                .align_y(Alignment::Center),
            muted("LAB / STUDIO"),
            action(
                Icon::Grid,
                "Thi đấu",
                "Phòng thi đấu",
                self.page == 0,
                Some(Msg::Page(0))
            ),
            action(
                Icon::Activity,
                "Self-play",
                "Bot tự thi đấu",
                self.page == 1,
                Some(Msg::Page(1))
            ),
            action(
                Icon::Clock,
                "Lịch sử",
                "Ván đã lưu",
                self.page == 2,
                Some(Msg::Page(2))
            ),
            action(
                Icon::Chart,
                "Phân tích",
                "Elo và chiến thuật",
                self.page == 3,
                Some(Msg::Page(3))
            ),
            iced::widget::vertical_space().height(Length::Fill),
            row![
                text("●").color(Color::from_rgb8(34, 197, 94)).size(13),
                muted("ENGINE V14 · OFFLINE")
            ]
            .spacing(5),
            muted("Rust + Iced")
        ]
        .spacing(10)
        .width(nav_width);
        let (mut b, mut moves) = (self.b, self.history.clone());
        if let Some((i, n)) = self.replay {
            b = [0; N * N];
            moves.clear();
            if let Some(a) = self.records[i]["moves"].as_array() {
                for (j, v) in a.iter().take(n).enumerate() {
                    if let Some(p) = v.as_u64().map(|p| p as usize).filter(|&p| p < N * N) {
                        b[p] = (j % 2 + 1) as u8;
                        moves.push(p)
                    }
                }
            }
        }
        let board = board_view::view(self, b, moves.last().copied(), cell_size);
        let show_live =
            self.live_review.enabled && self.replay.is_none() && !self.self_play && !self.headless;
        let mut log = column![].spacing(3).width(Length::Fill);
        if show_live && self.live_review.chart {
            let samples = self
                .live_review
                .rows
                .iter()
                .enumerate()
                .map(|(i, r)| ui::chart::Sample {
                    label: format!("{} {}", i + 1, coord(r.pos)),
                    value: r.score as f64,
                    id: None,
                })
                .collect();
            log = log.push(ui::chart::line(samples, |_| Msg::LiveChartSelect));
        }
        log = log.push(
            row![
                muted("#").width(30),
                muted("Quân").width(38),
                muted("Ô").width(32),
                muted("Đánh giá")
            ]
            .spacing(4),
        );
        let rated_position = if show_live {
            live_review::latest_player_rating(self).map(|r| r.pos)
        } else {
            None
        };
        for (i, p) in moves.iter().enumerate().rev() {
            let rating: Element<'_, Msg> = if show_live {
                if !live_review::visible_ply(self, i) {
                    muted("–").into()
                } else if let Some(r) = self.live_review.rows.get(i) {
                    iced::widget::tooltip(
                        row![
                            r.rating.icon(),
                            text(if self.english {
                                r.rating.label()
                            } else {
                                r.rating.label_vi()
                            })
                            .size(12)
                        ]
                        .spacing(4)
                        .align_y(Alignment::Center),
                        text(format!("{}: {}", r.rating.label(), r.note)).size(12),
                        iced::widget::tooltip::Position::Left,
                    )
                    .into()
                } else {
                    muted("…").into()
                }
            } else if let Some((id, _)) = self.replay {
                if let Some(r) = self
                    .analysis
                    .as_ref()
                    .filter(|(k, _)| *k == id)
                    .and_then(|(_, a)| a.rows.get(i))
                {
                    iced::widget::tooltip(
                        r.rating.icon(),
                        text(r.note.clone()).size(12),
                        iced::widget::tooltip::Position::Left,
                    )
                    .into()
                } else {
                    muted("–").into()
                }
            } else {
                muted("–").into()
            };
            log = log.push(ui::log_row(
                row![
                    muted(format!("{:03}", i + 1)).width(30),
                    text(mark((i % 2 + 1) as u8))
                        .color(if i % 2 == 0 {
                            if self.light {
                                Color::from_rgb8(13, 116, 105)
                            } else {
                                Color::from_rgb8(45, 212, 191)
                            }
                        } else {
                            if self.light {
                                Color::from_rgb8(190, 24, 65)
                            } else {
                                Color::from_rgb8(251, 113, 133)
                            }
                        })
                        .width(38),
                    text(coord(*p)).size(14).width(32),
                    rating
                ]
                .spacing(4)
                .align_y(Alignment::Center),
                rated_position == Some(*p),
            ));
        }

        let mut archive = column![].spacing(4);
        let history_page = self.history_page;
        if self.page == 2 {
            for (i, v) in self.records[..self.history_len].iter().enumerate().rev() {
                archive = archive.push(
                    row![
                        button(
                            text(format!(
                                "{} #{} {} {}",
                                v["date"].as_str().unwrap_or("?"),
                                self.history_summary.total.saturating_sub(
                                    (history_page * 50 + self.history_len - 1 - i) as u64
                                ),
                                v["mode"].as_str().unwrap_or("?"),
                                match v["winner"].as_u64() {
                                    Some(1) => "X thắng",
                                    Some(2) => "O thắng",
                                    _ => "Hòa",
                                }
                            ))
                            .size(12)
                        )
                        .on_press(Msg::Replay(i)),
                        control("Phân tích", false).on_press(Msg::Inspect(i)),
                        control("Deep review", false).on_press_maybe(
                            (!self.history_loading && !self.review_pending)
                                .then_some(Msg::DeepInspect(i))
                        )
                    ]
                    .spacing(8),
                );
            }
        }
        let stats = self.history_summary.stats;
        let status = if self.self_play && !self.headless && self.watch_stopped {
            "Đã dừng Bot × Bot".into()
        } else if self.self_play && self.paused && self.history.is_empty() {
            "Sẵn sàng · Bot × Bot".into()
        } else if self.paused {
            "Đang tạm dừng".into()
        } else if let Some((i, n)) = self.replay {
            format!("Xem lại #{} · nước {}", i + 1, n)
        } else if self.done {
            if self.winner == 0 {
                "Hòa".into()
            } else {
                format!("{} thắng!", mark(self.winner))
            }
        } else if self.busy {
            "Bot đang tính...".into()
        } else {
            format!("Lượt {}", mark(self.turn()))
        };
        let config = column![
            row![Icon::Gamepad.view(), muted("CHẾ ĐỘ THI ĐẤU").size(13)]
                .spacing(6)
                .align_y(Alignment::Center),
            row![
                control("Người – Người", self.pvp && !self.self_play)
                    .on_press_maybe((!self.busy).then_some(Msg::Mode(true))),
                control("Người – Bot", !self.pvp && !self.self_play)
                    .on_press_maybe((!self.busy).then_some(Msg::Mode(false)))
            ]
            .spacing(6),
            control("Bot × Bot · quan sát", self.self_play && !self.headless)
                .width(Length::Fill)
                .on_press_maybe((!self.busy).then_some(Msg::SelfPlay(true))),
            if self.self_play {
                column![
                    muted("BOT X / BOT O · EXPERT LEVEL 3"),
                    muted(format!(
                        "Phiên quan sát: {} ván",
                        self.watch_results.iter().sum::<u64>()
                    )),
                    row![
                        text(format!("X: {}", self.watch_results[1])),
                        text(format!("O: {}", self.watch_results[2])),
                        text(format!("Hòa: {}", self.watch_results[0]))
                    ]
                    .spacing(10),
                    muted("TỐC ĐỘ QUAN SÁT"),
                    row![
                        control("Nhanh", self.watch_delay == 0).on_press(Msg::WatchSpeed(0)),
                        control("Vừa", self.watch_delay == 250).on_press(Msg::WatchSpeed(250)),
                        control("Chậm", self.watch_delay == 750).on_press(Msg::WatchSpeed(750))
                    ]
                    .spacing(4),
                    control(
                        if self.watch_auto {
                            "Tự chạy ván sau: bật"
                        } else {
                            "Tự chạy ván sau: tắt"
                        },
                        self.watch_auto
                    )
                    .on_press(Msg::WatchAuto),
                    control("Self-play không quan sát", false)
                        .on_press_maybe((!self.busy).then_some(Msg::SelfPlay(false)))
                ]
                .spacing(6)
            } else {
                column![
                    row![Icon::User.view(), muted("QUÂN CỦA BẠN").size(13)]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    row![
                        control("X · Đi trước", self.human_first).on_press(Msg::First(true)),
                        control("O · Đi sau", !self.human_first).on_press(Msg::First(false))
                    ]
                    .spacing(6)
                ]
                .spacing(6)
            },
            row![Icon::Layers.view(), muted("LUẬT THI ĐẤU").size(13)]
                .spacing(6)
                .align_y(Alignment::Center),
            row![
                control("Tự do", self.rule == Rule::Free).on_press(Msg::Rule(Rule::Free)),
                control("Chặn hai đầu", self.rule == Rule::Blocked)
                    .on_press(Msg::Rule(Rule::Blocked))
            ]
            .spacing(6),
            row![
                control("Renju beta", self.rule == Rule::Renju).on_press(Msg::Rule(Rule::Renju)),
                control("Swap2", self.swap).on_press_maybe((!self.self_play).then_some(Msg::Swap))
            ]
            .spacing(6),
            control("Cấm trung tâm lượt đầu", self.no_center).on_press(Msg::Center),
            row![Icon::Cpu.view(), muted("ĐỘ KHÓ AI").size(13)]
                .spacing(6)
                .align_y(Alignment::Center),
            row![
                control("Cơ bản", self.level == 1)
                    .on_press_maybe((!self.self_play).then_some(Msg::Level(1))),
                control("Nâng cao", self.level == 2)
                    .on_press_maybe((!self.self_play).then_some(Msg::Level(2))),
                control("Rất khó", self.level == 3).on_press(Msg::Level(3))
            ]
            .spacing(4)
        ]
        .spacing(8);
        let replay_controls = row![
            control("Trước", false).on_press(Msg::Step(-1)),
            control("Sau", false).on_press(Msg::Step(1)),
            control("Live", self.replay.is_none()).on_press(Msg::Live)
        ]
        .spacing(5);
        let mut opening = row![].spacing(5);
        if self.choosing() && self.is_human_turn() {
            opening = opening
                .push(button("Chọn X").on_press(Msg::ColorPick(1)))
                .push(button("Chọn O").on_press(Msg::ColorPick(2)));
            if self.phase == 1 {
                opening = opening.push(button("Thêm O + X").on_press(Msg::AddPair));
            }
        }
        let samples = self
            .history_summary
            .chart
            .iter()
            .enumerate()
            .skip(
                self.history_summary
                    .chart
                    .len()
                    .saturating_sub(self.chart_window),
            )
            .map(|(j, (v, value))| ui::chart::Sample {
                label: format!(
                    "{} | {}",
                    v["match_id"].as_str().unwrap_or("Legacy"),
                    v["date"].as_str().unwrap_or("?")
                ),
                value: *value,
                id: Some(self.history_len + j),
            })
            .collect();
        let bars = ui::chart::line(samples, Msg::Inspect);

        let clocks = row![
            control("Không giờ", self.limit == 0).on_press(Msg::Time(0)),
            control("5 phút", self.limit == 300000)
                .on_press_maybe((!self.self_play).then_some(Msg::Time(300000))),
            control("10 phút", self.limit == 600000)
                .on_press_maybe((!self.self_play).then_some(Msg::Time(600000)))
        ]
        .spacing(6);
        let settings = if self.settings_open {
            column![
                row![Icon::Settings.view(), text("Thiết lập ván đấu").size(20)]
                    .spacing(8)
                    .align_y(Alignment::Center),
                control(
                    if self.settings_open {
                        "Ẩn thiết lập"
                    } else {
                        "Mở thiết lập"
                    },
                    false
                )
                .on_press(Msg::Settings),
                muted("Đổi thiết lập sẽ bắt đầu ván mới"),
                config,
                row![Icon::Clock.view(), muted("THỜI GIAN").size(13)]
                    .spacing(6)
                    .align_y(Alignment::Center),
                clocks,
                opening,
                control("Heatmap", self.heat)
                    .width(Length::Fill)
                    .on_press(Msg::Heat)
            ]
            .spacing(12)
        } else {
            column![control("Mở thiết lập", false).on_press(Msg::Settings)]
        };
        let actions = row![
            action(
                Icon::Plus,
                "Ván mới",
                "Ctrl+N",
                true,
                (!self.headless && (!self.self_play || !self.busy)).then_some(Msg::New)
            ),
            action(
                Icon::Undo,
                "Đi lại",
                "Ctrl+Z",
                false,
                (!self.self_play
                    && !self.swap
                    && self.limit == 0
                    && !self.done
                    && self.replay.is_none())
                .then_some(Msg::Undo)
            ),
            action(
                Icon::Bulb,
                "Gợi ý",
                "Gợi ý từ engine offline",
                false,
                (!self.self_play && !self.busy && !self.done && self.replay.is_none())
                    .then_some(Msg::Hint)
            )
        ]
        .spacing(8)
        .width(Length::Fill);
        let players = row![
            active_panel(
                column![
                    row![
                        text("X").size(24).color(Color::from_rgb8(45, 212, 191)),
                        muted(if !self.done && self.turn() == 1 && self.replay.is_none() {
                            "ĐẾN LƯỢT"
                        } else {
                            "QUÂN X"
                        })
                    ]
                    .spacing(8),
                    text(if self.self_play || self.pvp || self.human() == 1 {
                        if self.self_play {
                            "Bot X · Expert"
                        } else {
                            "Người chơi X"
                        }
                    } else {
                        "Bot X"
                    })
                    .size(20)
                ],
                !self.done && self.turn() == 1 && self.replay.is_none()
            )
            .width(Length::Fill),
            active_panel(
                column![
                    row![
                        text("O").size(24).color(Color::from_rgb8(251, 113, 133)),
                        muted(if !self.done && self.turn() == 2 && self.replay.is_none() {
                            "ĐẾN LƯỢT"
                        } else {
                            "QUÂN O"
                        })
                    ]
                    .spacing(8),
                    text(if self.self_play {
                        "Bot O · Expert"
                    } else if self.pvp || self.human() == 2 {
                        "Người chơi O"
                    } else {
                        "Bot O"
                    })
                    .size(20)
                ],
                !self.done && self.turn() == 2 && self.replay.is_none()
            )
            .width(Length::Fill)
        ]
        .spacing(12);
        if moves.is_empty() {
            log = log
                .push(container(muted("Chưa có nước đi. Hãy đặt quân trên bàn cờ.")).padding(12));
        }
        let tracker = panel(
            column![
                row![Icon::Chart.view(), text("Nhật ký & đánh giá").size(18)]
                    .spacing(8)
                    .align_y(Alignment::Center),
                muted(format!("{} lượt", moves.len())),
                control(
                    if self.self_play {
                        "Live rating: không áp dụng"
                    } else if self.live_review.enabled {
                        "Live: bật"
                    } else {
                        "Live: tắt"
                    },
                    self.live_review.enabled && !self.self_play
                )
                .on_press_maybe((!self.self_play).then_some(Msg::LiveToggle)),
                if show_live {
                    column![
                        active_panel(
                            column![
                                muted(if self.pvp {
                                    "Đánh giá cả hai người chơi"
                                } else {
                                    "Chỉ đánh giá nước đi của bạn"
                                }),
                                live_review::bar(self)
                            ]
                            .spacing(8),
                            true
                        ),
                        row![
                            control("Biểu đồ", self.live_review.chart).on_press(Msg::LiveChart),
                            control("Mũi tên", self.live_review.arrows).on_press(Msg::LiveArrows)
                        ]
                        .spacing(4)
                    ]
                } else {
                    column![]
                },
                scrollable(container(log).padding([0, 2]))
                    .width(Length::Fill)
                    .height(Length::Fill),
                replay_controls
            ]
            .spacing(10),
        )
        .width(if compact { 272 } else { 276 })
        .height(if compact {
            Length::Fixed(430.0)
        } else {
            Length::Fill
        });
        let metrics = row![
            panel(
                column![
                    muted(if self.history_dirty {
                        "ELO (chưa cập nhật)"
                    } else {
                        "ELO LUYỆN TẬP"
                    }),
                    text(format!(
                        "{:.0}",
                        if self.history_dirty && self.history_summary.total == 0 {
                            1200.
                        } else {
                            self.history_summary.elo
                        }
                    ))
                    .size(32),
                    bars
                ]
                .spacing(8)
            )
            .width(Length::Fill),
            panel(
                column![
                    muted("VÁN ĐÃ LƯU"),
                    text(self.history_summary.total.to_string()).size(32),
                    muted(format!("Self-play: {}", self.history_summary.selfplay))
                ]
                .spacing(8)
            )
            .width(Length::Fill)
        ]
        .spacing(12);
        let heading = if self.english {
            match self.page {
                1 => "Self-play Arena",
                2 => "Match history",
                3 => "Analytics & coaching",
                _ => "Match arena",
            }
        } else {
            match self.page {
                1 => "Self-play Arena",
                2 => "Lịch sử thi đấu",
                3 => "Phân tích & huấn luyện",
                _ => "Phòng thi đấu",
            }
        };
        let content: Element<'_, Msg> = if self.confirm_new {
            iced_design_framework::feedback::confirm(
                "Bắt đầu ván mới?",
                "Ván hiện tại sẽ bị thay thế.",
                Msg::ConfirmNew,
                Msg::CancelNew,
            )
        } else {
            match if self.batch_running { 1 } else { self.page } {
                1 => self.selfplay_arena(compact),
                2 => panel(
                    column![
                        text("Kho ván đấu").size(24),
                        muted(if self.history_loading {
                            "Đang cập nhật lịch sử..."
                        } else if self.history_dirty {
                            "Dữ liệu mới: chọn Làm mới để cập nhật"
                        } else {
                            "Chọn một ván để xem lại từng nước đi"
                        }),
                        control("Làm mới", false).on_press_maybe(
                            (!self.history_loading && !self.review_pending).then_some(Msg::Page(2))
                        ),
                        row![
                            control("Trang trước", false).on_press_maybe(
                                (!self.history_loading && history_page > 0)
                                    .then_some(Msg::HistoryPage(-1))
                            ),
                            text(format!(
                                "Trang {} / {}",
                                history_page + 1,
                                self.history_summary.total.saturating_sub(1) / 50 + 1
                            )),
                            control("Trang sau", false).on_press_maybe(
                                (!self.history_loading
                                    && (((history_page + 1) * 50) as u64)
                                        < self.history_summary.total)
                                    .then_some(Msg::HistoryPage(1))
                            )
                        ]
                        .spacing(8),
                        scrollable(archive).height(Length::Fill)
                    ]
                    .spacing(12),
                )
                .width(Length::Fill)
                .into(),
                3 if self.review_pending => panel(
                    column![
                        text("Deep review đang chạy").size(24),
                        muted("Tìm kiếm nền, giới hạn 250 ms mỗi nước"),
                        control("Hủy", false).on_press(Msg::CancelReview)
                    ]
                    .spacing(12),
                )
                .into(),
                3 if self.deep.is_some() => {
                    let (i, r) = self.deep.as_ref().unwrap();
                    deep_review::view(*i, r, self.review_selected, self.review_guess, self.light)
                }
                3 if self.analysis.is_some() => {
                    let (i, a) = self.analysis.as_ref().unwrap();
                    analysis::view(&self.records[*i], a, *i)
                }
                3 => column![
                    metrics,
                    panel(
                        column![
                            text("Thống kê").size(20),
                            row![
                                control("16 ván", self.chart_window == 16)
                                    .on_press(Msg::ChartWindow(16)),
                                control("32 ván", self.chart_window == 32)
                                    .on_press(Msg::ChartWindow(32)),
                                control("64 ván", self.chart_window == 64)
                                    .on_press(Msg::ChartWindow(64))
                            ]
                            .spacing(6),
                            text(format!(
                                "PvP  X {}  /  O {}  /  Hòa {}",
                                stats[0], stats[1], stats[2]
                            )),
                            text(format!(
                                "PvE  Thắng {}  /  Thua {}  /  Hòa {}",
                                stats[3], stats[4], stats[5]
                            ))
                        ]
                        .spacing(12)
                    )
                    .width(Length::Fill),
                    panel(
                        column![
                            text("AI Coach").size(20),
                            control("Phân tích ChatGPT", true).on_press_maybe(
                                (!self.coach_pending && self.replay.is_none())
                                    .then_some(Msg::Coach)
                            ),
                            scrollable(text(&self.advice)).height(180)
                        ]
                        .spacing(12)
                    )
                    .width(Length::Fill)
                ]
                .spacing(14)
                .into(),
                _ => {
                    if self.headless && self.replay.is_none() {
                        panel(
                            column![
                                text("Chế độ không quan sát").size(24),
                                button("Mở Self-play").on_press(Msg::Page(1)),
                                button("Người × Bot").on_press(Msg::Mode(false)),
                                button("Người × Người").on_press(Msg::Mode(true))
                            ]
                            .spacing(12),
                        )
                        .into()
                    } else {
                        row![
                            column![
                                players,
                                actions,
                                row![
                                    text(status).size(17),
                                    iced::widget::horizontal_space(),
                                    text(if self.limit == 0 {
                                        "Không giới hạn".into()
                                    } else {
                                        format!(
                                            "P1 {} / P2 {}",
                                            clock_text(self.remaining[0]),
                                            clock_text(self.remaining[1])
                                        )
                                    })
                                ]
                                .align_y(Alignment::Center),
                                panel(board),
                                if self.self_play {
                                    row![
                                        control(
                                            if self.paused && !self.history.is_empty() {
                                                "Tiếp tục"
                                            } else {
                                                "Bắt đầu"
                                            },
                                            true
                                        )
                                        .on_press_maybe(
                                            (!self.busy && (self.paused || self.done))
                                                .then_some(Msg::WatchStart)
                                        ),
                                        control("Tạm dừng", self.paused).on_press_maybe(
                                            (!self.paused && !self.done).then_some(Msg::PauseSelf)
                                        ),
                                        control("Dừng", false)
                                            .on_press_maybe((!self.done).then_some(Msg::StopSelf))
                                    ]
                                    .spacing(8)
                                } else {
                                    row![]
                                }
                            ]
                            .spacing(12),
                            if compact {
                                Element::from(
                                    scrollable(column![panel(settings), tracker].spacing(12))
                                        .width(if compact { 300 } else { 280 })
                                        .height(Length::Fill),
                                )
                            } else {
                                Element::from(
                                    row![
                                        scrollable(panel(settings).width(Length::Fill))
                                            .width(if compact { 300 } else { 280 })
                                            .height(Length::Fill),
                                        tracker
                                    ]
                                    .spacing(12)
                                    .width(side_width)
                                    .height(Length::Fill),
                                )
                            }
                        ]
                        .spacing(14)
                        .into()
                    }
                }
            }
        };
        container(
            row![
                panel(navigation).height(Length::Fill),
                column![
                    row![
                        match self.page {
                            1 => Icon::Robot,
                            2 => Icon::Clock,
                            3 => Icon::Chart,
                            _ => Icon::Gamepad,
                        }
                        .view(),
                        text(heading).size(28),
                        iced::widget::horizontal_space(),
                        control(if self.light { "Dark" } else { "Light" }, false)
                            .on_press(Msg::ThemeToggle),
                        control(if self.english { "EN" } else { "VI" }, false)
                            .on_press(Msg::Language),
                        muted(self.rule_name())
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    content,
                    muted(&self.notice)
                ]
                .spacing(14)
                .width(Length::Fill)
            ]
            .spacing(14),
        )
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

#[cfg(test)]
mod history_refresh_tests {
    use super::*;
    #[test]
    fn stale_history_result_is_not_installed() {
        let mut game = Game {
            history_loading: true,
            ..Default::default()
        };
        let revision = game.history_revision;
        game.invalidate_history();
        game.finish_history(
            revision,
            Ok(history_view::Snapshot {
                summary: history_view::Summary {
                    total: 42,
                    ..Default::default()
                },
                rows: vec![],
            }),
        );
        assert!(game.history_dirty);
        assert!(!game.history_loading);
        assert_eq!(game.history_summary.total, 0);
    }
    #[test]
    fn failed_refresh_preserves_previous_summary() {
        let mut game = Game::default();
        game.history_summary.total = 9;
        game.history_loading = true;
        game.finish_history(game.history_revision, Err("disk error".into()));
        assert_eq!(game.history_summary.total, 9);
        assert!(game.history_dirty);
        assert!(!game.history_loading);
    }
    #[test]
    fn current_refresh_installs_snapshot() {
        let mut game = Game {
            history_loading: true,
            ..Default::default()
        };
        game.finish_history(
            game.history_revision,
            Ok(history_view::Snapshot {
                summary: history_view::Summary {
                    total: 1,
                    ..Default::default()
                },
                rows: vec![(1, json!({"match_id":"sample"}))],
            }),
        );
        assert!(!game.history_dirty);
        assert!(!game.history_loading);
        assert_eq!(game.history_len, 1);
        assert_eq!(game.records[0]["match_id"], "sample");
    }
}

#[cfg(test)]
mod watch_mode_tests {
    use super::*;
    #[test]
    fn watch_selection_is_idle_expert() {
        let mut g = Game::default();
        g.prepare_watch();
        assert!(g.self_play && !g.headless && g.paused && !g.busy && !g.done);
        assert_eq!(g.level, 3);
        assert_eq!(g.page, 0);
        assert!(!g.is_human_turn());
        assert!(g.history.is_empty());
    }
}

fn record_watch_result(results: &mut [u64; 3], winner: u8) {
    if let Some(n) = results.get_mut(winner as usize) {
        *n = n.saturating_add(1);
    }
}
#[cfg(test)]
mod watch_stats_tests {
    use super::*;
    #[test]
    fn counts_results() {
        let mut r = [0; 3];
        for w in [1, 2, 0, 1, 9] {
            record_watch_result(&mut r, w);
        }
        assert_eq!(r, [1, 2, 1]);
    }
    #[test]
    fn new_watch_board_waits_for_start() {
        let mut g = Game::default();
        g.prepare_watch();
        g.watch_results = [1, 2, 3];
        let _ = g.reset();
        assert!(g.paused && !g.busy);
        assert_eq!(g.watch_results, [1, 2, 3]);
    }
}

#[cfg(test)]
mod coach_request_tests {
    use super::*;

    #[test]
    fn duplicate_requests_are_ignored_and_stale_completion_clears_pending() {
        let mut game = Game::default();
        let epoch = game.epoch;
        let _ = game.update_inner(Msg::Coach);
        assert!(game.coach_pending);

        game.advice = "Request pending".into();
        let _ = game.update_inner(Msg::Coach);
        assert_eq!(game.advice, "Request pending");

        game.epoch += 1;
        game.batch_running = true;
        let _ = game.update(Msg::Advice(epoch, "Old result".into()));
        assert!(!game.coach_pending);
        assert_eq!(game.advice, "Request pending");
    }
}
