//! Regression evidence from a real, independently replayed Free-rule loss.
//! Board symmetries/color swaps are metamorphic variants, not extra games.
//! The witness refutes historical ply 48, not every move at that root.
use super::*;

fn transcript() -> Vec<usize> {
    let record: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/free_loss_36ec72d.json")).unwrap();
    serde_json::from_value(record["moves"].clone()).unwrap()
}

fn transform(p: usize, symmetry: usize) -> usize {
    let (mut x, mut y) = (p % N, p / N);
    if symmetry >= 4 {
        x = N - 1 - x;
    }
    for _ in 0..symmetry % 4 {
        (x, y) = (N - 1 - y, x);
    }
    y * N + x
}

fn replay(moves: &[usize], plies: usize, symmetry: usize, attacker: u8) -> Board {
    let mut b = [0; N * N];
    for (i, &p) in moves.iter().take(plies).enumerate() {
        let q = transform(p, symmetry);
        let side = if i % 2 == 0 { attacker } else { 3 - attacker };
        assert!(legal_for(&b, q, side, Rule::Free, false));
        b[q] = side;
        assert_eq!(win(&b, q, side, Rule::Free), i + 1 == moves.len());
    }
    b
}

// Reference enumeration checks real rule outcomes instead of score thresholds.
fn oracle_wins(b: &Board, side: u8) -> Vec<usize> {
    (0..N * N)
        .filter(|&p| {
            if !legal_for(b, p, side, Rule::Free, false) {
                return false;
            }
            let mut next = *b;
            next[p] = side;
            win(&next, p, side, Rule::Free)
        })
        .collect()
}

fn oracle_defenses(b: &Board, side: u8) -> Vec<usize> {
    (0..N * N)
        .filter(|&p| {
            if !legal_for(b, p, side, Rule::Free, false) {
                return false;
            }
            let mut next = *b;
            next[p] = side;
            win(&next, p, side, Rule::Free) || oracle_wins(&next, 3 - side).is_empty()
        })
        .collect()
}

fn checked_wins(b: &Board, side: u8) -> Vec<usize> {
    let scores = Scores::with_patterns(b, Rule::Free, true);
    let actual = winning_moves(b, &scores, side, Rule::Free);
    assert_eq!(actual, oracle_wins(b, side));
    actual
}

#[test]
fn archived_game_replays_to_first_win() {
    let moves = transcript();
    assert_eq!(moves.len(), 53);
    assert_eq!(&moves[47..], &[99, 66, 36, 52, 38, 108]);
    for symmetry in 0..8 {
        for attacker in [1, 2] {
            let b = replay(&moves, moves.len(), symmetry, attacker);
            assert!(win(&b, transform(108, symmetry), attacker, Rule::Free));
        }
    }
}

#[test]
fn witnessed_vcf_refutation_in_all_symmetries() {
    let moves = transcript();
    for symmetry in 0..8 {
        for attacker in [1, 2] {
            let defender = 3 - attacker;
            // After the historical defensive move 99, attacker has the turn.
            let b = replay(&moves, 48, symmetry, attacker);
            assert!(checked_wins(&b, attacker).is_empty());
            assert!(checked_wins(&b, defender).is_empty());

            // Move 66 creates precisely one winning reply at 36. Defender
            // has no counterwin, and exhaustive legal enumeration proves
            // 36 is the only defense against immediate loss.
            let b = replay(&moves, 49, symmetry, attacker);
            let threats = checked_wins(&b, attacker);
            let only = vec![transform(36, symmetry)];
            assert_eq!(threats, only);
            assert!(checked_wins(&b, defender).is_empty());
            assert_eq!(oracle_defenses(&b, defender), only);
            let scores = Scores::with_patterns(&b, Rule::Free, true);
            assert_eq!(
                forced_replies(&b, &scores, defender, Rule::Free, false, &threats),
                only
            );

            // After 36, attacker can legally play 52, creating two
            // distinct winning squares. No legal defender move wins or
            // removes both threats. This is a five-ply refutation of 99.
            let b = replay(&moves, 51, symmetry, attacker);
            let mut expected = vec![transform(38, symmetry), transform(108, symmetry)];
            expected.sort_unstable();
            let threats = checked_wins(&b, attacker);
            assert_eq!(threats, expected);
            assert!(checked_wins(&b, defender).is_empty());
            assert!(oracle_defenses(&b, defender).is_empty());
            let scores = Scores::with_patterns(&b, Rule::Free, true);
            assert!(forced_replies(&b, &scores, defender, Rule::Free, false, &threats).is_empty());
        }
    }
}

#[test]
fn expert_respects_unique_defense_and_unavoidable_loss() {
    let moves = transcript();
    let limits = ExpertLimits {
        max_depth: 1,
        max_nodes: 1,
    };
    for symmetry in 0..8 {
        for attacker in [1, 2] {
            let defender = 3 - attacker;
            let b = replay(&moves, 49, symmetry, attacker);
            let result = search_expert(b, defender, Rule::Free, false, limits, None);
            assert_eq!(result.best_move, Some(transform(36, symmetry)));
            assert!(!result.proven_win);

            let b = replay(&moves, 51, symmetry, attacker);
            let result = search_expert(b, defender, Rule::Free, false, limits, None);
            let q = result.best_move.expect("legal move despite forced loss");
            assert!(legal_for(&b, q, defender, Rule::Free, false));
            assert!(!result.proven_win);
        }
    }
}

#[test]
fn bounded_solver_recognizes_archived_five_ply_attack_and_restores_board() {
    let moves = transcript();
    let mut b = replay(&moves, 48, 0, 1);
    let original = b;
    let mut scores = Scores::with_patterns(&b, Rule::Free, true);
    let mut solver = proof::Solver::new(Rule::Free, 1, None, None, 4_000);
    let attack = solver.attack(&mut b, &mut scores, 5, false, false);
    assert!(
        attack.is_some(),
        "known five-ply forcing attack not recognized"
    );
    assert!(solver.nodes <= 4_000);
    assert_eq!(b, original);
    assert_eq!(
        scores.values,
        Scores::with_patterns(&original, Rule::Free, true).values
    );
}
