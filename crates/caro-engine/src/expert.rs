//! Bounded selective tactical search for interactive expert games.
use super::{
    legal_for, next_hash, score, win, zobrist, Board, Bound, Entry, Rule, SearchControl, N,
};
use caro_core::{at, DIR};
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

pub mod proof;
mod threat;

const MATE: i64 = 50_000_000;
const INF: i64 = 100_000_000;
const TABLE_CAP: usize = 32_768;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_depth: u8,
    pub max_nodes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_depth: 15,
            max_nodes: 350_000,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Result {
    pub position: Option<usize>,
    /// Fully completed selective alpha-beta root iterations, including root move.
    pub completed_depth: u8,
    pub nodes: u64,
    /// Length of a verified forcing-four win, when found.
    pub forcing_depth: Option<u8>,
    /// Verified five-ply double-three/fork threat proof (separate from VCF).
    pub threat_depth: Option<u8>,
    /// Certified PNS depth, distinct from selective alpha-beta and VCF/VCT.
    pub pns_depth: Option<u8>,
    pub pns_attempted: bool,
    /// PNS allocations charged against the shared search node cap.
    pub pns_nodes: u64,
    pub pns_verification_checks: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    VcfOnly,
    Expert,
    ExperimentalPns,
}

#[derive(Clone, Copy, Default)]
struct Pattern {
    rank: i64,
    win: bool,
    fours: u8,
    threes: u8,
}

// Every five-cell window containing p, including broken patterns (XX_XX,
// X_XXX, etc). Window counts order candidates; only caro-core certifies wins.
fn pattern(b: &Board, p: usize, s: u8, rule: Rule) -> Pattern {
    if b[p] != 0 {
        return Pattern::default();
    }
    let base = score(b, p, s, rule);
    let mut result = Pattern {
        rank: base,
        win: base >= 10_000_000,
        fours: 0,
        threes: 0,
    };
    let (x, y) = ((p % N) as i32, (p / N) as i32);
    for (dx, dy) in DIR {
        let mut own = 1u16 << 4;
        let mut empty = 0u16;
        for k in -4..=4 {
            if k == 0 {
                continue;
            }
            let bit = 1u16 << (k + 4);
            match at(b, x + dx * k, y + dy * k) {
                Some(v) if v == s => own |= bit,
                Some(0) => empty |= bit,
                _ => {}
            }
        }
        let mut finishing = 0u16;
        let mut three = false;
        for start in 0..5 {
            let mask = 31u16 << start;
            if ((own | empty) & mask) != mask {
                continue;
            }
            match (own & mask).count_ones() {
                4 => finishing |= empty & mask,
                3 => three = true,
                _ => {}
            }
        }
        let count = finishing.count_ones() as u8;
        result.fours += count;
        result.threes += u8::from(three);
        result.rank += i64::from(count) * 90_000 + if three { 9_000 } else { 0 };
    }
    if result.fours >= 2 {
        result.rank += 650_000;
    }
    result
}

#[derive(Clone)]
struct Cache([[Pattern; N * N]; 2]);

impl Cache {
    fn new(b: &Board, rule: Rule) -> Self {
        let mut cache = Self([[Pattern::default(); N * N]; 2]);
        for p in 0..N * N {
            cache.refresh(b, p, rule);
        }
        cache
    }

    fn refresh(&mut self, b: &Board, p: usize, rule: Rule) {
        for side in 1..=2 {
            self.0[side - 1][p] = pattern(b, p, side as u8, rule);
        }
    }

    fn after(&self, b: &Board, p: usize, rule: Rule) -> Self {
        let mut next = self.clone();
        next.refresh(b, p, rule);
        let (x, y) = ((p % N) as i32, (p / N) as i32);
        for (dx, dy) in DIR {
            for sign in [-1, 1] {
                // Five-cell windows reach at most four cells. Beyond that,
                // the contiguous-run score can only change if every intervening
                // cell belongs to the same side (including endpoint blocking).
                let mut bridge = None;
                let mut connected = true;
                for k in 1..N as i32 {
                    if k > 4 && !connected {
                        break;
                    }
                    let (a, c) = (x + dx * k * sign, y + dy * k * sign);
                    let Some(value) = at(b, a, c) else {
                        break;
                    };
                    let q = c as usize * N + a as usize;
                    if value == 0 {
                        next.refresh(b, q, rule);
                        connected = false;
                    } else if let Some(color) = bridge {
                        connected &= color == value;
                    } else {
                        bridge = Some(value);
                    }
                }
            }
        }
        next
    }

    fn get(&self, p: usize, s: u8) -> Pattern {
        self.0[usize::from(s - 1)][p]
    }
}

fn wins_after(b: &Board, p: usize, side: u8, rule: Rule, nc: bool) -> bool {
    if !legal_for(b, p, side, rule, nc) {
        return false;
    }
    let mut next = *b;
    next[p] = side;
    win(&next, p, side, rule)
}

fn wins(b: &Board, cache: &Cache, s: u8, rule: Rule, nc: bool) -> Vec<usize> {
    (0..N * N)
        .filter(|&p| cache.get(p, s).win && wins_after(b, p, s, rule, nc))
        .collect()
}

// Under Blocked, occupying a different endpoint can also neutralize a five.
// Verify every candidate against all current winning cells for this rule.
fn defenses(b: &Board, s: u8, rule: Rule, nc: bool, threats: &[usize]) -> Vec<usize> {
    if threats.is_empty() {
        return vec![];
    }
    if rule != Rule::Blocked {
        return if threats.len() == 1 && legal_for(b, threats[0], s, rule, nc) {
            vec![threats[0]]
        } else {
            vec![]
        };
    }
    (0..N * N)
        .filter(|&p| legal_for(b, p, s, rule, nc))
        .filter(|&p| {
            let mut next = *b;
            next[p] = s;
            threats
                .iter()
                .all(|&q| !wins_after(&next, q, 3 - s, rule, false))
        })
        .collect()
}

fn ranked(
    b: &Board,
    cache: &Cache,
    s: u8,
    rule: Rule,
    nc: bool,
    width: usize,
    only_forcing: bool,
) -> Vec<usize> {
    let mut moves: Vec<_> = (0..N * N)
        .filter(|&p| b[p] == 0)
        .filter(|&p| !only_forcing || cache.get(p, s).fours > 0)
        .collect();
    moves.sort_unstable_by_key(|&p| {
        let center = 14 - ((p % N).abs_diff(7) + (p / N).abs_diff(7)) as i64;
        let value = 12 * cache.get(p, s).rank + 11 * cache.get(p, 3 - s).rank + center * 100;
        (std::cmp::Reverse(value), p)
    });
    let mut result = Vec::new();
    for p in moves {
        if result.len() >= width && cache.get(p, s).fours == 0 && cache.get(p, 3 - s).fours == 0 {
            continue;
        }
        if legal_for(b, p, s, rule, nc) {
            result.push(p);
        }
    }
    result
}

fn evaluate(cache: &Cache, root: u8) -> i64 {
    let best_two = |side| {
        let (mut first, mut second) = (0, 0);
        for p in 0..N * N {
            let rank = cache.get(p, side).rank;
            if rank >= first {
                second = first;
                first = rank;
            } else if rank > second {
                second = rank;
            }
        }
        first + second / 2
    };
    (best_two(root) - best_two(3 - root)).clamp(-20_000_000, 20_000_000)
}

struct Expert<'a> {
    root: u8,
    rule: Rule,
    control: Option<&'a SearchControl<'a>>,
    max_nodes: u64,
    nodes: u64,
    proof_left: u64,
    table: HashMap<u64, Entry>,
}

impl Expert<'_> {
    fn stopped(&self) -> bool {
        self.nodes >= self.max_nodes || self.control.is_some_and(|c| c.stopped())
    }

    fn enter(&mut self) -> bool {
        if self.stopped() {
            return false;
        }
        self.nodes += 1;
        true
    }

    // Conservative VCF: a move must create actual winning cells. Check the
    // defender's immediate win and every legal way of neutralizing the threat.
    // A missing proof is unknown, not a losing verdict.
    fn forcing(
        &mut self,
        b: &Board,
        cache: &Cache,
        nc: bool,
        remaining: u8,
    ) -> Option<(usize, u8)> {
        if remaining == 0 || self.proof_left == 0 || !self.enter() {
            return None;
        }
        self.proof_left -= 1;
        let s = self.root;
        let r = self.rule;
        if let Some(&p) = wins(b, cache, s, r, nc).first() {
            return Some((p, 1));
        }
        if remaining < 3 {
            return None;
        }
        let enemy = wins(b, cache, 3 - s, r, nc);
        let moves = if enemy.is_empty() {
            ranked(b, cache, s, r, nc, N * N, true)
        } else {
            defenses(b, s, r, nc, &enemy)
        };
        for p in moves {
            if self.proof_left == 0 || self.stopped() {
                return None;
            }
            if cache.get(p, s).fours == 0 {
                continue;
            }
            self.proof_left -= 1;
            if !self.enter() {
                return None;
            }
            let mut next = *b;
            next[p] = s;
            let updated = cache.after(&next, p, r);
            if !wins(&next, &updated, 3 - s, r, false).is_empty() {
                continue;
            }
            let threat = wins(&next, &updated, s, r, false);
            if threat.is_empty() {
                continue;
            }
            let replies = defenses(&next, 3 - s, r, false, &threat);
            if replies.is_empty() {
                if (0..N * N).any(|q| legal_for(&next, q, 3 - s, r, false)) {
                    return Some((p, 3));
                }
                continue;
            }
            let mut longest = 0;
            let mut proved = true;
            for q in replies {
                let mut child = next;
                child[q] = 3 - s;
                let reply_cache = updated.after(&child, q, r);
                if let Some((_, length)) = self.forcing(&child, &reply_cache, false, remaining - 2)
                {
                    longest = longest.max(length);
                } else {
                    proved = false;
                    break;
                }
            }
            if proved {
                return Some((p, longest + 2));
            }
        }
        None
    }

    fn visit(
        &mut self,
        b: &Board,
        cache: &Cache,
        side: u8,
        depth_and_ply: (u8, u8),
        window: (i64, i64),
        key: u64,
    ) -> Option<i64> {
        let (depth, ply) = depth_and_ply;
        if !self.enter() {
            return None;
        }
        if b.iter().all(|&v| v != 0) {
            return Some(0);
        }
        if depth == 0 {
            // Horizon safety: if the side to move can win next, its opponent
            // cannot use a static attack score to hide that threat. This is a
            // bounded heuristic, not a searched additional ply or mate proof.
            if !wins(b, cache, side, self.rule, false).is_empty() {
                return Some(if side == self.root {
                    30_000_000
                } else {
                    -30_000_000
                });
            }
            return Some(evaluate(cache, self.root));
        }
        let maximizing = side == self.root;
        let signed_mate = |n: u8| {
            if maximizing {
                MATE - i64::from(n)
            } else {
                -MATE + i64::from(n)
            }
        };
        if !wins(b, cache, side, self.rule, false).is_empty() {
            return Some(signed_mate(ply + 1));
        }
        let (mut alpha, mut beta) = window;
        let (a0, b0) = window;
        let mut preferred = None;
        if let Some(e) = self
            .table
            .get(&key)
            .filter(|e| e.board == *b && e.side == side)
        {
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
        let enemy = wins(b, cache, 3 - side, self.rule, false);
        let width = if depth >= 6 { 4 } else { 6 };
        let mut moves = if enemy.is_empty() {
            ranked(b, cache, side, self.rule, false, width, false)
        } else {
            let replies = defenses(b, side, self.rule, false, &enemy);
            if replies.is_empty() {
                if !(0..N * N).any(|p| legal_for(b, p, side, self.rule, false)) {
                    return Some(0);
                }
                if depth >= 2 {
                    return Some(-signed_mate(ply + 2));
                }
                ranked(b, cache, side, self.rule, false, width, false)
            } else {
                replies
            }
        };
        if let Some(i) = preferred.and_then(|p| moves.iter().position(|&q| q == p)) {
            moves.swap(0, i);
        }
        let Some(&first) = moves.first() else {
            return Some(0);
        };
        let mut best_move = first;
        let mut best = if maximizing { -INF } else { INF };
        for p in moves {
            if self.stopped() {
                return None;
            }
            let mut child = *b;
            child[p] = side;
            let updated = cache.after(&child, p, self.rule);
            let value = if win(&child, p, side, self.rule) {
                signed_mate(ply + 1)
            } else {
                self.visit(
                    &child,
                    &updated,
                    3 - side,
                    (depth - 1, ply + 1),
                    (alpha, beta),
                    next_hash(key, p, side),
                )?
            };
            if (maximizing && value > best) || (!maximizing && value < best) {
                best = value;
                best_move = p;
            }
            if maximizing {
                alpha = alpha.max(value);
            } else {
                beta = beta.min(value);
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
        if self.table.len() < TABLE_CAP || self.table.contains_key(&key) {
            self.table.insert(
                key,
                Entry {
                    board: *b,
                    side,
                    depth,
                    value: best,
                    bound,
                    best: best_move,
                },
            );
        }
        Some(best)
    }
}

/// Maximum 15 ply, including the root placement. Quiet positions are selective;
/// the achieved depth depends on the supplied time/node budget.
pub fn choose(
    b: Board,
    side: u8,
    rule: Rule,
    nc: bool,
    limits: Limits,
    control: Option<&SearchControl<'_>>,
) -> Result {
    choose_impl(b, side, rule, nc, limits, control, Mode::Expert)
}

/// Opt-in experiment. Keep the normal expert fallback and only select
/// a PNS move after independent certificate verification.
pub fn choose_with_pns(
    b: Board,
    side: u8,
    rule: Rule,
    nc: bool,
    limits: Limits,
    control: Option<&SearchControl<'_>>,
) -> Result {
    choose_impl(b, side, rule, nc, limits, control, Mode::ExperimentalPns)
}

/// Ablation baseline: previous expert search, without the double-three proof.
pub fn choose_vcf_only(
    b: Board,
    side: u8,
    rule: Rule,
    nc: bool,
    limits: Limits,
    control: Option<&SearchControl<'_>>,
) -> Result {
    choose_impl(b, side, rule, nc, limits, control, Mode::VcfOnly)
}

// Run at most once after a completed alpha-beta iteration. A failed
// local proof never discards the existing legal fallback.
fn run_pns(
    search: &mut Expert<'_>,
    b: &Board,
    cache: &Cache,
    nc: bool,
    depth_limit: u8,
) -> Option<proof::Result> {
    if depth_limit < 5 || !matches!(search.rule, Rule::Free | Rule::Exact) || search.stopped() {
        return None;
    }
    let cap = (search.max_nodes.saturating_sub(search.nodes) / 5).min(8_192);
    if cap < 512 {
        return None;
    }
    let tactical = (0..N * N).any(|p| {
        let pattern = cache.get(p, search.root);
        (pattern.fours > 0 || pattern.threes >= 2)
            && legal_for(b, p, search.root, search.rule, nc)
    });
    if !tactical {
        return None;
    }
    let now = Instant::now();
    let deadline = search.control.and_then(|c| c.deadline).map(|end| {
        now + (end.saturating_duration_since(now) / 8).min(Duration::from_millis(250))
    });
    if deadline.is_some_and(|d| d.saturating_duration_since(now) < Duration::from_millis(2)) {
        return None;
    }
    let local_cancel = AtomicBool::new(false);
    let control = SearchControl {
        cancel: search.control.map_or(&local_cancel, |c| c.cancel),
        deadline,
    };
    let result = proof::solve(
        *b,
        search.root,
        search.rule,
        nc,
        proof::Limits {
            max_depth: depth_limit,
            max_nodes: cap as usize,
        },
        Some(&control),
    );
    // Separate accounting units: PNS tree allocations plus normal visits.
    // Certificate checks have their own bounded verifier budget.
    search.nodes += result.nodes as u64;
    Some(result)
}

fn choose_impl(
    b: Board,
    side: u8,
    rule: Rule,
    nc: bool,
    limits: Limits,
    control: Option<&SearchControl<'_>>,
    mode: Mode,
) -> Result {
    if !(1..=2).contains(&side) || control.is_some_and(|c| c.stopped()) {
        return Result::default();
    }
    let cache = Cache::new(&b, rule);
    if let Some(&p) = wins(&b, &cache, side, rule, nc).first() {
        return Result {
            position: Some(p),
            forcing_depth: Some(1),
            ..Result::default()
        };
    }
    let enemy = wins(&b, &cache, 3 - side, rule, nc);
    let mut moves = if enemy.is_empty() {
        ranked(&b, &cache, side, rule, nc, 16, false)
    } else {
        let replies = defenses(&b, side, rule, nc, &enemy);
        if replies.is_empty() {
            ranked(&b, &cache, side, rule, nc, 16, false)
        } else {
            replies
        }
    };
    let mut result = Result {
        position: moves.first().copied(),
        ..Result::default()
    };
    if moves.is_empty() || b.iter().all(|&v| v == 0) {
        return result;
    }
    let depth_limit = limits.max_depth.clamp(1, 15);
    let mut search = Expert {
        root: side,
        rule,
        control,
        max_nodes: limits.max_nodes,
        nodes: 0,
        proof_left: (limits.max_nodes / 10).min(1_500),
        table: HashMap::new(),
    };
    if let Some((p, length)) = search.forcing(&b, &cache, nc, depth_limit) {
        result.position = Some(p);
        result.forcing_depth = Some(length);
        result.nodes = search.nodes;
        return result;
    }
    if mode != Mode::VcfOnly {
        if let Some(p) = threat::find(&mut search, &b, &cache, nc, depth_limit) {
            result.position = Some(p);
            result.threat_depth = Some(5);
            result.nodes = search.nodes;
            return result;
        }
    }
    let key = zobrist(&b, side);
    for depth in 1..=depth_limit {
        if search.stopped() {
            break;
        }
        let mut value = -INF;
        let mut best = None;
        let mut complete = true;
        for &p in &moves {
            if search.stopped() {
                complete = false;
                break;
            }
            let mut child = b;
            child[p] = side;
            let updated = cache.after(&child, p, rule);
            let Some(v) = search.visit(
                &child,
                &updated,
                3 - side,
                (depth - 1, 1),
                (value, INF),
                next_hash(key, p, side),
            ) else {
                complete = false;
                break;
            };
            if v > value {
                value = v;
                best = Some(p);
            }
        }
        if !complete {
            break;
        }
        if let Some(p) = best {
            result.position = Some(p);
            result.completed_depth = depth;
            if let Some(i) = moves.iter().position(|&q| q == p) {
                moves.swap(0, i);
            }
        }
        if depth == 2 && mode == Mode::ExperimentalPns {
            if let Some(pns) = run_pns(&mut search, &b, &cache, nc, depth_limit) {
                result.pns_attempted = true;
                result.pns_nodes = pns.nodes as u64;
                result.pns_verification_checks = pns.verification_checks;
                if let (Some(p), Some(proven_depth), Some(_)) =
                    (pns.position, pns.proven_depth, pns.certificate)
                {
                    if legal_for(&b, p, side, rule, nc) {
                        result.position = Some(p);
                        result.pns_depth = Some(proven_depth);
                        break;
                    }
                }
            }
        }
    }
    result.nodes = search.nodes;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn quick() -> Limits {
        Limits {
            max_depth: 4,
            max_nodes: 2_000,
        }
    }

    #[test]
    fn win_before_block() {
        let mut b = [0; N * N];
        b[0..4].fill(1);
        b[15..19].fill(2);
        let result = choose(b, 1, Rule::Free, false, quick(), None);
        assert_eq!(result.position, Some(4));
        assert_eq!(result.forcing_depth, Some(1));
    }

    #[test]
    fn blocks_single_gap_even_with_zero_budget() {
        let mut b = [0; N * N];
        for p in [0, 1, 3, 4] {
            b[p] = 2;
        }
        let result = choose(
            b,
            1,
            Rule::Free,
            false,
            Limits {
                max_depth: 15,
                max_nodes: 0,
            },
            None,
        );
        assert_eq!(result.position, Some(2));
        assert_eq!(result.completed_depth, 0);
    }

    #[test]
    fn broken_four_is_ranked_and_verified() {
        let mut b = [0; N * N];
        for p in [107, 108, 110] {
            b[p] = 1;
        }
        assert!(pattern(&b, 111, 1, Rule::Free).fours > 0);
        b[111] = 1;
        let cache = Cache::new(&b, Rule::Free);
        assert!(wins(&b, &cache, 1, Rule::Free, false).contains(&109));
    }

    #[test]
    fn finds_proven_open_four() {
        let mut b = [0; N * N];
        b[110..113].fill(1);
        b[95] = 2;
        let result = choose(b, 1, Rule::Free, false, quick(), None);
        assert_eq!(result.forcing_depth, Some(3));
        assert!([109, 113].contains(&result.position.unwrap()));
    }

    #[test]
    fn blocked_endpoint_defense_is_considered() {
        let mut b = [0; N * N];
        b[0] = 1;
        b[1..5].fill(2);
        let cache = Cache::new(&b, Rule::Blocked);
        let threats = wins(&b, &cache, 2, Rule::Blocked, false);
        assert_eq!(threats, vec![5]);
        let replies = defenses(&b, 1, Rule::Blocked, false, &threats);
        assert!(replies.contains(&5));
        assert!(replies.contains(&6));
    }

    #[test]
    fn renju_forbidden_overline_not_selected() {
        let mut b = [0; N * N];
        for p in [0, 1, 2, 4, 5] {
            b[p] = 1;
        }
        let result = choose(
            b,
            1,
            Rule::Renju,
            false,
            Limits {
                max_depth: 1,
                max_nodes: 32,
            },
            None,
        );
        let p = result.position.unwrap();
        assert_ne!(p, 3);
        assert!(legal_for(&b, p, 1, Rule::Renju, false));
    }

    #[test]
    fn cached_patterns_match_fresh() {
        let mut b = [0; N * N];
        let mut c = Cache::new(&b, Rule::Free);
        for (i, p) in [112, 111, 97, 127, 98, 99, 0, 224].into_iter().enumerate() {
            b[p] = (i % 2 + 1) as u8;
            c = c.after(&b, p, Rule::Free);
            let fresh = Cache::new(&b, Rule::Free);
            for s in [1, 2] {
                for q in 0..N * N {
                    let a = c.get(q, s);
                    let f = fresh.get(q, s);
                    assert_eq!(
                        (a.rank, a.win, a.fours, a.threes),
                        (f.rank, f.win, f.fours, f.threes)
                    );
                }
            }
        }
    }

    #[test]
    fn bounded_cache_matches_full_scan_across_rules() {
        let verify = |b: &Board, p: usize, side: u8, rule: Rule| {
            let mut child = *b;
            child[p] = side;
            let cached = Cache::new(b, rule).after(&child, p, rule);
            let fresh = Cache::new(&child, rule);
            for color in [1, 2] {
                for q in 0..N * N {
                    let a = cached.get(q, color);
                    let f = fresh.get(q, color);
                    assert_eq!(
                        (a.rank, a.win, a.fours, a.threes),
                        (f.rank, f.win, f.fours, f.threes),
                        "rule={rule:?} p={p} q={q} side={side}"
                    );
                }
            }
        };
        for rule in [Rule::Free, Rule::Exact, Rule::Blocked, Rule::Renju] {
            // A distant placement can turn a five into an overline or close
            // an endpoint. Do not prune a uniform occupied bridge.
            for color in [1, 2] {
                let mut b = [0; N * N];
                b[1..5].fill(color);
                b[6] = 3 - color;
                verify(&b, 0, color, rule);
                verify(&b, 0, 3 - color, rule);
            }
            let mut seed = 0x2f91_7a01_u64;
            for _ in 0..40 {
                let mut b = [0; N * N];
                for _ in 0..80 {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    let p = (seed >> 32) as usize % (N * N);
                    if b[p] == 0 {
                        b[p] = 1 + ((seed >> 24) & 1) as u8;
                    }
                }
                for p in (0..N * N).filter(|&p| b[p] == 0).step_by(19) {
                    verify(&b, p, 1, rule);
                    verify(&b, p, 2, rule);
                }
            }
        }
    }

    #[test]
    fn bounded_pns_stage_returns_only_certified_wins() {
        let mut b = [0; N * N];
        for p in [111, 113, 97, 127] {
            b[p] = 1;
        }
        for p in [0, 14, 210, 224] {
            b[p] = 2;
        }
        let cache = Cache::new(&b, Rule::Free);
        let mut search = Expert {
            root: 1,
            rule: Rule::Free,
            control: None,
            max_nodes: 40_960,
            nodes: 0,
            proof_left: 0,
            table: HashMap::new(),
        };
        let r = run_pns(&mut search, &b, &cache, false, 15).expect("attempt");
        assert_eq!(r.proven_depth, Some(5));
        assert!(r.certificate.is_some());
        assert!(r.verification_checks > 0);
        assert_eq!(search.nodes, r.nodes as u64);
        assert!(search.nodes <= 8_192);
        search.max_nodes = search.nodes + 100;
        assert!(run_pns(&mut search, &b, &cache, false, 15).is_none());
        search.max_nodes = 40_960;
        search.rule = Rule::Blocked;
        assert!(run_pns(&mut search, &b, &cache, false, 15).is_none());
    }

    #[test]
    fn pns_opt_in_preserves_unsupported_rule_and_legal_fallback() {
        let mut b = [0; N * N];
        b[112] = 1;
        b[113] = 2;
        b[97] = 1;
        b[127] = 2;
        let limits = Limits {
            max_depth: 15,
            max_nodes: 800,
        };
        let baseline = choose(b, 1, Rule::Blocked, false, limits, None);
        let experiment = choose_with_pns(b, 1, Rule::Blocked, false, limits, None);
        assert_eq!(baseline.position, experiment.position);
        assert_eq!(baseline.completed_depth, experiment.completed_depth);
        assert_eq!(baseline.nodes, experiment.nodes);
        assert!(!experiment.pns_attempted);
        let experiment = choose_with_pns(b, 1, Rule::Free, false, limits, None);
        assert!(legal_for(
            &b,
            experiment.position.expect("legal fallback"),
            1,
            Rule::Free,
            false
        ));
        assert!(experiment.nodes <= limits.max_nodes);
        assert!(!experiment.pns_attempted);
    }

    #[test]
    fn node_only_search_is_repeatable() {
        let mut b = [0; N * N];
        for (i, p) in [112, 113, 97, 127, 99, 98].into_iter().enumerate() {
            b[p] = (i % 2 + 1) as u8;
        }
        let limits = Limits {
            max_depth: 15,
            max_nodes: 800,
        };
        let a = choose(b, 1, Rule::Free, false, limits, None);
        let b = choose(b, 1, Rule::Free, false, limits, None);
        assert_eq!(
            (
                a.position,
                a.completed_depth,
                a.nodes,
                a.forcing_depth,
                a.threat_depth
            ),
            (
                b.position,
                b.completed_depth,
                b.nodes,
                b.forcing_depth,
                b.threat_depth
            )
        );
        assert!(a.nodes <= limits.max_nodes);
    }

    #[test]
    fn double_four_fork_has_two_independent_winning_cells() {
        let mut b = [0; N * N];
        for p in [110, 111, 113, 82, 97, 127] {
            b[p] = 1;
        }
        assert!(pattern(&b, 112, 1, Rule::Free).fours >= 2);
        assert!(legal_for(&b, 112, 1, Rule::Exact, false));
        assert!(!legal_for(&b, 112, 1, Rule::Renju, false));
        b[112] = 1;
        let cache = Cache::new(&b, Rule::Exact);
        let threats = wins(&b, &cache, 1, Rule::Exact, false);
        assert!(threats.contains(&109) && threats.contains(&142));
        assert!(defenses(&b, 2, Rule::Exact, false, &threats).is_empty());
    }

    #[test]
    fn horizon_detects_legal_broken_four_win() {
        let mut b = [0; N * N];
        for p in [0, 1, 3, 4] {
            b[p] = 2;
        }
        let cache = Cache::new(&b, Rule::Free);
        let mut search = Expert {
            root: 1,
            rule: Rule::Free,
            control: None,
            max_nodes: 2,
            nodes: 0,
            proof_left: 0,
            table: HashMap::new(),
        };
        assert_eq!(
            search.visit(&b, &cache, 2, (0, 1), (-INF, INF), zobrist(&b, 2)),
            Some(-30_000_000)
        );
    }

    #[test]
    fn cancellation_and_bounded_depth() {
        use std::sync::atomic::AtomicBool;
        let cancel = AtomicBool::new(true);
        let control = SearchControl {
            cancel: &cancel,
            deadline: None,
        };
        assert_eq!(
            choose([0; N * N], 1, Rule::Free, false, quick(), Some(&control)).position,
            None
        );
        let mut b = [0; N * N];
        b[112] = 1;
        b[113] = 2;
        let result = choose(
            b,
            1,
            Rule::Free,
            false,
            Limits {
                max_depth: 15,
                max_nodes: 50,
            },
            None,
        );
        assert!(legal_for(
            &b,
            result.position.unwrap(),
            1,
            Rule::Free,
            false
        ));
        assert!(result.nodes <= 50 && result.completed_depth <= 15);
        assert!(result.completed_depth >= 1);
    }
}
