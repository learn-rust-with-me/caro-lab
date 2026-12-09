//! Bounded interactive expert search. Batch/self-play keeps its legacy engine.
use super::{
    at, legal_for, next_hash, ranked, score, win, zobrist, Board, Bound, Entry, Rule, Scores,
    SearchControl, SearchStyle, Table, DIR, MAX_ENTRIES, N, PROFILES,
};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

mod proof;

#[cfg(test)]
mod matchup_regression;

const WIN_SCORE: i64 = 10_000_000;
const MATE: i64 = 50_000_000;
const INF: i64 = 100_000_000;
const ROOT_WIDTH: usize = 24;
const INNER_WIDTH: usize = 12;
const THREAT_WIDTH: usize = 6;
const THREAT_FLOOR: i64 = 35_000;
const Q_DEPTH: i8 = 8;

#[derive(Debug, Clone, Copy)]
pub struct ExpertLimits {
    pub max_depth: u8,
    pub max_nodes: u64,
}

impl Default for ExpertLimits {
    fn default() -> Self {
        Self {
            max_depth: 13,
            max_nodes: 200_000,
        }
    }
}

/// Search diagnostics, not a guarantee that the chosen move is optimal.
#[derive(Debug, Default, Clone, Copy)]
pub struct ExpertResult {
    pub best_move: Option<usize>,
    pub completed_depth: u8,
    pub nodes: u64,
    pub tactical_nodes: u64,
    pub proof_nodes: u64,
    pub proven_win: bool,
    pub refuted_root_moves: usize,
    pub table_allocated: bool,
    pub table_bytes: usize,
    pub table_entries: usize,
}

/// Add gap-aware five-cell windows without changing the legacy evaluator.
/// A non-winning pattern must never be mistaken for an immediate legal win.
pub(super) fn pattern_score(b: &Board, p: usize, side: u8, r: Rule) -> i64 {
    let base = score(b, p, side, r);
    if base >= WIN_SCORE {
        return WIN_SCORE;
    }
    let (x, y) = ((p % N) as i32, (p / N) as i32);
    let mut bonus = 0;
    for (dx, dy) in DIR {
        let mut line = [3; 9];
        for (i, cell) in line.iter_mut().enumerate() {
            let k = i as i32 - 4;
            *cell = at(b, x + dx * k, y + dy * k).unwrap_or(3);
        }
        line[4] = side;
        let mut strongest = 0;
        for window in line.windows(5) {
            let own = window.iter().filter(|&&v| v == side).count();
            let empty = window.iter().filter(|&&v| v == 0).count();
            if own + empty == 5 {
                strongest = strongest.max(match own {
                    4 => 55_000,
                    3 => 2_400,
                    2 => 100,
                    _ => 0,
                });
            }
        }
        bonus += strongest;
    }
    (base + bonus).min(WIN_SCORE - 1)
}

fn winning_moves(b: &Board, scores: &Scores, side: u8, r: Rule) -> Vec<usize> {
    (0..N * N)
        .filter(|&p| scores.get(p, side) >= WIN_SCORE && legal_for(b, p, side, r, false))
        .collect()
}

// Adding a defending stone cannot create a new geometric five for the
// opponent. Verify all existing winning squares, not just their occupancy:
// the Blocked rule also permits neutralizing a win by closing its other end.
// In the current Renju contract an exact-five placement takes priority.
fn evades(b: &Board, p: usize, side: u8, r: Rule, threats: &[usize]) -> bool {
    let mut c = *b;
    c[p] = side;
    threats.iter().all(|&q| {
        q == p || score(&c, q, 3 - side, r) < WIN_SCORE || !legal_for(&c, q, 3 - side, r, false)
    })
}

fn forced_replies(
    b: &Board,
    scores: &Scores,
    side: u8,
    r: Rule,
    nc: bool,
    threats: &[usize],
) -> Vec<usize> {
    let mut moves: Vec<_> = (0..N * N)
        .filter(|&p| b[p] == 0 && evades(b, p, side, r, threats) && legal_for(b, p, side, r, nc))
        .collect();
    moves.sort_unstable_by_key(|&p| {
        (
            std::cmp::Reverse(scores.get(p, side) + scores.get(p, 3 - side)),
            p,
        )
    });
    moves
}

fn potential(b: &Board, scores: &Scores, side: u8, r: Rule) -> i64 {
    let mut best = [0; 3];
    for p in 0..N * N {
        let value = scores.get(p, side);
        if value <= best[2] || (r == Rule::Renju && !legal_for(b, p, side, r, false)) {
            continue;
        }
        best[2] = value;
        best.sort_unstable_by(|a, b| b.cmp(a));
    }
    best[0] + best[1] / 2 + best[2] / 4
}

fn evaluate(b: &Board, scores: &Scores, side: u8, r: Rule) -> i64 {
    (potential(b, scores, side, r) - potential(b, scores, 3 - side, r)).clamp(-MATE / 2, MATE / 2)
}

fn mate_value(b: &Board) -> i64 {
    MATE - b.iter().filter(|&&v| v != 0).count() as i64
}

struct Expert<'a> {
    rule: Rule,
    control: Option<&'a SearchControl<'a>>,
    limit: u64,
    nodes: u64,
    tactical_nodes: u64,
    table: Table,
}

impl Expert<'_> {
    fn stopped(&self) -> bool {
        self.nodes >= self.limit || self.control.is_some_and(|c| c.stopped())
    }

    fn visit(
        &mut self,
        b: &mut Board,
        scores: &mut Scores,
        side: u8,
        depth: i8,
        window: (i64, i64),
        key: u64,
    ) -> Option<i64> {
        if self.stopped() {
            return None;
        }
        self.nodes += 1;
        if depth <= 0 {
            self.tactical_nodes += 1;
        }
        if b.iter().all(|&v| v != 0) {
            return Some(0);
        }
        if !winning_moves(b, scores, side, self.rule).is_empty() {
            return Some(mate_value(b) - 1);
        }
        let threats = winning_moves(b, scores, 3 - side, self.rule);
        let forced = !threats.is_empty();
        let (mut alpha, beta) = window;
        let alpha0 = alpha;
        let mut preferred = None;
        if depth > 0 {
            if let Some(e) = self.table.get(key, b, side) {
                preferred = Some(e.best);
                if e.depth == depth as u8 {
                    match e.bound {
                        Bound::Exact => return Some(e.value),
                        Bound::Lower if e.value >= beta => return Some(e.value),
                        Bound::Upper if e.value <= alpha => return Some(e.value),
                        _ => {}
                    }
                }
            }
        }
        let mut moves = if forced {
            let replies = forced_replies(b, scores, side, self.rule, false, &threats);
            if replies.is_empty() {
                let has_legal = (0..N * N).any(|p| legal_for(b, p, side, self.rule, false));
                return Some(if has_legal { -mate_value(b) + 2 } else { 0 });
            }
            replies
        } else if depth <= -Q_DEPTH {
            return Some(evaluate(b, scores, side, self.rule));
        } else {
            let width = if depth <= 0 {
                THREAT_WIDTH
            } else {
                INNER_WIDTH
            };
            ranked(
                b,
                scores,
                side,
                width,
                self.rule,
                false,
                SearchStyle {
                    profile: PROFILES[0],
                    seed: 0,
                },
            )
        };
        if depth <= -Q_DEPTH {
            // Bounded horizon: an available defense is not a proven loss.
            return Some(evaluate(b, scores, side, self.rule));
        }
        if moves.is_empty() {
            return Some(0);
        }
        if let Some(i) = preferred.and_then(|p| moves.iter().position(|&q| q == p)) {
            moves.swap(0, i);
        }
        let quiet_extension = depth <= 0 && !forced;
        let mut best = if quiet_extension {
            evaluate(b, scores, side, self.rule)
        } else {
            -INF
        };
        let mut best_move = moves[0];
        alpha = alpha.max(best);
        if alpha >= beta {
            return Some(best);
        }
        for (i, p) in moves.into_iter().enumerate() {
            if self.stopped() {
                return None;
            }
            if quiet_extension && scores.get(p, side) < THREAT_FLOOR {
                continue;
            }
            b[p] = side;
            scores.changed(b, p, self.rule);
            let value = if win(b, p, side, self.rule) {
                Some(mate_value(b))
            } else if quiet_extension && winning_moves(b, scores, side, self.rule).is_empty() {
                // Not a forcing continuation. The ordinary search handles it.
                b[p] = 0;
                scores.changed(b, p, self.rule);
                continue;
            } else {
                let child_key = next_hash(key, p, side);
                let probe = i != 0 && !quiet_extension;
                let child_window = if probe {
                    (-alpha - 1, -alpha)
                } else {
                    (-beta, -alpha)
                };
                let value = self
                    .visit(b, scores, 3 - side, depth - 1, child_window, child_key)
                    .map(|v| -v);
                if probe && value.is_some_and(|v| v > alpha && v < beta) {
                    self.visit(b, scores, 3 - side, depth - 1, (-beta, -alpha), child_key)
                        .map(|v| -v)
                } else {
                    value
                }
            };
            b[p] = 0;
            scores.changed(b, p, self.rule);
            let value = value?;
            if value > best {
                best = value;
                best_move = p;
            }
            alpha = alpha.max(value);
            if alpha >= beta {
                break;
            }
        }
        if depth > 0 && self.table.len() < MAX_ENTRIES {
            let bound = if best <= alpha0 {
                Bound::Upper
            } else if best >= beta {
                Bound::Lower
            } else {
                Bound::Exact
            };
            self.table.insert(
                key,
                Entry::new(b, side, depth as u8, best, bound, best_move),
            );
        }
        Some(best)
    }
}

/// Iterative deepening with a shared root alpha, previous-best ordering,
/// bounded table and tactical extensions. A deadline returns the last fully
/// completed iteration (or a legal, threat-aware fallback); cancellation
/// returns no move. Limits are capped even if a caller requests more.
pub fn search_expert(
    mut b: Board,
    side: u8,
    r: Rule,
    nc: bool,
    limits: ExpertLimits,
    control: Option<&SearchControl<'_>>,
) -> ExpertResult {
    let mut result = ExpertResult::default();
    if !(1..=2).contains(&side) || control.is_some_and(|c| c.stopped()) {
        return result;
    }
    let mut scores = Scores::with_patterns(&b, r, true);
    let style = SearchStyle {
        profile: PROFILES[0],
        seed: 0,
    };
    let own = winning_moves(&b, &scores, side, r);
    if let Some(&p) = own.first() {
        result.best_move = Some(p);
        return result;
    }
    let mut moves = ranked(&b, &scores, side, ROOT_WIDTH, r, nc, style);
    result.best_move = moves.first().copied();
    if moves.is_empty() || b.iter().all(|&v| v == 0) {
        return result;
    }
    let threats = winning_moves(&b, &scores, 3 - side, r);
    if !threats.is_empty() {
        let replies = forced_replies(&b, &scores, side, r, nc, &threats);
        if replies.is_empty() {
            return result;
        }
        moves = replies;
        result.best_move = moves.first().copied();
        if moves.len() == 1 {
            return result;
        }
    }
    let total_limit = limits.max_nodes.clamp(1, 200_000);
    // Positive tactical proofs only. An exhausted proof never means safe.
    if limits.max_depth >= 5 && total_limit >= 10_000 {
        let proof_cap = (total_limit / 8).min(16_000);
        let now = Instant::now();
        let proof_deadline = control
            .and_then(|c| c.deadline)
            .map(|end| now + (end.saturating_duration_since(now) / 3).min(Duration::from_secs(3)));
        let mut solver = proof::Solver::new(r, side, control, proof_deadline, proof_cap / 2);
        let vcf = solver.attack(&mut b, &mut scores, 17, nc, false);
        solver.limit = proof_cap * 3 / 4;
        let proven = vcf.or_else(|| solver.attack(&mut b, &mut scores, 9, nc, true));
        if let Some(p) = proven {
            result.best_move = Some(p);
            result.proven_win = true;
            result.proof_nodes = solver.nodes;
            result.nodes = solver.nodes;
            if control.is_some_and(|c| c.cancel.load(Ordering::Relaxed)) {
                result.best_move = None;
                result.proven_win = false;
            }
            return result;
        }
        // Discard only positively refuted moves, and only if an
        // unrefuted candidate remains. Unrefuted is not a safety proof.
        let mut unrefuted = Vec::new();
        solver.attacker = 3 - side;
        for &p in &moves {
            solver.limit = (solver.nodes + 512).min(proof_cap);
            if solver.stopped() {
                unrefuted.push(p);
                continue;
            }
            b[p] = side;
            scores.changed(&b, p, r);
            let lost = solver.attack(&mut b, &mut scores, 9, false, false);
            b[p] = 0;
            scores.changed(&b, p, r);
            if lost.is_some() {
                result.refuted_root_moves += 1;
            } else {
                unrefuted.push(p);
            }
        }
        if !unrefuted.is_empty() {
            moves = unrefuted;
            result.best_move = moves.first().copied();
        }
        result.proof_nodes = solver.nodes;
    }
    let key = zobrist(&b, side);
    let limit = total_limit - result.proof_nodes;
    let table = Table::try_new(MAX_ENTRIES.min(limit as usize));
    result.table_allocated = table.is_some();
    let mut search = Expert {
        rule: r,
        control,
        limit,
        nodes: 0,
        tactical_nodes: 0,
        table: table.unwrap_or_default(),
    };
    for depth in 1..=limits.max_depth.clamp(1, 13) {
        if search.stopped() {
            break;
        }
        if let Some(i) = result
            .best_move
            .and_then(|p| moves.iter().position(|&q| q == p))
        {
            moves.swap(0, i);
        }
        let mut alpha = -INF;
        let mut best = moves[0];
        let mut complete = true;
        for (i, &p) in moves.iter().enumerate() {
            if search.stopped() {
                complete = false;
                break;
            }
            b[p] = side;
            scores.changed(&b, p, r);
            let child_key = next_hash(key, p, side);
            let child_window = if i == 0 {
                (-INF, -alpha)
            } else {
                (-alpha - 1, -alpha)
            };
            let mut value = search
                .visit(
                    &mut b,
                    &mut scores,
                    3 - side,
                    depth as i8 - 1,
                    child_window,
                    child_key,
                )
                .map(|v| -v);
            if i != 0 && value.is_some_and(|v| v > alpha) {
                value = search
                    .visit(
                        &mut b,
                        &mut scores,
                        3 - side,
                        depth as i8 - 1,
                        (-INF, -alpha),
                        child_key,
                    )
                    .map(|v| -v);
            }
            b[p] = 0;
            scores.changed(&b, p, r);
            let Some(value) = value else {
                complete = false;
                break;
            };
            if value > alpha {
                alpha = value;
                best = p;
            }
        }
        if !complete {
            break;
        }
        result.best_move = Some(best);
        result.completed_depth = depth;
        if alpha >= MATE - (N * N) as i64 {
            break;
        }
    }
    result.nodes = search.nodes + result.proof_nodes;
    result.tactical_nodes = search.tactical_nodes;
    result.table_bytes = search.table.allocated_bytes();
    result.table_entries = search.table.len();
    if control.is_some_and(|c| c.cancel.load(Ordering::Relaxed)) {
        result.best_move = None;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn p(x: usize, y: usize) -> usize {
        y * N + x
    }

    fn position(black: &[(usize, usize)], white: &[(usize, usize)]) -> Board {
        let mut b = [0; N * N];
        for (stones, side) in [(black, 1), (white, 2)] {
            for &(x, y) in stones {
                b[p(x, y)] = side;
            }
        }
        b
    }

    fn limits() -> ExpertLimits {
        ExpertLimits {
            max_depth: 2,
            max_nodes: 2_000,
        }
    }

    #[test]
    fn gap_aware_score_and_incremental_cache() {
        let mut b = position(&[(5, 7), (6, 7), (8, 7)], &[]);
        let q = p(7, 7);
        let mut scores = Scores::with_patterns(&b, Rule::Free, true);
        assert!(scores.get(q, 1) >= THREAT_FLOOR);
        b[q] = 1;
        scores.changed(&b, q, Rule::Free);
        assert_eq!(
            scores.values,
            Scores::with_patterns(&b, Rule::Free, true).values
        );
        b[q] = 0;
        scores.changed(&b, q, Rule::Free);
        assert_eq!(
            scores.values,
            Scores::with_patterns(&b, Rule::Free, true).values
        );
    }

    #[test]
    fn creates_two_immediate_winning_squares() {
        let mut b = position(&[(5, 7), (6, 7), (8, 7)], &[(2, 2), (3, 2), (2, 3)]);
        let result = search_expert(b, 1, Rule::Free, false, limits(), None);
        let q = result.best_move.expect("legal expert move");
        assert_eq!(q, p(7, 7));
        b[q] = 1;
        let scores = Scores::with_patterns(&b, Rule::Free, true);
        assert_eq!(winning_moves(&b, &scores, 1, Rule::Free).len(), 2);
        assert!(result.completed_depth > 0);
    }

    #[test]
    fn blocked_rule_can_defuse_two_wins_with_one_move() {
        let b = position(&[(4, 7), (5, 7), (6, 7), (7, 7)], &[(9, 7)]);
        let scores = Scores::with_patterns(&b, Rule::Blocked, true);
        let threats = winning_moves(&b, &scores, 1, Rule::Blocked);
        assert_eq!(threats, vec![p(3, 7), p(8, 7)]);
        let replies = forced_replies(&b, &scores, 2, Rule::Blocked, false, &threats);
        assert_eq!(replies, vec![p(3, 7)]);
        let result = search_expert(b, 2, Rule::Blocked, false, limits(), None);
        assert_eq!(result.best_move, Some(p(3, 7)));
    }

    #[test]
    fn renju_overline_is_not_a_winning_candidate() {
        let b = position(&[(3, 7), (4, 7), (5, 7), (7, 7), (8, 7)], &[]);
        let scores = Scores::with_patterns(&b, Rule::Renju, true);
        assert!(!winning_moves(&b, &scores, 1, Rule::Renju).contains(&p(6, 7)));
        let result = search_expert(b, 1, Rule::Renju, false, limits(), None);
        let q = result.best_move.expect("legal expert move");
        assert!(legal_for(&b, q, 1, Rule::Renju, false));
    }

    #[test]
    fn cancelled_and_node_limited_search() {
        let b = position(&[(7, 7)], &[(8, 7)]);
        let cancel = AtomicBool::new(true);
        let control = SearchControl {
            cancel: &cancel,
            deadline: None,
        };
        assert!(
            search_expert(b, 1, Rule::Free, false, limits(), Some(&control))
                .best_move
                .is_none()
        );
        let limited = ExpertLimits {
            max_depth: 9,
            max_nodes: 1,
        };
        let result = search_expert(b, 1, Rule::Free, false, limited, None);
        assert!(result.nodes <= 1);
        assert!(legal_for(
            &b,
            result.best_move.expect("fallback"),
            1,
            Rule::Free,
            false
        ));
    }
}
