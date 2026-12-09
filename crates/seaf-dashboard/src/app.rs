use crate::{
    design as d,
    evidence::{display, Catalog, Evidence, Kind},
};
use iced::{
    widget::{button, column, container, row, scrollable, text, text_input, Column},
    Element, Length, Task,
};
use serde_json::Value;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Overview,
    Experiments,
    Evolution,
    Specs,
    Code,
    Agents,
    Sandbox,
    Security,
    Review,
    Settings,
}
impl Page {
    const ALL: [Self; 10] = [
        Self::Overview,
        Self::Experiments,
        Self::Evolution,
        Self::Specs,
        Self::Code,
        Self::Agents,
        Self::Sandbox,
        Self::Security,
        Self::Review,
        Self::Settings,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Experiments => "Experiments",
            Self::Evolution => "Evolution history",
            Self::Specs => "Specification",
            Self::Code => "Code review",
            Self::Agents => "AI agents & usage",
            Self::Sandbox => "Sandbox",
            Self::Security => "Security",
            Self::Review => "Review queue",
            Self::Settings => "Settings",
        }
    }
    fn accepts(self, kind: Kind) -> bool {
        match self {
            Self::Overview | Self::Review => true,
            Self::Experiments => matches!(kind, Kind::Registry | Kind::Experiment | Kind::Learning),
            Self::Evolution => matches!(kind, Kind::Registry | Kind::EvolutionSession),
            Self::Specs => matches!(kind, Kind::Specification | Kind::Implementation),
            Self::Code => matches!(kind, Kind::Implementation | Kind::Agent),
            Self::Agents => kind == Kind::Agent,
            Self::Sandbox | Self::Security => kind == Kind::Sandbox,
            Self::Settings => false,
        }
    }
    fn for_kind(kind: Kind) -> Self {
        match kind {
            Kind::Registry | Kind::Experiment | Kind::Learning => Self::Experiments,
            Kind::Agent => Self::Agents,
            Kind::Specification => Self::Specs,
            Kind::Implementation => Self::Code,
            Kind::Sandbox => Self::Sandbox,
            Kind::EvolutionSession => Self::Evolution,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Navigate(Page),
    Path(String),
    Import,
    Loaded(Result<Evidence, String>),
    Select(usize),
    Patch(usize),
    Filter(String),
    Previous,
    Next,
    ToggleTheme,
    Clear,
}

pub struct App {
    catalog: Catalog,
    page: Page,
    selected: Option<usize>,
    patch: usize,
    offset: usize,
    filter: String,
    path: String,
    loading: bool,
    notice: String,
    light: bool,
}
impl Default for App {
    fn default() -> Self {
        Self {
            catalog: Catalog::default(),
            page: Page::Overview,
            selected: None,
            patch: 0,
            offset: 0,
            filter: String::new(),
            path: String::new(),
            loading: false,
            notice: "Import a local SEAF JSON report to begin. No simulated results are loaded."
                .into(),
            light: false,
        }
    }
}

fn field(v: &Value, key: &str) -> String {
    match &v[key] {
        Value::String(s) => display(s, 512, false),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => "Not reported".into(),
        x => display(&x.to_string(), 512, false),
    }
}
fn values(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}
fn score(v: &Value) -> String {
    v.as_f64()
        .map_or_else(|| "Not reported".into(), |x| format!("{:.1}%", 100.0 * x))
}
fn weight(v: &Value) -> String {
    format!(
        "Attack {} / Defense {}",
        field(v, "attack"),
        field(v, "defense")
    )
}
fn line<'a>(label: &'static str, value: impl Into<String>) -> Element<'a, Message> {
    row![
        text(label).size(d::CAPTION).width(Length::Fixed(170.)),
        text(value.into()).size(d::BODY).width(Length::Fill)
    ]
    .spacing(8)
    .into()
}
fn action<'a>(label: impl Into<String>, msg: Option<Message>) -> button::Button<'a, Message> {
    let b = iced_design_framework::control(label.into(), false).height(d::TARGET);
    if let Some(m) = msg {
        b.on_press(m)
    } else {
        b
    }
}
fn note<'a>(s: impl Into<String>) -> Element<'a, Message> {
    text(s.into()).size(d::BODY).into()
}
fn panel<'a>(
    title: impl Into<String>,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    d::panel(title, content).into()
}
fn code_preview(s: &str) -> String {
    let mut output = String::new();
    for (i, l) in s.lines().enumerate() {
        if i == 400 {
            output.push_str("\n[more lines not shown]");
            break;
        }
        use std::fmt::Write as _;
        let _ = writeln!(output, "{:4}  {}", i + 1, display(l, 200, false));
    }
    output
}

impl App {
    pub fn theme(&self) -> iced::Theme {
        d::theme(self.light)
    }
    fn reset_detail(&mut self) {
        self.patch = 0;
        self.offset = 0;
        self.filter.clear();
    }
    fn navigate(&mut self, p: Page) {
        self.page = p;
        if !self
            .selected
            .and_then(|i| self.catalog.items.get(i))
            .is_some_and(|e| p.accepts(e.kind))
        {
            self.selected = self.catalog.items.iter().position(|e| p.accepts(e.kind));
        }
        self.reset_detail();
    }
    pub fn update(&mut self, m: Message) -> Task<Message> {
        match m {
            Message::Navigate(p) => self.navigate(p),
            Message::Path(s) => {
                if s.len() <= 4096 {
                    self.path = s;
                }
            }
            Message::Import => {
                if self.loading || self.path.trim().is_empty() {
                    return Task::none();
                }
                self.loading = true;
                self.notice = "Reading selected file…".into();
                let path = self.path.trim().to_owned();
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || Evidence::load(Path::new(&path)))
                            .await
                            .map_err(|_| "Import worker failed".to_string())?
                    },
                    Message::Loaded,
                );
            }
            Message::Loaded(result) => {
                self.loading = false;
                match result.and_then(|e| self.catalog.add(e)) {
                    Ok(i) => {
                        self.selected = Some(i);
                        self.page = Page::for_kind(self.catalog.items[i].kind);
                        self.reset_detail();
                        self.notice =
                            "Imported. Data is an unverified local report; no permissions granted."
                                .into();
                    }
                    Err(e) => {
                        self.notice = format!(
                            "Import rejected: {e}. Previously imported reports are unchanged."
                        )
                    }
                }
            }
            Message::Select(i) => {
                if self
                    .catalog
                    .items
                    .get(i)
                    .is_some_and(|e| self.page.accepts(e.kind))
                {
                    self.selected = Some(i);
                    self.reset_detail();
                }
            }
            Message::Patch(i) => self.patch = i,
            Message::Filter(s) => {
                if s.len() <= 256 {
                    self.filter = s;
                    self.offset = 0;
                }
            }
            Message::Previous => self.offset = self.offset.saturating_sub(12),
            Message::Next => self.offset = self.offset.saturating_add(12).min(1020),
            Message::ToggleTheme => self.light = !self.light,
            Message::Clear => {
                if !self.loading {
                    self.catalog.clear();
                    self.selected = None;
                    self.reset_detail();
                    self.notice="All imported evidence cleared from this session. Files on disk are unchanged.".into();
                }
            }
        }
        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let mut nav = column![
            text("SEAF Studio").size(24),
            text("v0.9 • Review workspace").size(d::CAPTION)
        ]
        .spacing(8);
        for p in Page::ALL {
            nav = nav.push(
                iced_design_framework::nav(p.label(), self.page == p)
                    .height(d::TARGET)
                    .on_press(Message::Navigate(p)),
            );
        }
        nav = nav.push(text("READ ONLY · LOCAL").size(d::CAPTION));
        let side = container(scrollable(nav))
            .width(d::SIDEBAR)
            .height(Length::Fill)
            .padding(12);
        let top=column![
            row![text(self.page.label()).size(d::TITLE).width(Length::Fill),
                action(if self.light {"Dark theme"} else {"Light theme"},Some(Message::ToggleTheme))].spacing(12),
            text("Evidence file path (UTF-8 JSON; imported locally)").size(d::CAPTION),
            row![text_input("C:\\...\\report.json or /home/.../report.json",&self.path)
                    .on_input(Message::Path).padding(12).size(d::BODY).width(Length::Fill),
                action(if self.loading {"Reading…"} else {"Import JSON"},
                    (!self.loading&&!self.path.trim().is_empty()).then_some(Message::Import)),
                action("Clear imports",(!self.loading&&!self.catalog.items.is_empty()).then_some(Message::Clear))]
                .spacing(8),
            text(&self.notice).size(d::BODY),
            text("Trust boundary: report contents are not authenticated. No AI calls, code execution, approval or deployment from this UI.").size(d::CAPTION)
        ].spacing(8);
        let body = column![
            top,
            scrollable(self.content())
                .height(Length::Fill)
                .width(Length::Fill)
        ]
        .spacing(d::SECTION)
        .padding(d::SECTION)
        .width(Length::Fill)
        .height(Length::Fill);
        row![side, body]
            .height(Length::Fill)
            .width(Length::Fill)
            .into()
    }

    fn report_selector(&self) -> Column<'_, Message> {
        let mut c = column![text("Imported snapshots").size(18)].spacing(6);
        let mut count = 0;
        for (i, e) in self
            .catalog
            .items
            .iter()
            .enumerate()
            .filter(|(_, e)| self.page.accepts(e.kind))
        {
            count += 1;
            c = c.push(
                iced_design_framework::control(
                    format!(
                        "{}  ·  {}  ·  {}",
                        i + 1,
                        e.kind.label(),
                        display(&e.name, 70, false)
                    ),
                    self.selected == Some(i),
                )
                .width(Length::Fill)
                .height(d::TARGET)
                .on_press(Message::Select(i)),
            );
        }
        if count == 0 {
            c = c.push(note(
                "No matching evidence. Import a supported report above.",
            ));
        }
        c
    }

    fn content(&self) -> Element<'_, Message> {
        if self.page == Page::Overview {
            let mut c=column![panel("Workspace status",column![
                line("Imported reports",self.catalog.items.len().to_string()),
                line("Runtime monitoring","Not connected"),
                line("Execution / approval","Disabled"),
                note("Import actual CLI reports. Counts refer only to this in-memory catalog, not the entire system.")
            ].spacing(8))].spacing(d::SECTION);
            c = c.push(panel("Evidence catalog", self.report_selector()));
            if let Some(e) = self.selected.and_then(|i| self.catalog.items.get(i)) {
                c = c.push(panel(
                    "Selected evidence",
                    column![
                        line("Type", e.kind.label()),
                        line("Raw file SHA-256", e.sha256.clone()),
                        action(
                            "Open detail",
                            Some(Message::Navigate(Page::for_kind(e.kind)))
                        )
                    ]
                    .spacing(8),
                ));
            }
            return c.into();
        }
        if self.page == Page::Settings {
            return panel("Local display & safety",column![
                line("Theme",if self.light {"Light"} else {"Dark"}),
                line("Import limit","12 reports · 8 MiB/file · 16 MiB total raw bytes"),
                line("Credentials","Never read"),
                line("Providers","Configure via existing CLI and environment"),
                line("Sandbox","Linux operator CLI; no execution from dashboard"),
                note("No settings are persisted. Clear imports or close the dashboard to drop the in-memory catalog.")
            ].spacing(12));
        }
        let mut c = column![panel("Choose evidence", self.report_selector())].spacing(d::SECTION);
        if let Some(e) = self
            .selected
            .and_then(|i| self.catalog.items.get(i))
            .filter(|e| self.page.accepts(e.kind))
        {
            let mut info = column![
                line("File", display(&e.name, 160, false)),
                line("Raw file SHA-256", e.sha256.clone()),
                line("Trust", "Imported / not independently authenticated")
            ]
            .spacing(6);
            if let Some(hash) = &e.canonical_digest {
                info = info.push(line("Canonical SHA-256", hash.clone()));
            }
            c = c.push(panel(e.kind.label(), info));
            let v = e.value.as_ref();
            c = c.push(match self.page {
                Page::Experiments => self.experiments(e.kind, v),
                Page::Evolution => {
                    if e.kind == Kind::EvolutionSession {
                        self.session(v)
                    } else {
                        self.evolution(v)
                    }
                }
                Page::Specs => self.specs(e),
                Page::Code => self.code(v),
                Page::Agents => self.agents(v),
                Page::Sandbox => self.sandbox(v, false),
                Page::Security => self.sandbox(v, true),
                Page::Review => self.review(e),
                _ => note("Select a report"),
            });
        }
        c.into()
    }

    fn pagination<'a>(&'a self, count: usize) -> Element<'a, Message> {
        row![
            action("Previous", (self.offset > 0).then_some(Message::Previous)),
            text(format!(
                "{}–{} of {}",
                if count == 0 {
                    0
                } else {
                    self.offset.min(count - 1) + 1
                },
                (self.offset + 12).min(count),
                count
            ))
            .size(d::CAPTION)
            .width(Length::Fill),
            action("Next", (self.offset + 12 < count).then_some(Message::Next))
        ]
        .spacing(8)
        .into()
    }

    fn experiments(&self, kind: Kind, v: &Value) -> Element<'_, Message> {
        if kind == Kind::Learning {
            return panel(
                "Learning session · reported",
                column![
                    line("Stop reason", field(v, "stop_reason")),
                    line("Generation", field(v, "generation")),
                    line("Completed experiments", field(v, "completed_experiments")),
                    line(
                        "Worst-case games charged",
                        format!(
                            "{} / {}",
                            field(v, "charged_worst_case_games"),
                            field(v, "max_games")
                        )
                    ),
                    line("Candidate seed", field(v, "candidate_seed_for_review"))
                ]
                .spacing(8),
            );
        }
        if kind == Kind::Experiment {
            return panel("Champion / Challenger · reported", experiment_detail(v));
        }
        let q = self.filter.to_lowercase();
        let runs: Vec<_> = values(&v["runs"])
            .iter()
            .filter(|r| {
                q.is_empty()
                    || format!("{} {}", field(r, "seed"), field(r, "status"))
                        .to_lowercase()
                        .contains(&q)
            })
            .collect();
        let mut c = column![
            line("Experimental champion", weight(&v["experimental_champion"])),
            line("Generation", field(v, "generation")),
            line("Runs in snapshot", values(&v["runs"]).len().to_string()),
            text_input("Filter by seed or status", &self.filter)
                .on_input(Message::Filter)
                .padding(12),
            self.pagination(runs.len())
        ]
        .spacing(8);
        for r in runs.into_iter().skip(self.offset).take(12) {
            let report = &r["report"];
            c = c.push(d::panel(
                format!("Seed {} · {}", field(r, "seed"), field(r, "status")),
                column![
                    line("Generation", field(r, "generation")),
                    line("Decision", field(report, "decision")),
                    line("Holdout score", score(&report["holdout"]["score"])),
                    line("Stale", field(r, "stale"))
                ]
                .spacing(4),
            ));
        }
        panel("Registry · reported history", c)
    }

    fn evolution(&self, v: &Value) -> Element<'_, Message> {
        let approvals = values(&v["approvals"]);
        let mut c = column![
            line("Current generation", field(v, "generation")),
            line("Experimental profile", weight(&v["experimental_champion"])),
            self.pagination(approvals.len())
        ]
        .spacing(8);
        for a in approvals.iter().skip(self.offset).take(12) {
            c = c.push(d::panel(
                format!("Generation {}", field(a, "generation")),
                column![
                    line("Previous", weight(&a["previous"])),
                    line("Champion", weight(&a["champion"])),
                    line("Reviewer label", field(a, "reviewer")),
                    line("Seed", field(a, "seed")),
                    note("Experimental lineage claim only; not a production release.")
                ]
                .spacing(4),
            ));
        }
        if approvals.is_empty() {
            c = c.push(note("No experimental promotions in this snapshot."));
        }
        panel("Evolution lineage", c)
    }

    fn session(&self, v: &Value) -> Element<'_, Message> {
        let mut c=column![line("Application",field(v,"application")),line("Current stage",field(v,"stage")),
            line("Unfinished intent",field(v,"unfinished_intent")),line("Journal head",field(v,"head_sha256")),
            line("Release eligibility","Blocked — independent acceptance required"),
            note("Local session status only. Import does not authenticate the journal or grant permission to continue.")].spacing(8);
        for row in values(&v["history"]) {
            c = c.push(d::panel(
                format!("Event {} · {}", field(row, "seq"), field(row, "stage")),
                line("SHA-256", field(row, "sha256")),
            ));
        }
        panel("Controlled evolution session", c)
    }

    fn specs(&self, e: &Evidence) -> Element<'_, Message> {
        let v = e.value.as_ref();
        if e.kind == Kind::Implementation {
            let matched = v["plan_sha256"]
                .as_str()
                .is_some_and(|s| self.catalog.plan_matches(s));
            let mut c = column![
                line("Plan SHA-256", field(v, "plan_sha256")),
                line(
                    "Plan in catalog",
                    if matched {
                        "Digest matched (content only)"
                    } else {
                        "Not imported or mismatch"
                    }
                ),
                line("Review verdict", field(v, "verdict")),
                note("Verification checks are proposed, not executed.")
            ]
            .spacing(8);
            for check in values(&v["checks"]) {
                c = c
                    .push(line("Requirement", field(check, "requirement")))
                    .push(note(field(check, "test")))
                    .push(note(format!("Expected: {}", field(check, "expected"))));
            }
            return panel("Verification trace", c);
        }
        let mut c = column![
            line("Source revision claim", field(v, "source_revision_claimed")),
            line("Objective", field(v, "objective")),
            line("Constitution", field(v, "constitution")),
            text("Requirements and acceptance criteria").size(18)
        ]
        .spacing(8);
        for r in values(&v["spec"]["requirements"]) {
            c = c.push(d::panel(
                field(r, "id"),
                column![
                    note(field(r, "description")),
                    note(format!("Acceptance: {}", field(r, "acceptance")))
                ]
                .spacing(6),
            ));
        }
        c = c
            .push(text("Implementation plan").size(18))
            .push(note(field(&v["plan"], "summary")));
        for t in values(&v["tasks"]["tasks"]) {
            c = c.push(d::panel(
                format!("{} · {}", field(t, "id"), field(t, "path")),
                column![
                    note(field(t, "description")),
                    line("Requirements", field(t, "requirements")),
                    line("Depends on", field(t, "depends_on"))
                ]
                .spacing(4),
            ));
        }
        panel("Requirement → task trace", c)
    }

    fn code(&self, v: &Value) -> Element<'_, Message> {
        let patches = values(&v["patches"]);
        let mut c=column![note("Original and replacement previews. Hash consistency was checked during import; no code was run.")].spacing(8);
        for (i, p) in patches.iter().enumerate() {
            c = c.push(
                iced_design_framework::control(field(p, "path"), i == self.patch)
                    .height(d::TARGET)
                    .on_press(Message::Patch(i)),
            );
        }
        if let Some(p) = patches.get(self.patch) {
            let before = code_preview(p["original"].as_str().unwrap_or_default());
            let after = code_preview(p["replacement"].as_str().unwrap_or_default());
            c = c
                .push(line("Original SHA-256", field(p, "base_sha256")))
                .push(line("Replacement SHA-256", field(p, "result_sha256")))
                .push(d::panel(
                    "Before",
                    text(before).font(iced::Font::MONOSPACE).size(13),
                ))
                .push(d::panel(
                    "After",
                    text(after).font(iced::Font::MONOSPACE).size(13),
                ));
        } else {
            c = c.push(note("No patch preview available."));
        }
        panel("Patch comparison", c)
    }

    fn agents(&self, v: &Value) -> Element<'_, Message> {
        let mut c = column![
            line("Reported status", field(v, "status")),
            line("Stopped at", field(v, "stopped_at")),
            line("Remaining calls", field(v, "remaining_calls")),
            line("Remaining tokens", field(v, "remaining_tokens")),
            line("Ledger blocked", field(v, "budget_blocked"))
        ]
        .spacing(8);
        for s in values(&v["stages"]) {
            c = c.push(d::panel(
                format!("{} · {}", field(s, "stage"), field(s, "provider")),
                column![
                    line(
                        "Usage",
                        format!(
                            "{} input / {} output",
                            field(s, "input_tokens"),
                            field(s, "output_tokens")
                        )
                    ),
                    line("Estimated micro-USD", field(s, "estimated_micro_usd")),
                    note(field(&s["proposal"], "title")),
                    note(field(&s["proposal"], "rationale"))
                ]
                .spacing(5),
            ));
        }
        panel("AI stage and provider usage snapshot", c)
    }

    fn sandbox(&self, v: &Value, security: bool) -> Element<'_, Message> {
        let cfg = &v["config"];
        let mut c = column![
            line("Reported status", field(v, "status")),
            line("Image ID", field(cfg, "image_id")),
            line("Package", field(cfg, "package")),
            line(
                "Resource configuration",
                format!(
                    "{} CPU · {} MiB · {} PID · {}s per step",
                    field(cfg, "cpus"),
                    field(cfg, "memory_mib"),
                    field(cfg, "pids"),
                    field(cfg, "seconds")
                )
            ),
            line("Independent acceptance", "Not verified")
        ]
        .spacing(8);
        for key in ["baseline", "candidate"] {
            let mut steps = column![].spacing(6);
            for s in values(&v[key]) {
                if security && s["step"] != "scan" {
                    continue;
                }
                steps = steps
                    .push(line(
                        "Step",
                        format!(
                            "{} · reported success: {}",
                            field(s, "step"),
                            field(s, "success")
                        ),
                    ))
                    .push(line(
                        "Exit / cleanup / timeout",
                        format!(
                            "{} / {} / {}",
                            field(s, "exit_code"),
                            field(s, "cleanup_confirmed"),
                            field(s, "timed_out")
                        ),
                    ))
                    .push(line("Elapsed (ms)", field(s, "elapsed_ms")));
            }
            if values(&v[key]).is_empty() {
                steps = steps.push(note("No completed steps reported."));
            }
            c = c.push(d::panel(key, steps));
        }
        if security {
            c=c.push(note("Scan is one aggregate step. Individual scanner logs/results and actual isolation are not authenticated by this UI."));
        }
        panel(
            if security {
                "Security evidence"
            } else {
                "Sandbox execution snapshot"
            },
            c,
        )
    }

    fn review(&self, e: &Evidence) -> Element<'_, Message> {
        let v = e.value.as_ref();
        let mut c=column![note("Review queue is advisory. There is no approve, execute, merge or release action in this dashboard.")].spacing(8);
        match e.kind {
            Kind::Registry => {
                let rows: Vec<_> = values(&v["runs"])
                    .iter()
                    .filter(|r| {
                        r["status"] == "verified"
                            && r["report"]["decision"] == "eligible_for_human_review"
                    })
                    .collect();
                c = c
                    .push(line("Reported candidates", rows.len().to_string()))
                    .push(self.pagination(rows.len()));
                for r in rows.into_iter().skip(self.offset).take(12) {
                    c = c.push(line(
                        "Candidate seed",
                        format!("{} · stale: {}", field(r, "seed"), field(r, "stale")),
                    ));
                }
            }
            Kind::Implementation => {
                c = c
                    .push(line("Model verdict", field(v, "verdict")))
                    .push(line("Plan SHA-256", field(v, "plan_sha256")));
            }
            Kind::Experiment => {
                c = c.push(line("Reported decision", field(v, "decision")));
            }
            Kind::Agent | Kind::Sandbox => {
                c = c.push(line("Reported status", field(v, "status")));
            }
            Kind::EvolutionSession => {
                c = c
                    .push(line("Current stage", field(v, "stage")))
                    .push(line("Release eligibility", "Blocked"));
            }
            Kind::Learning => {
                c = c.push(line(
                    "Candidate seed",
                    field(v, "candidate_seed_for_review"),
                ));
            }
            Kind::Specification => {
                c = c.push(note(
                    "Review the typed plan and independently confirm its digest using the CLI.",
                ));
            }
        }
        c=c.push(note("Use the existing operator CLI and independent verification before accepting any change."));
        panel("Manual review required", c)
    }
}

// All text in this helper is owned; it does not borrow the report.
fn experiment_detail(v: &Value) -> Column<'static, Message> {
    let mut c = column![
        line("Champion", weight(&v["champion"])),
        line("Search level", field(v, "level")),
        line("Decision", field(v, "decision")),
        line("Reason", field(v, "reason")),
        line("Holdout score", score(&v["holdout"]["score"]))
    ]
    .spacing(8);
    for t in values(&v["training"]) {
        c = c.push(line(
            "Candidate",
            format!(
                "{} · training score {}",
                weight(&t["weights"]),
                score(&t["training"]["score"])
            ),
        ));
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_and_clear_are_read_only() {
        let mut app = App::default();
        let _ = app.update(Message::Navigate(Page::Security));
        assert_eq!(app.page, Page::Security);
        let _ = app.update(Message::ToggleTheme);
        assert!(app.light);
        let _ = app.update(Message::Clear);
        assert!(app.catalog.items.is_empty());
        assert!(app.selected.is_none());
    }
    #[test]
    fn code_preview_is_bounded_and_numbered() {
        assert!(code_preview("a\nb").contains("   2  b"));
        assert!(code_preview(&"x\n".repeat(500)).contains("[more lines not shown]"));
    }
}
