//! Independent evidence gate for Caro source candidates.
//! No engine calls, model calls, code execution, signing keys or release API.
//! An operator-trusted external evaluator must run the real benchmark.
use ring::{
    digest::{digest, SHA256},
    signature::{UnparsedPublicKey, ED25519},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fmt,
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

const BOARD: usize = 15;
const CELLS: usize = BOARD * BOARD;
const MIN_PAIRS: usize = 32;
const MAX_PAIRS: usize = 128;
const MAX_FILE: usize = 2 * 1024 * 1024;
const MAX_METRIC: u64 = 1_000_000_000_000_000;
pub mod benchmark;
pub const POLICY: &str = "seaf-caro-quality/1";
pub const SIGNING_PREFIX: &[u8] = b"SEAF-QUALITY-EVIDENCE-v1\0";

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Json(serde_json::Error),
    Invalid(&'static str),
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;
fn check(ok: bool, reason: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(reason))
    }
}
fn hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
pub fn sha256(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut s = String::with_capacity(64);
    for b in digest(&SHA256, bytes).as_ref() {
        write!(&mut s, "{b:02x}").expect("String write");
    }
    s
}
fn decode<const N: usize>(text: &str) -> Result<[u8; N]> {
    check(hex(text, N * 2), "invalid_hex")?;
    let mut bytes = [0; N];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16)
            .map_err(|_| Error::Invalid("invalid_hex"))?;
    }
    Ok(bytes)
}
pub fn read_bounded(path: &Path) -> Result<Vec<u8>> {
    let m = fs::symlink_metadata(path)?;
    check(m.is_file() && m.len() <= MAX_FILE as u64, "evidence_file")?;
    let f = File::open(path)?;
    check(f.metadata()?.is_file(), "evidence_not_regular")?;
    let mut data = Vec::new();
    f.take(MAX_FILE as u64 + 1).read_to_end(&mut data)?;
    check(!data.is_empty() && data.len() <= MAX_FILE, "evidence_size")?;
    Ok(data)
}

/// Constructed by the host Git manager by inspecting the actual experimental
/// ref, parent, tree, session, export and validated patch. A caller-provided
/// Binding alone is not proof of Git provenance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub application: String,
    pub base_commit: String,
    pub candidate_commit: String,
    pub candidate_tree: String,
    pub baseline_sha256: String,
    pub candidate_sha256: String,
    pub plan_sha256: String,
    pub implementation_sha256: String,
    pub session_head_sha256: String,
}
impl Binding {
    pub(crate) fn validate(&self) -> Result<()> {
        check(
            self.application == "caro-lab"
                && self.base_commit != self.candidate_commit
                && self.baseline_sha256 != self.candidate_sha256
                && [
                    &self.base_commit,
                    &self.candidate_commit,
                    &self.candidate_tree,
                ]
                .iter()
                .all(|s| hex(s, 40))
                && [
                    &self.baseline_sha256,
                    &self.candidate_sha256,
                    &self.plan_sha256,
                    &self.implementation_sha256,
                    &self.session_head_sha256,
                ]
                .iter()
                .all(|s| hex(s, 64)),
            "binding",
        )
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    policy: String,
    rule: String,
    level: u8,
    evaluator_sha256: String,
    environment_sha256: String,
    openings: Vec<[u16; 4]>,
    regression_ids: Vec<String>,
    workload_ids: Vec<String>,
    samples_per_workload: usize,
}
fn position_key(opening: [u16; 4]) -> [u16; 4] {
    let mut best = [u16::MAX; 4];
    for t in 0..8 {
        let mut a = opening.map(|p| {
            let (mut x, mut y) = (usize::from(p) % BOARD, usize::from(p) / BOARD);
            if t >= 4 {
                x = BOARD - 1 - x;
            }
            for _ in 0..t % 4 {
                (x, y) = (BOARD - 1 - y, x);
            }
            (y * BOARD + x) as u16
        });
        if a[0] > a[2] {
            a.swap(0, 2);
        }
        if a[1] > a[3] {
            a.swap(1, 3);
        }
        best = best.min(a);
    }
    best
}
fn ids_valid(ids: &[String], min: usize, max: usize) -> bool {
    (min..=max).contains(&ids.len())
        && ids.iter().all(|s| id(s))
        && ids.iter().collect::<BTreeSet<_>>().len() == ids.len()
}
impl Suite {
    fn validate(&self) -> Result<()> {
        check(
            self.policy == POLICY
                && self.rule == "free"
                && self.level == 3
                && hex(&self.evaluator_sha256, 64)
                && hex(&self.environment_sha256, 64)
                && (MIN_PAIRS..=MAX_PAIRS).contains(&self.openings.len())
                && ids_valid(&self.regression_ids, 4, 128)
                && ids_valid(&self.workload_ids, 1, 16)
                && (5..=64).contains(&self.samples_per_workload),
            "suite",
        )?;
        for required in [
            "immediate-win",
            "immediate-block",
            "legal-move",
            "terminal-state",
        ] {
            check(
                self.regression_ids.iter().any(|s| s == required),
                "required_regression_missing",
            )?;
        }
        let mut seen = BTreeSet::new();
        for a in &self.openings {
            check(
                a.iter().all(|p| usize::from(*p) < CELLS)
                    && a.iter().collect::<BTreeSet<_>>().len() == 4,
                "opening",
            )?;
            check(seen.insert(position_key(*a)), "duplicate_holdout_position")?;
        }
        Ok(())
    }
}
fn parse_suite(raw: &[u8], expected: &str) -> Result<Suite> {
    check(
        !raw.is_empty() && raw.len() <= MAX_FILE && hex(expected, 64) && sha256(raw) == expected,
        "suite_digest",
    )?;
    let s: Suite = serde_json::from_slice(raw)?;
    s.validate()?;
    Ok(s)
}
pub fn inspect_suite(raw: &[u8]) -> Result<serde_json::Value> {
    let sha = sha256(raw);
    let s = parse_suite(raw, &sha)?;
    Ok(
        serde_json::json!({"policy":POLICY,"suite_sha256":sha,"pairs":s.openings.len(),
        "games":2*s.openings.len(),"regressions":s.regression_ids.len(),"workloads":s.workload_ids.len(),
        "samples_per_workload":s.samples_per_workload,"evaluator_sha256":s.evaluator_sha256,
        "environment_sha256":s.environment_sha256,"holdout_independence_attested":false}),
    )
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Game {
    candidate_side: u8,
    moves: Vec<u16>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    opening: [u16; 4],
    games: [Game; 2],
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Regression {
    id: String,
    baseline_pass: bool,
    candidate_pass: bool,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    latency_us: u64,
    cpu_us: u64,
    peak_rss_bytes: u64,
}
impl Sample {
    fn valid(self) -> bool {
        [self.latency_us, self.cpu_us, self.peak_rss_bytes]
            .iter()
            .all(|n| (1..=MAX_METRIC).contains(n))
    }
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Workload {
    id: String,
    baseline: Vec<Sample>,
    candidate: Vec<Sample>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    policy: String,
    binding: Binding,
    suite_sha256: String,
    evaluator_sha256: String,
    environment_sha256: String,
    baseline_binary_sha256: String,
    candidate_binary_sha256: String,
    independent_evaluator: bool,
    holdout_not_used_in_training: bool,
    pairs: Vec<Pair>,
    regressions: Vec<Regression>,
    workloads: Vec<Workload>,
}

fn won(board: &[u8; CELLS], p: usize, side: u8) -> bool {
    let x = (p % BOARD) as i32;
    let y = (p / BOARD) as i32;
    [(1, 0), (0, 1), (1, 1), (1, -1)]
        .into_iter()
        .any(|(dx, dy)| {
            let mut count = 1;
            for sign in [-1, 1] {
                let (mut a, mut b) = (x + sign * dx, y + sign * dy);
                while (0..BOARD as i32).contains(&a)
                    && (0..BOARD as i32).contains(&b)
                    && board[b as usize * BOARD + a as usize] == side
                {
                    count += 1;
                    a += sign * dx;
                    b += sign * dy;
                }
            }
            count >= 5
        })
}
/// Replay independently of caro-engine. Returns candidate half-points 0/1/2.
/// Only terminal free-rule games count; no illegal, missing or post-win move.
fn replay(g: &Game, opening: [u16; 4], side: u8) -> Result<u32> {
    check(
        g.candidate_side == side
            && (4..=CELLS).contains(&g.moves.len())
            && g.moves.starts_with(&opening),
        "game_identity",
    )?;
    let mut board = [0; CELLS];
    let mut winner = 0;
    for (i, &m) in g.moves.iter().enumerate() {
        let p = usize::from(m);
        let turn = (i % 2 + 1) as u8;
        check(
            p < CELLS && board[p] == 0 && winner == 0,
            "illegal_or_post_win_move",
        )?;
        board[p] = turn;
        if won(&board, p, turn) {
            winner = turn;
        }
    }
    check(winner != 0 || g.moves.len() == CELLS, "unfinished_game")?;
    Ok(if winner == 0 {
        1
    } else if winner == side {
        2
    } else {
        0
    })
}
#[derive(Debug, Serialize)]
pub struct MatchSummary {
    pub pairs: u32,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub pairs_won: u32,
    pub pairs_tied: u32,
    pub pairs_lost: u32,
    pub score: f64,
    pub one_sided_sign_p: f64,
    pub descriptive_elo_delta: Option<f64>,
}
fn sign_tail(won: u32, lost: u32) -> f64 {
    let n = won + lost;
    if n == 0 {
        return 1.0;
    }
    let mut prob = 2f64.powi(-(n as i32));
    let mut tail = 0.0;
    for k in 0..=n {
        if k >= won {
            tail += prob;
        }
        if k < n {
            prob *= f64::from(n - k) / f64::from(k + 1);
        }
    }
    tail.min(1.0)
}
fn matches(s: &Suite, e: &Evidence) -> Result<MatchSummary> {
    summarize_pairs(s, &e.pairs)
}
fn summarize_pairs(s: &Suite, pairs: &[Pair]) -> Result<MatchSummary> {
    check(pairs.len() == s.openings.len(), "pair_count")?;
    let mut a = MatchSummary {
        pairs: s.openings.len() as u32,
        wins: 0,
        draws: 0,
        losses: 0,
        pairs_won: 0,
        pairs_tied: 0,
        pairs_lost: 0,
        score: 0.0,
        one_sided_sign_p: 1.0,
        descriptive_elo_delta: None,
    };
    for (p, &opening) in pairs.iter().zip(&s.openings) {
        check(p.opening == opening, "opening_order")?;
        let x = replay(&p.games[0], opening, 1)?;
        let y = replay(&p.games[1], opening, 2)?;
        for result in [x, y] {
            match result {
                2 => a.wins += 1,
                1 => a.draws += 1,
                _ => a.losses += 1,
            }
        }
        match (x + y).cmp(&2) {
            std::cmp::Ordering::Greater => a.pairs_won += 1,
            std::cmp::Ordering::Equal => a.pairs_tied += 1,
            std::cmp::Ordering::Less => a.pairs_lost += 1,
        }
    }
    a.score = f64::from(2 * a.wins + a.draws) / f64::from(4 * a.pairs);
    a.one_sided_sign_p = sign_tail(a.pairs_won, a.pairs_lost);
    if a.score > 0.0 && a.score < 1.0 {
        a.descriptive_elo_delta = Some(400.0 * (a.score / (1.0 - a.score)).log10());
    }
    Ok(a)
}
fn p95(mut v: Vec<u64>) -> u64 {
    v.sort_unstable();
    v[(v.len() * 95).div_ceil(100) - 1]
}
fn within(base: u64, candidate: u64, percent: u64) -> bool {
    u128::from(candidate) * 100 <= u128::from(base) * u128::from(percent)
}
#[derive(Debug, Serialize)]
pub struct Performance {
    pub id: String,
    pub baseline_latency_p95_us: u64,
    pub candidate_latency_p95_us: u64,
    pub baseline_cpu_p95_us: u64,
    pub candidate_cpu_p95_us: u64,
    pub baseline_peak_rss_bytes: u64,
    pub candidate_peak_rss_bytes: u64,
    pub passed: bool,
}
fn performance(s: &Suite, e: &Evidence) -> Result<Vec<Performance>> {
    check(e.workloads.len() == s.workload_ids.len(), "workload_count")?;
    let mut rows = Vec::new();
    for (w, id) in e.workloads.iter().zip(&s.workload_ids) {
        check(
            &w.id == id
                && w.baseline.len() == s.samples_per_workload
                && w.candidate.len() == s.samples_per_workload
                && w.baseline.iter().chain(&w.candidate).all(|x| x.valid()),
            "workload_samples",
        )?;
        let latency = |a: &[Sample]| p95(a.iter().map(|x| x.latency_us).collect());
        let cpu = |a: &[Sample]| p95(a.iter().map(|x| x.cpu_us).collect());
        let rss = |a: &[Sample]| {
            a.iter()
                .map(|x| x.peak_rss_bytes)
                .max()
                .expect("validated samples")
        };
        let (bl, cl) = (latency(&w.baseline), latency(&w.candidate));
        let (bc, cc) = (cpu(&w.baseline), cpu(&w.candidate));
        let (br, cr) = (rss(&w.baseline), rss(&w.candidate));
        rows.push(Performance {
            id: id.clone(),
            baseline_latency_p95_us: bl,
            candidate_latency_p95_us: cl,
            baseline_cpu_p95_us: bc,
            candidate_cpu_p95_us: cc,
            baseline_peak_rss_bytes: br,
            candidate_peak_rss_bytes: cr,
            passed: within(bl, cl, 115) && within(bc, cc, 115) && within(br, cr, 110),
        });
    }
    Ok(rows)
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub policy: &'static str,
    pub binding: Binding,
    pub suite_sha256: String,
    pub evidence_sha256: String,
    pub evaluator_public_key_sha256: String,
    pub evaluator_sha256: String,
    pub environment_sha256: String,
    pub baseline_binary_sha256: String,
    pub candidate_binary_sha256: String,
    pub match_summary: MatchSummary,
    pub regression_count: usize,
    pub regression_failures: Vec<String>,
    pub performance: Vec<Performance>,
    pub blockers: Vec<&'static str>,
    pub decision: &'static str,
    pub signature_verified: bool,
    pub evaluator_independence_attested: bool,
    pub execution_independently_reproduced: bool,
    pub production_changed: bool,
    pub release_eligible: bool,
}
/// Verify exact raw bytes against a pinned evaluator public key and a separately
/// pinned suite digest. The signature proves key possession, not actual
/// independence, binary execution or measurement correctness.
pub fn evaluate(
    binding: &Binding,
    suite_raw: &[u8],
    expected_suite: &str,
    evidence_raw: &[u8],
    signature_hex: &str,
    public_key_hex: &str,
) -> Result<Report> {
    binding.validate()?;
    let suite = parse_suite(suite_raw, expected_suite)?;
    check(
        !evidence_raw.is_empty() && evidence_raw.len() <= MAX_FILE,
        "evidence_size",
    )?;
    let key = decode::<32>(public_key_hex)?;
    let signature = decode::<64>(signature_hex)?;
    let mut message = Vec::with_capacity(SIGNING_PREFIX.len() + evidence_raw.len());
    message.extend_from_slice(SIGNING_PREFIX);
    message.extend_from_slice(evidence_raw);
    UnparsedPublicKey::new(&ED25519, key)
        .verify(&message, &signature)
        .map_err(|_| Error::Invalid("evaluator_signature"))?;
    let e: Evidence = serde_json::from_slice(evidence_raw)?;
    check(
        e.policy == POLICY
            && &e.binding == binding
            && e.suite_sha256 == expected_suite
            && e.evaluator_sha256 == suite.evaluator_sha256
            && e.environment_sha256 == suite.environment_sha256
            && hex(&e.baseline_binary_sha256, 64)
            && hex(&e.candidate_binary_sha256, 64)
            && e.baseline_binary_sha256 != e.candidate_binary_sha256
            && e.independent_evaluator
            && e.holdout_not_used_in_training,
        "evidence_binding",
    )?;
    let summary = matches(&suite, &e)?;
    check(
        e.regressions.len() == suite.regression_ids.len(),
        "regression_count",
    )?;
    let mut failures = Vec::new();
    for (row, id) in e.regressions.iter().zip(&suite.regression_ids) {
        check(&row.id == id, "regression_order")?;
        if !row.baseline_pass || !row.candidate_pass {
            failures.push(id.clone());
        }
    }
    let performance = performance(&suite, &e)?;
    let mut blockers = Vec::new();
    if (2 * summary.wins + summary.draws) * 100 < 4 * summary.pairs * 55 {
        blockers.push("score_below_55_percent");
    }
    if summary.one_sided_sign_p > 0.05 {
        blockers.push("paired_sign_test_failed");
    }
    if !failures.is_empty() {
        blockers.push("baseline_or_candidate_regression_failed");
    }
    if performance.iter().any(|p| !p.passed) {
        blockers.push("performance_regression");
    }
    let decision = if blockers.is_empty() {
        "eligible_for_independent_human_review"
    } else {
        "retain_champion"
    };
    Ok(Report {
        policy: POLICY,
        binding: binding.clone(),
        suite_sha256: expected_suite.into(),
        evidence_sha256: sha256(evidence_raw),
        evaluator_public_key_sha256: sha256(&key),
        evaluator_sha256: e.evaluator_sha256,
        environment_sha256: e.environment_sha256,
        baseline_binary_sha256: e.baseline_binary_sha256,
        candidate_binary_sha256: e.candidate_binary_sha256,
        match_summary: summary,
        regression_count: e.regressions.len(),
        regression_failures: failures,
        performance,
        blockers,
        decision,
        signature_verified: true,
        evaluator_independence_attested: true,
        execution_independently_reproduced: false,
        production_changed: false,
        release_eligible: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    fn as_hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }
    fn fixture() -> (Binding, Suite, Evidence) {
        let h = |c: &str| c.repeat(64);
        let binding = Binding {
            application: "caro-lab".into(),
            base_commit: "1".repeat(40),
            candidate_commit: "2".repeat(40),
            candidate_tree: "3".repeat(40),
            baseline_sha256: h("1"),
            candidate_sha256: h("2"),
            plan_sha256: h("3"),
            implementation_sha256: h("4"),
            session_head_sha256: h("5"),
        };
        let mut openings = Vec::new();
        let mut seen = BTreeSet::new();
        // Both colors start with two stones on separate rows. Vary gaps and
        // row separation; retain independent symmetry classes only.
        'outer: for x in 0..=10 {
            for y in 2..=14 {
                let a = [
                    x as u16,
                    (y * 15) as u16,
                    (x + 1) as u16,
                    (y * 15 + 1) as u16,
                ];
                if seen.insert(position_key(a)) {
                    openings.push(a);
                }
                if openings.len() == 32 {
                    break 'outer;
                }
            }
        }
        assert_eq!(openings.len(), 32);
        let suite = Suite {
            policy: POLICY.into(),
            rule: "free".into(),
            level: 3,
            evaluator_sha256: h("6"),
            environment_sha256: h("7"),
            openings,
            regression_ids: [
                "immediate-win",
                "immediate-block",
                "legal-move",
                "terminal-state",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
            workload_ids: vec!["search".into()],
            samples_per_workload: 5,
        };
        let pairs = suite
            .openings
            .iter()
            .map(|&a| {
                let [x, o, _, _] = a;
                let first = vec![a[0], a[1], a[2], a[3], x + 2, o + 2, x + 3, o + 3, x + 4];
                // Let X play dispersed, non-winning moves while O completes five.
                let second = vec![a[0], a[1], a[2], a[3], 15, o + 2, 17, o + 3, 19, o + 4];
                Pair {
                    opening: a,
                    games: [
                        Game {
                            candidate_side: 1,
                            moves: first,
                        },
                        Game {
                            candidate_side: 2,
                            moves: second,
                        },
                    ],
                }
            })
            .collect();
        let sample = Sample {
            latency_us: 100,
            cpu_us: 100,
            peak_rss_bytes: 1000,
        };
        let e = Evidence {
            policy: POLICY.into(),
            binding: binding.clone(),
            suite_sha256: sha256(&serde_json::to_vec(&suite).unwrap()),
            evaluator_sha256: suite.evaluator_sha256.clone(),
            environment_sha256: suite.environment_sha256.clone(),
            baseline_binary_sha256: h("8"),
            candidate_binary_sha256: h("9"),
            independent_evaluator: true,
            holdout_not_used_in_training: true,
            pairs,
            regressions: suite
                .regression_ids
                .iter()
                .map(|id| Regression {
                    id: id.clone(),
                    baseline_pass: true,
                    candidate_pass: true,
                })
                .collect(),
            workloads: vec![Workload {
                id: "search".into(),
                baseline: vec![sample; 5],
                candidate: vec![sample; 5],
            }],
        };
        (binding, suite, e)
    }
    // Test-only synthetic signing identity, never accepted as a production key
    // unless an operator explicitly (and incorrectly) pins it.
    fn signed(e: &Evidence) -> (Vec<u8>, String, String) {
        let key = Ed25519KeyPair::from_seed_unchecked(&[42; 32]).unwrap();
        let raw = serde_json::to_vec(e).unwrap();
        let mut message = SIGNING_PREFIX.to_vec();
        message.extend_from_slice(&raw);
        (
            raw,
            as_hex(key.sign(&message).as_ref()),
            as_hex(key.public_key().as_ref()),
        )
    }
    fn report(b: &Binding, s: &Suite, e: &Evidence) -> Result<Report> {
        let suite = serde_json::to_vec(s).unwrap();
        let (raw, sig, key) = signed(e);
        evaluate(b, &suite, &sha256(&suite), &raw, &sig, &key)
    }
    #[test]
    fn signed_paired_fixture_is_review_only() {
        let (b, s, e) = fixture();
        let r = report(&b, &s, &e).unwrap();
        assert_eq!(r.match_summary.wins, 64);
        assert_eq!(r.match_summary.score, 1.0);
        assert!(r.match_summary.descriptive_elo_delta.is_none());
        assert_eq!(r.decision, "eligible_for_independent_human_review");
        assert!(!r.release_eligible && !r.production_changed);
    }
    #[test]
    fn performance_and_regression_fail_closed() {
        let (b, s, mut e) = fixture();
        e.regressions[0].candidate_pass = false;
        e.workloads[0].candidate[0].peak_rss_bytes = 1101;
        let r = report(&b, &s, &e).unwrap();
        assert_eq!(r.decision, "retain_champion");
        assert_eq!(r.blockers.len(), 2);
        assert!(!within(100, 116, 115));
        assert!(within(100, 115, 115));
    }
    #[test]
    fn caro_policy_cannot_validate_another_application() {
        let (mut b, s, mut e) = fixture();
        b.application = "ai-book-translator".into();
        e.binding = b.clone();
        assert!(report(&b, &s, &e).is_err());
    }
    #[test]
    fn signatures_and_binding_cannot_be_reused_for_another_candidate() {
        let (mut b, s, e) = fixture();
        let suite = serde_json::to_vec(&s).unwrap();
        let (mut raw, sig, key) = signed(&e);
        b.candidate_commit = "f".repeat(40);
        assert!(evaluate(&b, &suite, &sha256(&suite), &raw, &sig, &key).is_err());
        raw.push(b' ');
        assert!(evaluate(&e.binding, &suite, &sha256(&suite), &raw, &sig, &key).is_err());
        assert!(evaluate(&e.binding, &suite, &"a".repeat(64), &raw, &sig, &key).is_err());
    }
    #[test]
    fn replay_and_duplicate_holdout_are_rejected() {
        let (b, mut s, mut e) = fixture();
        e.pairs[0].games[0].moves.push(224);
        assert!(report(&b, &s, &e).is_err());
        s.openings[1] = [
            s.openings[0][2],
            s.openings[0][1],
            s.openings[0][0],
            s.openings[0][3],
        ];
        assert!(s.validate().is_err());
    }
    #[test]
    fn color_advantage_alone_cannot_pass() {
        let (b, s, mut e) = fixture();
        for pair in &mut e.pairs {
            pair.games[1].moves = pair.games[0].moves.clone();
        }
        let r = report(&b, &s, &e).unwrap();
        assert_eq!(r.match_summary.score, 0.5);
        assert_eq!(r.match_summary.pairs_tied, 32);
        assert_eq!(r.match_summary.descriptive_elo_delta, Some(0.0));
        assert_eq!(r.decision, "retain_champion");
        assert!(r.blockers.contains(&"paired_sign_test_failed"));
    }
    #[test]
    fn missing_cases_and_invalid_signature_fail_closed() {
        let (b, s, mut e) = fixture();
        e.pairs.pop();
        assert!(report(&b, &s, &e).is_err());
        let (b, s, mut e) = fixture();
        e.workloads[0].candidate.pop();
        assert!(report(&b, &s, &e).is_err());
        let (b, s, mut e) = fixture();
        e.regressions.pop();
        assert!(report(&b, &s, &e).is_err());
        let (b, s, mut e) = fixture();
        e.holdout_not_used_in_training = false;
        assert!(report(&b, &s, &e).is_err());
        let (b, s, e) = fixture();
        let (raw, sig, _) = signed(&e);
        let other = Ed25519KeyPair::from_seed_unchecked(&[43; 32]).unwrap();
        let suite = serde_json::to_vec(&s).unwrap();
        assert!(evaluate(
            &b,
            &suite,
            &sha256(&suite),
            &raw,
            &sig,
            &as_hex(other.public_key().as_ref())
        )
        .is_err());
    }
    #[test]
    fn paired_sign_test_and_free_overline() {
        assert!((sign_tail(5, 0) - 0.03125).abs() < 1e-12);
        assert_eq!(sign_tail(0, 0), 1.0);
        assert!(sign_tail(16, 16) > 0.05);
        let mut board = [0; CELLS];
        board[..6].fill(1);
        assert!(won(&board, 3, 1));
        assert!(replay(
            &Game {
                candidate_side: 1,
                moves: vec![0, 30, 1, 31]
            },
            [0, 30, 1, 31],
            1
        )
        .is_err());
    }
}
