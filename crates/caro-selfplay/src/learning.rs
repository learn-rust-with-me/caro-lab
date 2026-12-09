//! Offline evolutionary tuning. Training is deliberately isolated from the
//! legacy self-play journal and only promotes a fully evaluated candidate.
use crate::resources::Guard;
use caro_engine::{
    self as engine,
    diversity::{canonical, mix, Plan, Profile},
    Board, Rule, SearchControl, SearchStyle, N,
};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
    time::{Duration, Instant},
};

const SCHEMA: u64 = 1;
const EVALUATOR: &str = "paired-weights-v1";
const MIN_WEIGHT: i64 = 65;
const MAX_WEIGHT: i64 = 165;
const SCREEN_PAIRS: u32 = 4;
const HOLDOUT_PAIRS: u32 = 8;
pub const MAX_GAMES: u32 = (SCREEN_PAIRS + HOLDOUT_PAIRS) * 2;
const MAX_STATE_BYTES: u64 = 8192;
const CYCLE_LIMIT: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weights {
    pub attack: i64,
    pub defense: i64,
}

impl Default for Weights {
    fn default() -> Self {
        Self {
            attack: 100,
            defense: 100,
        }
    }
}

impl Weights {
    pub fn profile(self) -> Profile {
        Profile {
            name: "adaptive-v1",
            attack: self.attack,
            defense: self.defense,
        }
    }

    fn valid(self) -> bool {
        (MIN_WEIGHT..=MAX_WEIGHT).contains(&self.attack)
            && (MIN_WEIGHT..=MAX_WEIGHT).contains(&self.defense)
    }

    fn encode(self) -> Value {
        json!([self.attack, self.defense])
    }

    fn decode(v: &Value) -> Option<Self> {
        let a = v.as_array()?;
        if a.len() != 2 {
            return None;
        }
        let w = Self {
            attack: a[0].as_i64()?,
            defense: a[1].as_i64()?,
        };
        w.valid().then_some(w)
    }
}

/// Small, deterministic mutation. Only one coefficient changes per trial.
fn mutate(w: Weights, attempt: u64) -> Weights {
    let step = 10 + 5 * ((attempt / 4) % 3) as i64;
    let mut next = w;
    let target = if attempt % 4 < 2 {
        &mut next.attack
    } else {
        &mut next.defense
    };
    let delta = if attempt % 2 == 0 { step } else { -step };
    let value = (*target + delta).clamp(MIN_WEIGHT, MAX_WEIGHT);
    *target = if value == *target {
        (*target - delta).clamp(MIN_WEIGHT, MAX_WEIGHT)
    } else {
        value
    };
    next
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Tally {
    pub wins_x: u32,
    pub wins_o: u32,
    pub draws: u32,
    pub losses: u32,
}

impl Tally {
    pub fn games(self) -> u32 {
        self.wins_x + self.wins_o + self.draws + self.losses
    }

    pub fn points_twice(self) -> u32 {
        2 * (self.wins_x + self.wins_o) + self.draws
    }

    fn record(&mut self, winner: u8, candidate: u8) {
        match winner {
            0 => self.draws += 1,
            1 if candidate == 1 => self.wins_x += 1,
            2 if candidate == 2 => self.wins_o += 1,
            _ => self.losses += 1,
        }
    }

    fn passes(self, pairs: u32, both_colors: bool) -> bool {
        self.games() == pairs * 2
            && self.wins_x <= pairs
            && self.wins_o <= pairs
            && self.points_twice() * 5 >= self.games() * 6
            && (!both_colors || (self.wins_x > 0 && self.wins_o > 0))
    }

    fn encode(self) -> Value {
        json!([self.wins_x, self.wins_o, self.draws, self.losses])
    }

    fn decode(v: &Value, pairs: u32) -> Option<Self> {
        let a = v.as_array()?;
        if a.len() != 4 {
            return None;
        }
        let n = |i: usize| {
            let x = u32::try_from(a[i].as_u64()?).ok()?;
            (x <= pairs * 2).then_some(x)
        };
        let t = Self {
            wins_x: n(0)?,
            wins_o: n(1)?,
            draws: n(2)?,
            losses: n(3)?,
        };
        (t.games() == pairs * 2 && t.wins_x <= pairs && t.wins_o <= pairs)
            .then_some(t)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trial {
    pub incumbent: Weights,
    pub candidate: Weights,
    pub screen: Tally,
    pub holdout: Option<Tally>,
}

impl Trial {
    pub fn promoted(self) -> bool {
        self.screen.passes(SCREEN_PAIRS, false)
            && self.holdout.is_some_and(|t| t.passes(HOLDOUT_PAIRS, true))
    }

    fn encode(self) -> Value {
        json!({
            "incumbent": self.incumbent.encode(),
            "candidate": self.candidate.encode(),
            "screen": self.screen.encode(),
            "holdout": self.holdout.map(Tally::encode),
        })
    }

    fn decode(v: &Value) -> Option<Self> {
        let t = Self {
            incumbent: Weights::decode(&v["incumbent"])?,
            candidate: Weights::decode(&v["candidate"])?,
            screen: Tally::decode(&v["screen"], SCREEN_PAIRS)?,
            holdout: if v["holdout"].is_null() {
                None
            } else {
                Some(Tally::decode(&v["holdout"], HOLDOUT_PAIRS)?)
            },
        };
        (t.incumbent != t.candidate
            && t.screen.passes(SCREEN_PAIRS, false) == t.holdout.is_some())
            .then_some(t)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub attempts: u64,
    pub generation: u64,
    pub weights: Weights,
    pub last: Option<Trial>,
}

impl State {
    fn finish(self, trial: Trial) -> io::Result<Self> {
        let attempts = self.attempts.checked_add(1).ok_or_else(invalid)?;
        let promoted = trial.promoted();
        Ok(Self {
            attempts,
            generation: self.generation + if promoted { 1 } else { 0 },
            weights: if promoted {
                trial.candidate
            } else {
                self.weights
            },
            last: Some(trial),
        })
    }

    pub fn summary(self) -> String {
        let status = match self.last {
            Some(t) if t.promoted() => "Đã nâng cấp",
            Some(_) => "Giữ Champion",
            None => "Chưa huấn luyện",
        };
        format!(
            "Gen {} | Lần {} | ATK {} / DEF {} | {status}",
            self.generation, self.attempts, self.weights.attack, self.weights.defense
        )
    }

    fn encode(self, rule: Rule, no_center: bool) -> Value {
        json!({
            "schema": SCHEMA,
            "engine": engine::VERSION_FOR_CHECKPOINT,
            "evaluator": EVALUATOR,
            "rule": format!("{rule:?}"),
            "no_center": no_center,
            "attempts": self.attempts,
            "generation": self.generation,
            "weights": self.weights.encode(),
            "last": self.last.map(Trial::encode),
        })
    }

    fn decode(v: &Value, rule: Rule, no_center: bool) -> Option<Self> {
        if v["schema"].as_u64()? != SCHEMA
            || v["engine"].as_str()? != engine::VERSION_FOR_CHECKPOINT
            || v["evaluator"].as_str()? != EVALUATOR
            || v["rule"] != json!(format!("{rule:?}"))
            || v["no_center"].as_bool()? != no_center
        {
            return None;
        }
        let attempts = v["attempts"].as_u64()?;
        let generation = v["generation"].as_u64()?;
        let weights = Weights::decode(&v["weights"])?;
        let last = Trial::decode(&v["last"])?;
        if attempts == 0
            || generation > attempts
            || last.candidate != mutate(last.incumbent, attempts - 1)
            || (last.promoted() && (weights != last.candidate || generation == 0))
            || (!last.promoted() && (weights != last.incumbent || generation >= attempts))
            || (generation == 0 && weights != Weights::default())
        {
            return None;
        }
        Some(Self {
            attempts,
            generation,
            weights,
            last: Some(last),
        })
    }
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid adaptive learning state")
}

fn stopped() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "Learning cancelled or timed out")
}

fn directory(root: &Path, rule: Rule, nc: bool) -> PathBuf {
    root.join("settings/adaptive")
        .join(format!("{rule:?}-{}", u8::from(nc)))
}

fn read_slot(path: &Path, rule: Rule, nc: bool) -> Option<State> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(MAX_STATE_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_STATE_BYTES {
        return None;
    }
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    State::decode(&v, rule, nc)
}

pub fn load(root: &Path, rule: Rule, nc: bool) -> State {
    let dir = directory(root, rule, nc);
    (0..2)
        .filter_map(|i| read_slot(&dir.join(format!("slot{i}.json")), rule, nc))
        .max_by_key(|s| s.attempts)
        .unwrap_or_default()
}

/// Requires the application-wide data lock. Replace only the older slot,
/// leaving the last valid generation available through a torn write.
fn save(root: &Path, rule: Rule, nc: bool, state: State) -> io::Result<()> {
    let dir = directory(root, rule, nc);
    fs::create_dir_all(&dir)?;
    let a = read_slot(&dir.join("slot0.json"), rule, nc);
    let b = read_slot(&dir.join("slot1.json"), rule, nc);
    let slot = match (a, b) {
        (Some(a), Some(b)) if a.attempts > b.attempts => 1,
        (Some(_), None) => 1,
        _ => 0,
    };
    let dest = dir.join(format!("slot{slot}.json"));
    let tmp = dir.join(format!("{}.tmp", crate::id()));
    let result = (|| {
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp)?;
        serde_json::to_writer(&mut f, &state.encode(rule, nc)).map_err(io::Error::other)?;
        f.flush()?;
        f.sync_all()?;
        drop(f);
        if dest.exists() {
            fs::remove_file(&dest)?;
        }
        fs::rename(&tmp, &dest)?;
        #[cfg(unix)]
        fs::File::open(&dir)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[derive(Default, Debug)]
pub struct Progress {
    completed: AtomicU32,
}

impl Progress {
    pub fn completed(&self) -> u32 {
        self.completed.load(Ordering::Relaxed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Opening {
    moves: Vec<usize>,
    seed: u64,
}

/// Create distinct openings up to rotations/reflections across BOTH stages.
/// The fourth, independently seeded legal ply expands the three-ply book.
fn openings(attempt: u64, rule: Rule, nc: bool) -> io::Result<Vec<Opening>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (domain, count) in [(0x5343_5245_454e_u64, SCREEN_PAIRS), (0x484f_4c44_4f55_54_u64, HOLDOUT_PAIRS)] {
        let target = out.len() + count as usize;
        let seed = mix(attempt ^ domain);
        for i in 0..512u64 {
            let plan = Plan::new(seed, i * 2, rule, nc);
            if plan.opening.len() != 3 {
                continue;
            }
            let mut board = [0; N * N];
            for (ply, &p) in plan.opening.iter().enumerate() {
                board[p] = (ply % 2 + 1) as u8;
            }
            let next = (0..N * N)
                .filter(|&p| (p % N).abs_diff(7) <= 3 && (p / N).abs_diff(7) <= 3)
                .filter(|&p| engine::legal_for(&board, p, 2, rule, nc))
                .min_by_key(|&p| mix(plan.seed ^ p as u64 ^ domain));
            if let Some(p) = next {
                let mut moves = plan.opening;
                moves.push(p);
                if seen.insert(canonical(&moves)) {
                    out.push(Opening {
                        moves,
                        seed: mix(plan.seed ^ domain),
                    });
                }
            }
            if out.len() == target {
                break;
            }
        }
        if out.len() != target {
            return Err(invalid());
        }
    }
    Ok(out)
}

struct Arena<'a> {
    rule: Rule,
    nc: bool,
    control: SearchControl<'a>,
    guard: Guard,
    incumbent: Weights,
    candidate: Weights,
}

impl Arena<'_> {
    fn check(&mut self) -> io::Result<()> {
        if self.control.stopped() {
            return Err(stopped());
        }
        self.guard.check()
    }

    fn play(&mut self, opening: &Opening, challenger: u8) -> io::Result<u8> {
        let mut b: Board = [0; N * N];
        for ply in 0..N * N {
            self.check()?;
            let side = (ply % 2 + 1) as u8;
            let chosen = if let Some(&p) = opening.moves.get(ply) {
                Some(p)
            } else {
                let weights = if side == challenger {
                    self.candidate
                } else {
                    self.incumbent
                };
                engine::choose_controlled(
                    b,
                    side,
                    3,
                    self.rule,
                    self.nc,
                    SearchStyle {
                        profile: weights.profile(),
                        seed: mix(opening.seed ^ ply as u64),
                    },
                    Some(&self.control),
                )
            };
            self.check()?;
            let Some(p) = chosen else {
                if (0..N * N).any(|p| engine::legal_for(&b, p, side, self.rule, self.nc)) {
                    return Err(invalid());
                }
                // Same no-legal-move outcome as the existing batch engine.
                return Ok(0);
            };
            if !engine::legal_for(&b, p, side, self.rule, self.nc) {
                return Err(invalid());
            }
            b[p] = side;
            if engine::win(&b, p, side, self.rule) {
                return Ok(side);
            }
        }
        Ok(0)
    }

    fn stage(&mut self, openings: &[Opening], progress: &Progress) -> io::Result<Tally> {
        let mut tally = Tally::default();
        for opening in openings {
            for challenger in [1, 2] {
                tally.record(self.play(opening, challenger)?, challenger);
                progress.completed.fetch_add(1, Ordering::Relaxed);
            }
        }
        Ok(tally)
    }
}

/// Caller holds caro-storage's project lock for the whole cycle. No partial
/// trial is persisted or promoted. Cancellation before publication keeps the
/// previous champion; a completed publication is the commit point.
pub fn run_cycle(
    root: &Path,
    rule: Rule,
    nc: bool,
    cancel: &AtomicBool,
    progress: &Progress,
) -> io::Result<State> {
    progress.completed.store(0, Ordering::Relaxed);
    let control = SearchControl {
        cancel,
        deadline: Some(Instant::now() + CYCLE_LIMIT),
    };
    if control.stopped() {
        return Err(stopped());
    }
    let state = load(root, rule, nc);
    if state.attempts == u64::MAX {
        return Err(invalid());
    }
    let candidate = mutate(state.weights, state.attempts);
    let schedule = openings(state.attempts, rule, nc)?;
    let mut arena = Arena {
        rule,
        nc,
        control,
        guard: Guard::new(),
        incumbent: state.weights,
        candidate,
    };
    let screen = arena.stage(&schedule[..SCREEN_PAIRS as usize], progress)?;
    let holdout = if screen.passes(SCREEN_PAIRS, false) {
        Some(arena.stage(&schedule[SCREEN_PAIRS as usize..], progress)?)
    } else {
        None
    };
    let next = state.finish(Trial {
        incumbent: state.weights,
        candidate,
        screen,
        holdout,
    })?;
    arena.check()?;
    save(root, rule, nc, next)?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passing() -> Trial {
        let incumbent = Weights::default();
        Trial {
            incumbent,
            candidate: mutate(incumbent, 0),
            screen: Tally {
                wins_x: 3,
                wins_o: 2,
                losses: 3,
                ..Default::default()
            },
            holdout: Some(Tally {
                wins_x: 5,
                wins_o: 5,
                losses: 6,
                ..Default::default()
            }),
        }
    }

    #[test]
    fn mutation_is_bounded_and_changes_one_weight() {
        let mut w = Weights::default();
        for attempt in 0..1000 {
            let next = mutate(w, attempt);
            assert!(next.valid());
            assert_ne!(w, next);
            assert!(w.attack == next.attack || w.defense == next.defense);
            w = next;
        }
    }

    #[test]
    fn promotion_requires_complete_stages_and_both_colors() {
        let t = passing();
        assert!(t.promoted());
        assert!(!Trial { holdout: None, ..t }.promoted());
        assert!(!Trial {
            holdout: Some(Tally { wins_x: 8, draws: 8, ..Default::default() }),
            ..t
        }.promoted());
        assert!(!Trial {
            holdout: Some(Tally { wins_x: 4, wins_o: 4, losses: 7, ..Default::default() }),
            ..t
        }.promoted());
        let draw = Tally { draws: 16, ..Default::default() };
        assert!(!draw.passes(HOLDOUT_PAIRS, false));
        let t = Tally { wins_x: 4, wins_o: 4, draws: 4, losses: 4 };
        assert!(t.passes(HOLDOUT_PAIRS, true));
    }

    #[test]
    fn paired_openings_are_legal_unique_and_reproducible() {
        for rule in [Rule::Free, Rule::Blocked, Rule::Exact, Rule::Renju] {
            for nc in [false, true] {
                let a = openings(42, rule, nc).unwrap();
                assert_eq!(a, openings(42, rule, nc).unwrap());
                assert_eq!(a.len(), 12);
                assert_eq!(a.iter().map(|o| canonical(&o.moves)).collect::<HashSet<_>>().len(), 12);
                for o in a {
                    let mut b = [0; N * N];
                    for (i, p) in o.moves.into_iter().enumerate() {
                        let side = (i % 2 + 1) as u8;
                        assert!(engine::legal_for(&b, p, side, rule, nc));
                        b[p] = side;
                    }
                }
            }
        }
    }

    #[test]
    fn rejected_trial_keeps_champion_and_corrupt_latest_recovers() {
        let root = std::env::temp_dir().join(crate::id());
        let a = State::default().finish(passing()).unwrap();
        assert_eq!(a.generation, 1);
        save(&root, Rule::Free, false, a).unwrap();
        let b = a.finish(Trial {
            incumbent: a.weights,
            candidate: mutate(a.weights, a.attempts),
            screen: Tally { losses: 8, ..Default::default() },
            holdout: None,
        }).unwrap();
        assert_eq!(b.generation, 1);
        assert_eq!(b.weights, a.weights);
        save(&root, Rule::Free, false, b).unwrap();
        assert_eq!(load(&root, Rule::Free, false), b);
        assert_eq!(load(&root, Rule::Free, true), State::default());
        assert_eq!(load(&root, Rule::Exact, false), State::default());
        let dest = directory(&root, Rule::Free, false).join("slot1.json");
        fs::write(dest, b"broken").unwrap();
        assert_eq!(load(&root, Rule::Free, false), a);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn invalid_state_is_rejected() {
        let a = State::default().finish(passing()).unwrap();
        let mut v = a.encode(Rule::Free, false);
        v["weights"] = json!([99999, 100]);
        assert!(State::decode(&v, Rule::Free, false).is_none());
        let mut v = a.encode(Rule::Free, false);
        v["engine"] = json!("incompatible");
        assert!(State::decode(&v, Rule::Free, false).is_none());
    }

    #[test]
    fn actual_engine_paired_forced_win() {
        // X has four adjacent stones; O has no immediate winning line.
        // Both paired games must finish with X winning regardless of profile.
        let opening = Opening {
            moves: vec![112, 0, 113, 2, 114, 4, 115, 6],
            seed: 42,
        };
        let cancel = AtomicBool::new(false);
        let mut arena = Arena {
            rule: Rule::Free,
            nc: false,
            control: SearchControl {
                cancel: &cancel,
                deadline: Some(Instant::now() + Duration::from_secs(15)),
            },
            guard: Guard::new(),
            incumbent: Weights::default(),
            candidate: mutate(Weights::default(), 0),
        };
        let progress = Progress::default();
        let tally = arena.stage(&[opening], &progress).unwrap();
        assert_eq!(progress.completed(), 2);
        assert_eq!(tally.wins_x, 1);
        assert_eq!(tally.wins_o, 0);
        assert_eq!(tally.losses, 1);
        assert_eq!(tally.draws, 0);
    }

    #[test]
    fn pre_cancel_does_not_publish() {
        let root = std::env::temp_dir().join(crate::id());
        let cancel = AtomicBool::new(true);
        let progress = Progress::default();
        let err = run_cycle(&root, Rule::Free, false, &cancel, &progress).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
        assert_eq!(progress.completed(), 0);
        assert!(!root.exists());
    }
}
