//! Regression contract for the existing V14.37 rule semantics.
use caro_core::MoveLegality as L;
use caro_core::{classify_move, legal, legal_for, parse_rule, win, winning_line, Board, Rule, N};

fn board(stones: &[usize], side: u8) -> Board {
    let mut b = [0; N * N];
    for &p in stones {
        b[p] = side;
    }
    b
}

#[test]
fn stable_rule_ids_and_legacy_labels() {
    for (rule, label) in [
        (Rule::Free, "Tự do (>=5)"),
        (Rule::Blocked, "Chặn hai đầu (đúng 5)"),
        (Rule::Exact, "Đúng 5"),
        (Rule::Renju, "Renju thử nghiệm"),
    ] {
        assert_eq!(parse_rule(rule.stable_id()), Some(rule));
        assert_eq!(parse_rule(label), Some(rule));
    }
    assert_eq!(parse_rule("unknown"), None);
}

#[test]
fn placement_diagnostics_and_opening_restriction() {
    let mut b = [0; N * N];
    let center = N * N / 2;
    assert_eq!(
        classify_move(&b, center, 0, Rule::Free, false),
        L::InvalidSide
    );
    assert_eq!(
        classify_move(&b, N * N, 1, Rule::Free, false),
        L::OutOfBounds
    );
    assert_eq!(
        classify_move(&b, center, 1, Rule::Free, true),
        L::OpeningCenterRestricted
    );
    assert!(!legal(&b, center, true));
    assert!(legal_for(&b, center, 1, Rule::Free, false));
    b[0] = 1;
    assert_eq!(classify_move(&b, 0, 2, Rule::Free, true), L::Occupied);
    assert_eq!(classify_move(&b, center, 2, Rule::Free, true), L::Legal);
    assert!(legal(&b, center, true));
}

#[test]
fn blocked_five_versus_free_and_exact() {
    let mut b = board(&[109, 110, 111, 112, 113], 1);
    b[108] = 2;
    b[114] = 2;
    assert!(!win(&b, 111, 1, Rule::Blocked));
    assert!(win(&b, 111, 1, Rule::Free));
    assert!(win(&b, 111, 1, Rule::Exact));
    b[114] = 0;
    assert!(win(&b, 111, 1, Rule::Blocked));
    assert_eq!(
        winning_line(&b, 111, 1, Rule::Blocked),
        vec![109, 110, 111, 112, 113]
    );
}

#[test]
fn board_edge_is_not_an_opponent() {
    let mut b = board(&[0, 1, 2, 3, 4], 2);
    b[5] = 1;
    assert!(win(&b, 0, 2, Rule::Blocked));
    assert!(!win(&b, 5, 2, Rule::Free));
    assert!(!win(&b, N * N, 2, Rule::Free));
}

#[test]
fn overlines_are_rule_and_color_specific() {
    for side in 1..=2 {
        let b = board(&[108, 109, 110, 111, 112, 113], side);
        assert!(win(&b, 111, side, Rule::Free));
        assert!(!win(&b, 111, side, Rule::Blocked));
        assert!(!win(&b, 111, side, Rule::Exact));
        assert_eq!(win(&b, 111, side, Rule::Renju), side == 2);
    }
    let b = board(&[108, 109, 110, 111, 113], 1);
    assert_eq!(
        classify_move(&b, 112, 1, Rule::Renju, false),
        L::RenjuOverline
    );
    assert_eq!(classify_move(&b, 112, 2, Rule::Renju, false), L::Legal);
}

#[test]
fn renju_forbidden_reasons_and_win_priority() {
    for (stones, expected) in [
        (&[109, 110, 111, 67, 82, 97][..], L::RenjuDoubleFour),
        (&[109, 111, 113, 115][..], L::RenjuDoubleFour),
        (&[111, 113, 97, 127][..], L::RenjuDoubleThree),
        (&[109, 110, 111][..], L::Legal),
        (&[108, 109, 110, 111, 37, 52, 67, 82, 97][..], L::Legal),
    ] {
        let b = board(stones, 1);
        assert_eq!(classify_move(&b, 112, 1, Rule::Renju, false), expected);
        assert_eq!(
            legal_for(&b, 112, 1, Rule::Renju, false),
            expected.is_legal()
        );
    }
}

fn transform(p: usize, mirror: bool, rotations: usize) -> usize {
    let (mut x, mut y) = (p % N, p / N);
    if mirror {
        x = N - 1 - x;
    }
    for _ in 0..rotations {
        (x, y) = (N - 1 - y, x);
    }
    y * N + x
}

#[test]
fn forbidden_patterns_preserve_board_symmetry() {
    for (stones, expected) in [
        (&[109, 110, 111, 67, 82, 97][..], L::RenjuDoubleFour),
        (&[111, 113, 97, 127][..], L::RenjuDoubleThree),
        (&[109, 110, 111][..], L::Legal),
    ] {
        for mirror in [false, true] {
            for rotations in 0..4 {
                let mut b = [0; N * N];
                for &p in stones {
                    b[transform(p, mirror, rotations)] = 1;
                }
                let p = transform(112, mirror, rotations);
                assert_eq!(classify_move(&b, p, 1, Rule::Renju, false), expected);
            }
        }
    }
}

#[test]
fn shared_run_predicate_matches_frozen_rules() {
    for side in 1..=2 {
        for stones in 1..=N {
            for blocked in [false, true] {
                assert_eq!(Rule::Free.wins_with_run(stones, blocked, side), stones >= 5);
                assert_eq!(
                    Rule::Blocked.wins_with_run(stones, blocked, side),
                    stones == 5 && !blocked
                );
                assert_eq!(
                    Rule::Exact.wins_with_run(stones, blocked, side),
                    stones == 5
                );
                let expected = if side == 1 { stones == 5 } else { stones >= 5 };
                assert_eq!(Rule::Renju.wins_with_run(stones, blocked, side), expected);
            }
        }
    }
    assert!(!Rule::Free.wins_with_run(5, false, 0));
}
