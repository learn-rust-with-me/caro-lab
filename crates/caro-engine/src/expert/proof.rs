//! Selective AND/OR tactical proofs; exhausted search is not a proof.
use super::{
    forced_replies, legal_for, ranked, win, winning_moves, Board, Rule, Scores, SearchControl,
    SearchStyle, Instant, N, PROFILES, THREAT_FLOOR,
};

const THREE_FLOOR: i64 = 7_000;

pub(super) struct Solver<'a> {
    rule: Rule,
    pub(super) attacker: u8,
    control: Option<&'a SearchControl<'a>>,
    deadline: Option<Instant>,
    pub(super) limit: u64,
    pub(super) nodes: u64,
}

impl<'a> Solver<'a> {
    pub(super) fn new(
        rule: Rule,
        attacker: u8,
        control: Option<&'a SearchControl<'a>>,
        deadline: Option<Instant>,
        limit: u64,
    ) -> Self {
        Self {
            rule,
            attacker,
            control,
            deadline,
            limit,
            nodes: 0,
        }
    }

    pub(super) fn stopped(&self) -> bool {
        self.nodes >= self.limit
            || self.control.is_some_and(|c| c.stopped())
            || self.deadline.is_some_and(|d| Instant::now() >= d)
    }

    fn enter(&mut self, plies: u8) -> bool {
        if plies == 0 || self.stopped() {
            return false;
        }
        self.nodes += 1;
        true
    }

    /// OR: find one legal winning continuation.
    pub(super) fn attack(
        &mut self,
        b: &mut Board,
        scores: &mut Scores,
        plies: u8,
        nc: bool,
        allow_three: bool,
    ) -> Option<usize> {
        if !self.enter(plies) {
            return None;
        }
        let side = self.attacker;
        if let Some(p) = winning_moves(b, scores, side, self.rule)
            .into_iter()
            .find(|&p| legal_for(b, p, side, self.rule, nc))
        {
            return Some(p);
        }
        if plies < 3 {
            return None;
        }
        let threats = winning_moves(b, scores, 3 - side, self.rule);
        let floor = if allow_three {
            THREE_FLOOR
        } else {
            THREAT_FLOOR
        };
        let mut moves = if threats.is_empty() {
            (0..N * N)
                .filter(|&p| scores.get(p, side) >= floor && legal_for(b, p, side, self.rule, nc))
                .collect::<Vec<_>>()
        } else {
            forced_replies(b, scores, side, self.rule, nc, &threats)
        };
        moves.sort_unstable_by_key(|&p| {
            (
                std::cmp::Reverse(scores.get(p, side)),
                std::cmp::Reverse(scores.get(p, 3 - side)),
                p,
            )
        });
        for p in moves {
            if self.stopped() {
                return None;
            }
            b[p] = side;
            scores.changed(b, p, self.rule);
            let won =
                win(b, p, side, self.rule) || self.defend(b, scores, plies - 1, allow_three);
            b[p] = 0;
            scores.changed(b, p, self.rule);
            if won {
                return Some(p);
            }
        }
        None
    }

    /// AND: every legal defense must lose. Immediate threats let us
    /// recurse only on verified evasions, after excluding counterwins.
    fn defend(
        &mut self,
        b: &mut Board,
        scores: &mut Scores,
        plies: u8,
        allow_three: bool,
    ) -> bool {
        if plies < 2 || !self.enter(plies) {
            return false;
        }
        let side = 3 - self.attacker;
        if !winning_moves(b, scores, side, self.rule).is_empty() {
            return false;
        }
        let threats = winning_moves(b, scores, self.attacker, self.rule);
        let quiet = threats.is_empty();
        let moves = if quiet {
            if !allow_three || plies < 4 {
                return false;
            }
            // The defender is not required to block the visible three.
            // Include all legal counterattacks and quiet replies.
            ranked(
                b,
                scores,
                side,
                N * N,
                self.rule,
                false,
                SearchStyle {
                    profile: PROFILES[0],
                    seed: 0,
                },
            )
        } else {
            let replies = forced_replies(b, scores, side, self.rule, false, &threats);
            if replies.is_empty() {
                // No legal move is not certified as a win.
                return (0..N * N).any(|p| legal_for(b, p, side, self.rule, false));
            }
            replies
        };
        if moves.is_empty() {
            return false;
        }
        for p in moves {
            if self.stopped() {
                return false;
            }
            b[p] = side;
            scores.changed(b, p, self.rule);
            let proven = self
                .attack(b, scores, plies - 1, false, allow_three && !quiet)
                .is_some();
            b[p] = 0;
            scores.changed(b, p, self.rule);
            if !proven {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expert::pattern_score;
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

    #[test]
    fn vcf_chain_requires_more_than_one_forcing_move() {
        let mut b = position(
            &[(4, 7), (5, 7), (6, 7), (7, 5), (7, 6), (7, 7)],
            &[(3, 7)],
        );
        let original = b;
        let mut scores = Scores::with_patterns(&b, Rule::Free, true);
        let mut solver = Solver::new(Rule::Free, 1, None, None, 2_000);
        assert!(!solver.defend(&mut b, &mut scores, 2, false));
        assert!(solver.defend(&mut b, &mut scores, 4, false));
        assert_eq!(b, original);
        assert_eq!(
            scores.values,
            Scores::with_patterns(&original, Rule::Free, true).values
        );
    }

    #[test]
    fn vct_crossing_threes_checks_every_legal_defense() {
        let mut b = position(
            &[(6, 7), (8, 7), (7, 6), (7, 8), (7, 7)],
            &[(0, 0), (14, 14)],
        );
        let original = b;
        let mut scores = Scores::with_patterns(&b, Rule::Free, true);
        assert!(winning_moves(&b, &scores, 1, Rule::Free).is_empty());
        let mut solver = Solver::new(Rule::Free, 1, None, None, 8_000);
        assert!(!solver.defend(&mut b, &mut scores, 4, false));
        assert!(solver.defend(&mut b, &mut scores, 4, true));
        assert_eq!(b, original);
        assert!(solver.nodes > 200);
    }

    #[test]
    fn defender_counterwin_disproves_a_visible_four() {
        let mut b = position(
            &[(4, 7), (5, 7), (6, 7), (7, 7)],
            &[(0, 1), (1, 1), (2, 1), (3, 1)],
        );
        let mut scores = Scores::with_patterns(&b, Rule::Free, true);
        let mut solver = Solver::new(Rule::Free, 1, None, None, 1_000);
        assert!(!solver.defend(&mut b, &mut scores, 6, true));
    }

    #[test]
    fn forbidden_renju_attack_is_not_proven() {
        let mut b = position(&[(6, 7), (8, 7), (7, 6), (7, 8)], &[]);
        let q = p(7, 7);
        assert!(pattern_score(&b, q, 1, Rule::Renju) >= THREE_FLOOR);
        assert!(!legal_for(&b, q, 1, Rule::Renju, false));
        let mut scores = Scores::with_patterns(&b, Rule::Renju, true);
        let mut solver = Solver::new(Rule::Renju, 1, None, None, 32);
        assert_ne!(solver.attack(&mut b, &mut scores, 5, false, true), Some(q));
    }

    #[test]
    fn exhausted_or_cancelled_proof_is_unknown_and_restores_board() {
        let mut b = position(&[(5, 7), (6, 7), (8, 7)], &[]);
        let original = b;
        let mut scores = Scores::with_patterns(&b, Rule::Free, true);
        let mut solver = Solver::new(Rule::Free, 1, None, None, 1);
        assert!(solver.attack(&mut b, &mut scores, 9, false, true).is_none());
        assert_eq!(solver.nodes, 1);
        assert_eq!(b, original);
        let cancel = AtomicBool::new(true);
        let control = SearchControl {
            cancel: &cancel,
            deadline: None,
        };
        let mut solver = Solver::new(Rule::Free, 1, Some(&control), None, 1_000);
        assert!(solver.attack(&mut b, &mut scores, 9, false, true).is_none());
        assert_eq!(solver.nodes, 0);
    }
}
