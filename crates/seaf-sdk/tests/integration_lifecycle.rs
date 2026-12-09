//! Cross-crate regression: synthetic metrics -> reviewed session -> shared
//! budget -> typed mock proposal -> sandbox review ticket. No model HTTP,
//! container execution, generated code execution or deployment.
use ring::rand::{SecureRandom, SystemRandom};
use seaf_coding_agent::Options;
use seaf_sdk::{
    budget_ledger::{Ledger, Units},
    evolution::{Session, Stage},
    providers::{
        AiProvider, Budget, Error as ProviderError, Kind, Price, Proposal, ProviderFuture,
        RawResponse, Request, Route, Router, Task, Usage,
    },
    sandbox::{self, Config},
    Application, Direction, Hub, Measurement, Observation, Registry, Rule,
};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

const SOURCE: &str = "pub fn next(value: u32) -> u32 {\n    value + 1\n}\n";
const NEXT: &str = "pub fn next(value: u32) -> u32 {\n    value.saturating_add(1)\n}\n";
const APPS: [(&str, &str, &str); 2] = [
    ("caro-lab", "missed-threats", "src/caro_math.rs"),
    (
        "ai-book-translator",
        "untranslated-segments",
        "src/translation_math.rs",
    ),
];

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let mut b = [0u8; 16];
        SystemRandom::new().fill(&mut b).unwrap();
        let name = b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        let path = std::env::temp_dir().join(format!("seaf-integration-{name}"));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn registry() -> Registry {
    Registry {
        schema: "seaf-sdk-registry/1".into(),
        applications: APPS
            .iter()
            .map(|&(app, metric, path)| Application {
                id: app.into(),
                rules: vec![Rule {
                    metric: metric.into(),
                    unit: "count".into(),
                    direction: Direction::Above,
                    threshold: 0,
                    priority: 100,
                    objective: "Fix the synthetic overflow fixture, preserve ordinary increments."
                        .into(),
                    source_paths: vec![path.into()],
                }],
            })
            .collect(),
    }
}
fn export(root: &Path, source: &str) {
    fs::create_dir(root).unwrap();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"seaf-integration-fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    fs::write(
        root.join("Cargo.lock"),
        "version = 4\n\n[[package]]\nname = \"seaf-integration-fixture\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(root.join(source), SOURCE).unwrap();
}
fn enroll(hub: &mut Hub, root: &Path, index: usize) -> (PathBuf, PathBuf, String) {
    let (app, metric, path) = APPS[index];
    let e = root.join(format!("export-{index}"));
    export(&e, path);
    let o = Observation {
        schema: "seaf-sdk-observation/1".into(),
        application: app.into(),
        sample_id: "synthetic-01".into(),
        source_revision_claimed: "a".repeat(40),
        observed_at: 1,
        evidence_sha256_claimed: "b".repeat(64),
        measurements: vec![Measurement {
            metric: metric.into(),
            unit: "count".into(),
            value: 1,
        }],
    };
    hub.observe(&serde_json::to_vec(&o).unwrap()).unwrap();
    let t = hub.ticket(app, &o.sample_id, &e).unwrap();
    let objective = t.ticket.selection.objective.clone();
    let r = hub
        .create_session(app, &o.sample_id, &e, &t.ticket_sha256)
        .unwrap();
    assert!(!r.ai_called && !r.release_eligible);
    let s = Session::open(&r.session).unwrap();
    assert_eq!(s.head_sha256(), r.session_head_sha256);
    assert_eq!(s.stage(), Stage::Initialized);
    (r.session, e, objective)
}

struct Fixture {
    path: &'static str,
    objective: String,
    calls: Arc<AtomicUsize>,
    fail: bool,
    edit_path: &'static str,
}
impl AiProvider for Fixture {
    fn kind(&self) -> Kind {
        Kind::Mock
    }
    fn complete<'a>(&'a self, request: &'a Request) -> ProviderFuture<'a> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let c: Value = serde_json::from_str(&request.context)
                .map_err(|_| ProviderError::InvalidRequest)?;
            if request.allow_external
                || c["workflow"] != "seaf_spec_kit"
                || c["objective"] != self.objective
                || c["source_files"] != json!([{"path":self.path,"text":SOURCE}])
            {
                return Err(ProviderError::InvalidRequest);
            }
            if self.fail {
                return Err(ProviderError::Transport);
            }
            let change = match request.task {
                Task::Specify => {
                    json!({"requirements":[{"id":"R1","description":"Saturate increment","acceptance":"Maximum remains maximum"}]})
                }
                Task::Clarify => json!({"questions":[]}),
                Task::SpecPlan => {
                    json!({"summary":"Use saturating addition","targets":[{"path":self.path,"requirements":["R1"]}]})
                }
                Task::SpecTasks => {
                    json!({"tasks":[{"id":"T1","path":self.path,"requirements":["R1"],"depends_on":[],"description":"Replace the increment expression"}]})
                }
                Task::Develop => {
                    json!({"edits":[{"path":self.edit_path,"before":"value + 1","after":"value.saturating_add(1)"}]})
                }
                Task::SpecVerify => {
                    json!({"checks":[{"requirement":"R1","test":"Check boundary","expected":"Saturating increment"}]})
                }
                Task::Review => json!({"verdict":"reviewable"}),
                _ => return Err(ProviderError::InvalidRequest),
            };
            let p = Proposal {
                title: "Synthetic integration fixture".into(),
                rationale: "Cross-crate test only".into(),
                change: change.to_string(),
                tests: vec!["Proposed check only".into()],
                risks: vec!["No runtime evidence".into()],
            };
            Ok(RawResponse {
                text: serde_json::to_string(&p).map_err(|_| ProviderError::InvalidProposal)?,
                usage: Usage {
                    input: 256,
                    output: 128,
                },
            })
        })
    }
}
fn router(index: usize, objective: &str, calls: &Arc<AtomicUsize>, fail: bool) -> Router {
    router_with_target(index, objective, calls, fail, APPS[index].2)
}
fn router_with_target(
    index: usize,
    objective: &str,
    calls: &Arc<AtomicUsize>,
    fail: bool,
    edit_path: &'static str,
) -> Router {
    Router::new(
        Task::SPEC
            .into_iter()
            .map(|task| Route {
                task,
                provider: Box::new(Fixture {
                    path: APPS[index].2,
                    objective: objective.into(),
                    calls: calls.clone(),
                    fail,
                    edit_path,
                }),
                price: Price::default(),
            })
            .collect(),
    )
    .unwrap()
}
fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}
fn reserve(root: &Path, scope: &str, calls: u64) -> seaf_sdk::budget_ledger::Reservation {
    Ledger::open(root)
        .unwrap()
        .reserve(scope, Budget::new(calls, 100_000, 0))
        .unwrap()
}

#[test]
fn two_domains_share_budget_but_never_share_source_or_approval() {
    let d = Temp::new();
    let root = &d.0;
    let budget = root.join("budget");
    Ledger::create(
        &budget,
        Units {
            calls: 14,
            tokens: 400_000,
            micro_usd: 0,
        },
    )
    .unwrap();
    let mut h = Hub::init(&root.join("hub"), &serde_json::to_vec(&registry()).unwrap()).unwrap();
    let runtime = rt();
    for (index, &(_, _, source_path)) in APPS.iter().enumerate() {
        let (session, export, objective) = enroll(&mut h, root, index);
        let initial = sandbox::baseline_digest(&export).unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let router = router(index, &objective, &calls, false);
        let mut s = Session::open(&session).unwrap();
        let mut hold = reserve(&budget, &format!("prepare:{index}"), 4);
        let p = runtime
            .block_on(s.prepare(&export, &router, hold.budget_mut(), Options::default()))
            .unwrap();
        let settled = hold.finish().unwrap();
        assert_eq!(settled["remaining"]["calls"], 14 - index as u64 * 7 - 4);
        let digest = p["plan_sha256"].as_str().unwrap();
        let mut s = Session::open(&session).unwrap();
        assert_eq!(s.stage(), Stage::Planned);
        // Rejection must neither spend a call nor advance the journal.
        let head = s.head_sha256().to_owned();
        let mut hold = reserve(&budget, &format!("wrong-plan:{index}"), 3);
        assert!(runtime
            .block_on(s.implement(
                &export,
                &router,
                hold.budget_mut(),
                "wrong",
                Options::default()
            ))
            .is_err());
        assert_eq!(s.head_sha256(), head);
        assert_eq!(hold.finish().unwrap()["remaining"], settled["remaining"]);
        assert_eq!(calls.load(Ordering::SeqCst), 4);

        let mut hold = reserve(&budget, &format!("implement:{index}"), 3);
        runtime
            .block_on(s.implement(
                &export,
                &router,
                hold.budget_mut(),
                digest,
                Options::default(),
            ))
            .unwrap();
        assert_eq!(
            hold.finish().unwrap()["remaining"]["calls"],
            14 - (index as u64 + 1) * 7
        );
        let mut s = Session::open(&session).unwrap();
        assert_eq!(s.stage(), Stage::Proposed);
        let i = s.artifact("implementation").unwrap();
        assert_eq!(i["patches"].as_array().unwrap().len(), 1);
        assert_eq!(i["patches"][0]["path"], source_path);
        assert_eq!(i["patches"][0]["original"], SOURCE);
        assert_eq!(i["patches"][0]["replacement"], NEXT);
        assert_eq!(i["plan_sha256"], digest);
        for flag in ["source_modified", "tests_executed", "approval_granted"] {
            assert_eq!(i[flag], false);
        }
        let cfg = Config {
            image_id: format!("sha256:{}", "a".repeat(64)),
            package: "seaf-integration-fixture".into(),
            cpus: 1,
            memory_mib: 512,
            pids: 128,
            seconds: 30,
        };
        let t = s.sandbox_ticket(&export, &cfg).unwrap();
        assert_eq!(t["ticket"]["inspection"]["baseline_sha256"], initial);
        assert_ne!(t["ticket"]["inspection"]["candidate_sha256"], initial);
        let mut wrong = cfg;
        wrong.cpus = 2;
        assert!(s
            .run_sandbox(&export, wrong, t["ticket_sha256"].as_str().unwrap())
            .is_err());
        let head = s.head_sha256().to_owned();
        assert!(s.handoff(&head, "synthetic-review").is_err());
        assert_eq!(s.stage(), Stage::Proposed);
        assert_eq!(s.status()["release_eligible"], false);
        assert!(!session.join("sandbox").exists());
        assert_eq!(
            fs::read_to_string(export.join(source_path)).unwrap(),
            SOURCE
        );
        assert_eq!(sandbox::baseline_digest(&export).unwrap(), initial);
        assert_eq!(calls.load(Ordering::SeqCst), 7);
    }
    drop(h);
    let s = Hub::open(&root.join("hub")).unwrap().status().unwrap();
    assert_eq!(s["applications"][0]["session_attempts"], 1);
    assert_eq!(s["applications"][1]["session_attempts"], 1);
    let b = Ledger::open(&budget).unwrap();
    assert_eq!(b.status()["remaining"]["calls"], 0);
    assert!(b.reserve("over-limit", Budget::new(1, 1000, 0)).is_err());
}

#[test]
fn unknown_usage_in_one_domain_blocks_shared_budget_for_the_other() {
    let d = Temp::new();
    let root = &d.0;
    let budget = root.join("budget");
    Ledger::create(
        &budget,
        Units {
            calls: 8,
            tokens: 200_000,
            micro_usd: 0,
        },
    )
    .unwrap();
    let mut h = Hub::init(&root.join("hub"), &serde_json::to_vec(&registry()).unwrap()).unwrap();
    let (session, export, objective) = enroll(&mut h, root, 0);
    let (other, _, _) = enroll(&mut h, root, 1);
    let calls = Arc::new(AtomicUsize::new(0));
    let router = router(0, &objective, &calls, true);
    let mut hold = reserve(&budget, "prepare:caro", 4);
    let mut s = Session::open(&session).unwrap();
    assert!(rt()
        .block_on(s.prepare(&export, &router, hold.budget_mut(), Options::default()))
        .is_err());
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let settled = hold.finish().unwrap();
    assert_eq!(settled["frozen"], true);
    assert_eq!(settled["remaining"]["calls"], 4);
    assert_eq!(Session::open(&session).unwrap().stage(), Stage::Blocked);
    assert_eq!(Session::open(&other).unwrap().stage(), Stage::Initialized);
    assert!(Ledger::open(&budget)
        .unwrap()
        .reserve("prepare:translator", Budget::new(4, 100_000, 0))
        .is_err());
}

#[test]
fn out_of_scope_model_edits_cannot_cross_apps_or_touch_framework() {
    for forbidden in [APPS[1].2, "crates/seaf-core/src/lib.rs", "../src/escape.rs"] {
        let d = Temp::new();
        let root = &d.0;
        let budget = root.join("budget");
        Ledger::create(
            &budget,
            Units {
                calls: 8,
                tokens: 200_000,
                micro_usd: 0,
            },
        )
        .unwrap();
        let mut hub =
            Hub::init(&root.join("hub"), &serde_json::to_vec(&registry()).unwrap()).unwrap();
        let (session, export, objective) = enroll(&mut hub, root, 0);
        let (other, other_export, _) = enroll(&mut hub, root, 1);
        let before = sandbox::baseline_digest(&export).unwrap();
        let other_before = sandbox::baseline_digest(&other_export).unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let router = router_with_target(0, &objective, &calls, false, forbidden);
        let runtime = rt();
        let mut session_state = Session::open(&session).unwrap();
        let mut h = reserve(&budget, "prepare:scope", 4);
        let plan = runtime
            .block_on(session_state.prepare(&export, &router, h.budget_mut(), Options::default()))
            .unwrap();
        h.finish().unwrap();
        let mut h = reserve(&budget, "implement:scope", 3);
        assert!(runtime
            .block_on(session_state.implement(
                &export,
                &router,
                h.budget_mut(),
                plan["plan_sha256"].as_str().unwrap(),
                Options::default()
            ))
            .is_err());
        let settled = h.finish().unwrap();
        // The bad proposal used one known-usage call. Verification and review
        // must not run; the unused calls are refunded, not silently spent.
        assert_eq!(calls.load(Ordering::SeqCst), 5);
        assert_eq!(settled["remaining"]["calls"], 3);
        assert_eq!(settled["frozen"], false);
        let mut blocked = Session::open(&session).unwrap();
        assert_eq!(blocked.stage(), Stage::Blocked);
        assert!(blocked.artifact("implementation").is_err());
        let head = blocked.head_sha256().to_owned();
        assert!(blocked.handoff(&head, "synthetic-review").is_err());
        assert!(!session.join("sandbox").exists());
        assert_eq!(Session::open(&other).unwrap().stage(), Stage::Initialized);
        assert_eq!(sandbox::baseline_digest(&export).unwrap(), before);
        assert_eq!(
            sandbox::baseline_digest(&other_export).unwrap(),
            other_before
        );
    }
}
