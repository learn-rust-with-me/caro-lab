use caro_core::{at, DIR};
pub use caro_core::{legal, legal_for, win, winning_line, Board, Rule, N};
pub mod diversity;
pub mod expert;
pub mod certification;
pub mod expert_certification;
mod transposition;
use transposition::{Entry, Table, MAX_ENTRIES};
fn score(b: &Board, p: usize, s: u8, r: Rule) -> i64 {
    let (x, y) = ((p % N) as i32, (p / N) as i32);
    DIR.iter()
        .map(|&(dx, dy)| {
            let (mut n, mut open, mut blocked) = (1, 0, 0);
            for sign in [-1, 1] {
                let mut k = 1;
                while at(b, x + dx * k * sign, y + dy * k * sign) == Some(s) {
                    n += 1;
                    k += 1;
                }
                match at(b, x + dx * k * sign, y + dy * k * sign) {
                    Some(0) => open += 1,
                    Some(v) if v == 3 - s => blocked += 1,
                    _ => {}
                }
            }
            if r.wins_with_run(n, blocked == 2, s) {
                return 10_000_000;
            }
            match (n, open) {
                (4, 2) => 200_000,
                (4, 1) => 20_000,
                (3, 2) => 8_000,
                (3, 1) => 500,
                (2, 2) => 200,
                (2, 1) => 30,
                (1, 2) => 10,
                _ => 0,
            }
        })
        .sum()
}
use crate::diversity::{mix, Profile, PROFILES};
// Cache hypothetical attack scores for empty cells. Legality is always checked
// against the live board, especially for Renju's nonlocal forbidden patterns.
#[derive(Clone)]
struct Scores {
    values: [[i64; N * N]; 2],
    enhanced: bool,
}
impl Scores {
    fn new(b: &Board, r: Rule) -> Self {
        Self::with_patterns(b, r, false)
    }

    fn with_patterns(b: &Board, r: Rule, enhanced: bool) -> Self {
        let mut result = Self {
            values: [[0; N * N]; 2],
            enhanced,
        };
        for p in 0..N * N {
            result.refresh(b, p, r);
        }
        result
    }
    fn refresh(&mut self, b: &Board, p: usize, r: Rule) {
        for side in 1..=2u8 {
            self.values[(side - 1) as usize][p] = if b[p] != 0 {
                0
            } else if self.enhanced {
                expert::pattern_score(b, p, side, r)
            } else {
                score(b, p, side, r)
            };
        }
    }
    fn changed(&mut self, b: &Board, p: usize, r: Rule) {
        self.refresh(b, p, r);
        let (x, y) = ((p % N) as i32, (p / N) as i32);
        for (dx, dy) in DIR {
            for sign in [-1, 1] {
                for k in 1..N as i32 {
                    let (a, c) = (x + dx * k * sign, y + dy * k * sign);
                    if a < 0 || c < 0 || a >= N as i32 || c >= N as i32 {
                        break;
                    }
                    let q = c as usize * N + a as usize;
                    if b[q] == 0 {
                        self.refresh(b, q, r);
                    }
                }
            }
        }
    }
    fn get(&self, p: usize, s: u8) -> i64 {
        self.values[(s - 1) as usize][p]
    }
}
/// Evaluation profile and deterministic tie-breaking seed for one search.
#[derive(Clone, Copy, Debug)]
pub struct SearchStyle {
    pub profile: Profile,
    pub seed: u64,
}

fn ranked(
    b: &Board,
    scores: &Scores,
    s: u8,
    limit: usize,
    r: Rule,
    nc: bool,
    style: SearchStyle,
) -> Vec<usize> {
    let SearchStyle { profile, seed } = style;
    let mut v: Vec<_> = (0..N * N)
        .filter(|&p| legal_for(b, p, s, r, nc))
        .map(|p| {
            let a = scores.get(p, s);
            let d = scores.get(p, 3 - s);
            let center = 14 - ((p % N).abs_diff(7) + (p / N).abs_diff(7)) as i64;
            (
                p,
                a * 11 * profile.attack + d * 10 * profile.defense + center * 100,
            )
        })
        .collect();
    let key = |(p, v): &(usize, i64)| (std::cmp::Reverse(*v), mix(seed ^ *p as u64), *p);
    if limit == 0 {
        return Vec::new();
    }
    if v.len() > limit {
        v.select_nth_unstable_by_key(limit, key);
        v.truncate(limit);
    }
    v.sort_unstable_by_key(key);
    v.into_iter().map(|(p, _)| p).collect()
}
fn candidates(
    b: &Board,
    s: u8,
    limit: usize,
    r: Rule,
    nc: bool,
    profile: Profile,
    seed: u64,
) -> Vec<usize> {
    ranked(
        b,
        &Scores::new(b, r),
        s,
        limit,
        r,
        nc,
        SearchStyle { profile, seed },
    )
}
fn eval(b: &Board, scores: &Scores, s: u8, r: Rule, profile: Profile, seed: u64) -> i64 {
    let style = SearchStyle { profile, seed };
    let a = ranked(b, scores, s, 2, r, false, style)
        .iter()
        .map(|&p| scores.get(p, s))
        .sum::<i64>();
    let d = ranked(b, scores, 3 - s, 2, r, false, style)
        .iter()
        .map(|&p| scores.get(p, 3 - s))
        .sum::<i64>();
    (a * profile.attack - d * profile.defense) / 100
}
// Root-perspective minimax keeps asymmetric evaluation consistent at every depth.
// A table is scoped to one root, rule, profile and seed. Full board verification
// prevents a hash collision from changing the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bound {
    Exact,
    Lower,
    Upper,
}
fn zobrist(b: &Board, s: u8) -> u64 {
    b.iter()
        .enumerate()
        .filter(|(_, v)| **v != 0)
        .fold(mix(1000 + s as u64), |h, (p, v)| {
            h ^ mix((p * 3 + *v as usize) as u64)
        })
}
fn next_hash(key: u64, p: usize, s: u8) -> u64 {
    key ^ mix(1000 + s as u64) ^ mix(1000 + (3 - s) as u64) ^ mix((p * 3 + s as usize) as u64)
}
struct Search<'a> {
    control: Option<&'a SearchControl<'a>>,
    table: Table,
    nodes: u64,
    limit: u64,
    root: u8,
    width: usize,
    r: Rule,
    profile: Profile,
    seed: u64,
}
impl Search<'_> {
    fn visit(
        &mut self,
        b: &mut Board,
        scores: &mut Scores,
        s: u8,
        depth: u8,
        window: (i64, i64),
        key: u64,
    ) -> Option<i64> {
        let (mut alpha, mut beta) = window;
        if self.nodes >= self.limit || self.control.is_some_and(|c| c.stopped()) {
            return None;
        }
        self.nodes += 1;
        if b.iter().all(|&v| v != 0) {
            return Some(0);
        }
        if depth == 0 {
            return Some(
                eval(b, scores, self.root, self.r, self.profile, self.seed)
                    .clamp(-40_000_000, 40_000_000),
            );
        }
        let (a0, b0) = (alpha, beta);
        let mut preferred = None;
        if let Some(e) = self.table.get(key, b, s) {
            preferred = Some(e.best);
            if e.depth == depth {
                match e.bound {
                    Bound::Exact => return Some(e.value),
                    Bound::Lower if e.value >= beta => return Some(e.value),
                    Bound::Upper if e.value <= alpha => return Some(e.value),
                    _ => {}
                }
            }
        }
        let mut moves = ranked(
            b,
            scores,
            s,
            self.width,
            self.r,
            false,
            SearchStyle {
                profile: self.profile,
                seed: self.seed,
            },
        );
        if let Some(i) = preferred.and_then(|p| moves.iter().position(|&q| q == p)) {
            moves.swap(0, i)
        }
        if moves.is_empty() {
            return Some(0);
        }
        let maximizing = s == self.root;
        let mut best = if maximizing {
            -100_000_000
        } else {
            100_000_000
        };
        let mut best_move = moves[0];
        for p in moves {
            b[p] = s;
            scores.changed(b, p, self.r);
            let value = if win(b, p, s, self.r) {
                Some(if maximizing {
                    50_000_000 + depth as i64
                } else {
                    -50_000_000 - depth as i64
                })
            } else {
                self.visit(
                    b,
                    scores,
                    3 - s,
                    depth - 1,
                    (alpha, beta),
                    next_hash(key, p, s),
                )
            };
            b[p] = 0;
            scores.changed(b, p, self.r);
            let v = value?;
            if (maximizing && v > best) || (!maximizing && v < best) {
                best = v;
                best_move = p
            }
            if maximizing {
                alpha = alpha.max(v)
            } else {
                beta = beta.min(v)
            }
            if alpha >= beta {
                break;
            }
        }
        let bound = if best <= a0 {
            Bound::Upper
        } else if best >= b0 {
            Bound::Lower
        } else {
            Bound::Exact
        };
        if self.table.len() < MAX_ENTRIES {
            self.table
                .insert(key, Entry::new(b, s, depth, best, bound, best_move));
        }
        Some(best)
    }
}
pub fn choose(b: Board, s: u8, level: u8, r: Rule, nc: bool) -> Option<usize> {
    choose_profile(b, s, level, r, nc, PROFILES[0], 0)
}
pub struct SearchControl<'a> {
    pub cancel: &'a std::sync::atomic::AtomicBool,
    pub deadline: Option<std::time::Instant>,
}
impl SearchControl<'_> {
    pub fn cancelled(&self) -> bool {
        self.cancel.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn stopped(&self) -> bool {
        self.cancelled()
            || self
                .deadline
                .is_some_and(|d| std::time::Instant::now() >= d)
    }
}
pub fn choose_profile(
    b: Board,
    s: u8,
    level: u8,
    r: Rule,
    nc: bool,
    profile: Profile,
    seed: u64,
) -> Option<usize> {
    choose_controlled(b, s, level, r, nc, SearchStyle { profile, seed }, None)
}
pub fn choose_controlled<'a>(
    mut b: Board,
    s: u8,
    level: u8,
    r: Rule,
    nc: bool,
    style: SearchStyle,
    control: Option<&'a SearchControl<'a>>,
) -> Option<usize> {
    let SearchStyle { profile, seed } = style;
    if control.is_some_and(|c| c.stopped()) {
        return None;
    }
    if !(1..=2).contains(&s) {
        return None;
    }
    for side in [s, 3 - s] {
        let mut wins = vec![];
        for p in 0..N * N {
            if control.is_some_and(SearchControl::cancelled) {
                return None;
            }
            if !legal_for(&b, p, s, r, nc) || !legal_for(&b, p, side, r, nc) {
                continue;
            }
            b[p] = side;
            let w = win(&b, p, side, r);
            b[p] = 0;
            if w {
                wins.push(p)
            }
        }
        if let Some(p) = wins.into_iter().min_by_key(|&p| mix(seed ^ p as u64)) {
            return (!control.is_some_and(SearchControl::cancelled)).then_some(p);
        }
    }
    let moves = candidates(&b, s, if level == 3 { 12 } else { 8 }, r, nc, profile, seed);
    if level == 1 || b.iter().all(|&v| v == 0) {
        return moves
            .first()
            .copied()
            .filter(|_| !control.is_some_and(SearchControl::cancelled));
    }
    let root_key = zobrist(&b, s);
    let mut scores = Scores::new(&b, r);
    let max_depth = if level == 3 { 4 } else { 1 };
    let mut best = moves.first().copied();
    let limit = if level == 3 { 30_000 } else { 2_000 };
    // Do not silently alter deterministic batch choices on allocation failure.
    let table = Table::try_new(MAX_ENTRIES.min(limit as usize))?;
    let mut search = Search {
        control,
        table,
        nodes: 0,
        limit,
        root: s,
        width: if level == 3 { 6 } else { 5 },
        r,
        profile,
        seed,
    };
    for depth in 1..=max_depth {
        if control.is_some_and(|c| c.stopped()) {
            break;
        }
        let mut candidate = None;
        let mut value = -100_000_000;
        let mut complete = true;
        for &p in &moves {
            if control.is_some_and(|c| c.stopped()) {
                complete = false;
                break;
            }
            b[p] = s;
            scores.changed(&b, p, r);
            let v = if win(&b, p, s, r) {
                Some(50_000_000)
            } else {
                search.visit(
                    &mut b,
                    &mut scores,
                    3 - s,
                    depth,
                    (-100_000_000, 100_000_000),
                    next_hash(root_key, p, s),
                )
            };
            b[p] = 0;
            scores.changed(&b, p, r);
            let Some(v) = v else {
                complete = false;
                break;
            };
            if v > value {
                value = v;
                candidate = Some(p)
            }
        }
        if !complete {
            break;
        }
        best = candidate.or(best)
    }
    best.filter(|_| !control.is_some_and(SearchControl::cancelled))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocked() {
        let mut b = [0; N * N];
        b[0] = 2;
        b[6] = 2;
        b[1..6].fill(1);
        assert!(!win(&b, 3, 1, Rule::Blocked));
        assert!(win(&b, 3, 1, Rule::Free));
        b[6] = 0;
        assert!(win(&b, 3, 1, Rule::Blocked));
    }
    #[test]
    fn overline() {
        let mut b = [0; N * N];
        b[0..6].fill(1);
        assert!(win(&b, 5, 1, Rule::Free));
        assert!(!win(&b, 5, 1, Rule::Blocked));
    }
    #[test]
    fn opening() {
        let b = [0; N * N];
        assert_ne!(choose(b, 1, 3, Rule::Free, true), Some(N * N / 2));
        assert!(!legal(&b, N * N / 2, true));
    }
    #[test]
    fn blocks() {
        let mut b = [0; N * N];
        b[0..4].fill(1);
        assert_eq!(choose(b, 2, 3, Rule::Free, false), Some(4));
    }
}

pub fn danger(b: &Board, p: usize, s: u8, r: Rule) -> bool {
    if !legal_for(b, p, s, r, false) {
        return false;
    }
    let mut c = *b;
    c[p] = s;
    win(&c, p, s, r) || score(b, p, s, r) >= 20_000
}
#[cfg(test)]
mod p1_tests {
    use super::*;
    #[test]
    fn exact_overline() {
        let mut b = [0; N * N];
        b[0..6].fill(1);
        assert!(!win(&b, 5, 1, Rule::Exact));
    }
    #[test]
    fn renju_overline() {
        let mut b = [0; N * N];
        for p in [0, 1, 2, 4, 5] {
            b[p] = 1
        }
        assert!(!legal_for(&b, 3, 1, Rule::Renju, false));
        assert!(legal_for(&b, 3, 2, Rule::Renju, false));
    }
    #[test]
    fn heat() {
        let mut b = [0; N * N];
        b[1..5].fill(2);
        assert!(danger(&b, 5, 2, Rule::Free));
    }
}

/// Local ordering score, not a probability or deep-search evaluation.
pub fn review_score(b: &Board, p: usize, s: u8, r: Rule) -> i64 {
    11 * score(b, p, s, r) + 10 * score(b, p, 3 - s, r) + 14
        - ((p % N).abs_diff(7) + (p / N).abs_diff(7)) as i64
}

pub fn review_attack(b: &Board, p: usize, s: u8, r: Rule) -> i64 {
    score(b, p, s, r)
}

#[cfg(test)]
mod v14_tests {
    use super::*;
    #[test]
    fn hash_side_and_cell() {
        let mut b = [0; N * N];
        let h = zobrist(&b, 1);
        assert_ne!(h, zobrist(&b, 2));
        b[112] = 1;
        assert_ne!(h, zobrist(&b, 1));
        b[112] = 0;
        assert_eq!(h, zobrist(&b, 1));
    }
    #[test]
    fn blocked_both_ends() {
        let mut b = [0; N * N];
        b[0] = 2;
        b[6] = 2;
        b[1..6].fill(1);
        assert!(!win(&b, 3, 1, Rule::Blocked));
        assert!(win(&b, 3, 1, Rule::Free));
    }
    #[test]
    fn bot_blocks() {
        let mut b = [0; N * N];
        b[0] = 1;
        b[1..5].fill(2);
        assert_eq!(choose(b, 1, 3, Rule::Free, false), Some(5));
    }
    #[test]
    fn invalid_side() {
        assert!(!legal_for(&[0; N * N], 0, 255, Rule::Free, false));
    }
    #[test]
    fn cancelled_budget_restores_board() {
        let mut b = [0; N * N];
        let before = b;
        let mut s = Search {
            control: None,
            table: Default::default(),
            nodes: 0,
            limit: 1,
            root: 1,
            width: 6,
            r: Rule::Free,
            profile: PROFILES[0],
            seed: 0,
        };
        let mut scores = Scores::new(&b, Rule::Free);
        assert!(s
            .visit(
                &mut b,
                &mut scores,
                1,
                2,
                (-100_000_000, 100_000_000),
                zobrist(&before, 1)
            )
            .is_none());
        assert_eq!(b, before);
        assert_eq!(scores.values, Scores::new(&b, Rule::Free).values);
    }
}

/// Version used to prevent incompatible checkpoint replay.
pub const VERSION_FOR_CHECKPOINT: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod incremental_tests {
    use super::*;
    #[test]
    fn incremental_hash_matches_recompute() {
        let mut b = [0; N * N];
        let mut side = 1;
        let mut h = zobrist(&b, side);
        for p in [112, 113, 97, 127, 98, 99] {
            h = next_hash(h, p, side);
            b[p] = side;
            side = 3 - side;
            assert_eq!(h, zobrist(&b, side));
        }
    }
}

#[cfg(test)]
mod score_cache_tests {
    use super::*;
    #[test]
    fn incremental_scores_match_full_after_make_and_undo() {
        for r in [Rule::Free, Rule::Exact, Rule::Blocked, Rule::Renju] {
            let mut b = [0; N * N];
            let mut scores = Scores::new(&b, r);
            let moves = [112, 113, 97, 127, 98, 99, 0, 224, 14, 210, 111, 110];
            for (i, p) in moves.into_iter().enumerate() {
                b[p] = 1 + (i % 2) as u8;
                scores.changed(&b, p, r);
                assert_eq!(scores.values, Scores::new(&b, r).values);
            }
            for p in moves.into_iter().rev() {
                b[p] = 0;
                scores.changed(&b, p, r);
                assert_eq!(scores.values, Scores::new(&b, r).values);
            }
        }
    }
    #[test]
    fn partial_order_matches_full_sort() {
        let mut b = [0; N * N];
        b[112] = 1;
        b[113] = 2;
        let scores = Scores::new(&b, Rule::Free);
        for seed in [0, 1, 12345] {
            for side in [1, 2] {
                let all = ranked(
                    &b,
                    &scores,
                    side,
                    N * N,
                    Rule::Free,
                    false,
                    SearchStyle {
                        profile: PROFILES[0],
                        seed,
                    },
                );
                for limit in [0, 1, 2, 6, 12, 225] {
                    assert_eq!(
                        ranked(
                            &b,
                            &scores,
                            side,
                            limit,
                            Rule::Free,
                            false,
                            SearchStyle {
                                profile: PROFILES[0],
                                seed
                            }
                        ),
                        all.iter().copied().take(limit).collect::<Vec<_>>()
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod control_tests {
    use super::*;
    #[test]
    fn pre_cancelled_search() {
        let cancel = std::sync::atomic::AtomicBool::new(true);
        let c = SearchControl {
            cancel: &cancel,
            deadline: None,
        };
        assert_eq!(
            choose_controlled(
                [0; N * N],
                1,
                3,
                Rule::Free,
                false,
                SearchStyle {
                    profile: PROFILES[0],
                    seed: 0
                },
                Some(&c)
            ),
            None
        );
    }
}

#[cfg(test)]
mod tt_verification;
