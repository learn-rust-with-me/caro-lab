//! Hand-labelled edge cases for the current experimental rules contract.
//! These fixtures do not establish full tournament/RIF conformance.
use caro_core::swap2::{actor, after_placement, choose_color, valid_phase};
use caro_core::{classify_move, Board, MoveLegality, Rule, N};

fn point(x: usize, y: usize) -> usize {
    assert!(x < N && y < N);
    y * N + x
}

fn position(black: &[(usize, usize)], white: &[(usize, usize)]) -> Board {
    let mut b = [0; N * N];
    for (stones, side) in [(black, 1), (white, 2)] {
        for &(x, y) in stones {
            let p = point(x, y);
            assert_eq!(b[p], 0, "overlapping fixture stones");
            b[p] = side;
        }
    }
    b
}

fn expect_black(b: &Board, p: usize, expected: MoveLegality) {
    let original = *b;
    assert_eq!(classify_move(b, p, 1, Rule::Renju, false), expected);
    assert_eq!(
        caro_core::legal_for(b, p, 1, Rule::Renju, false),
        expected.is_legal()
    );
    assert_eq!(*b, original, "legality must not mutate the board");
    assert_eq!(
        classify_move(b, p, 2, Rule::Renju, false),
        MoveLegality::Legal
    );
}

#[test]
fn opponent_blocked_three_does_not_create_double_three() {
    let b = position(&[(6, 7), (8, 7), (7, 6), (7, 8)], &[(5, 7)]);
    expect_black(&b, point(7, 7), MoveLegality::Legal);
    let mut unblocked = b;
    unblocked[point(5, 7)] = 0;
    expect_black(&unblocked, point(7, 7), MoveLegality::RenjuDoubleThree);
}

#[test]
fn edge_three_does_not_create_double_three() {
    let b = position(&[(0, 7), (2, 7), (1, 6), (1, 8)], &[]);
    expect_black(&b, point(1, 7), MoveLegality::Legal);
}

#[test]
fn broken_three_can_create_double_three() {
    let b = position(&[(5, 7), (8, 7), (7, 6), (7, 8)], &[]);
    expect_black(&b, point(7, 7), MoveLegality::RenjuDoubleThree);
}

#[test]
fn three_extension_forbidden_by_overline_is_not_counted() {
    // After the center move, extending horizontally at (5, 7) would
    // form a straight four but simultaneously create a vertical six.
    // The other extension at (9, 7) has a white stone behind it.
    let b = position(
        &[
            (6, 7),
            (8, 7),
            (7, 6),
            (7, 8),
            (5, 4),
            (5, 5),
            (5, 6),
            (5, 8),
            (5, 9),
        ],
        &[(10, 7)],
    );
    let p = point(7, 7);
    expect_black(&b, p, MoveLegality::Legal);
    let mut placed = b;
    placed[p] = 1;
    expect_black(&placed, point(5, 7), MoveLegality::RenjuOverline);
}

#[test]
fn four_whose_only_completion_is_an_overline_is_not_counted() {
    // Horizontal completion at (8, 7) would make six, while the
    // opposite end is occupied by white. The vertical four is genuine.
    let b = position(
        &[(4, 7), (5, 7), (6, 7), (9, 7), (7, 4), (7, 5), (7, 6)],
        &[(3, 7)],
    );
    let p = point(7, 7);
    expect_black(&b, p, MoveLegality::Legal);
    let mut placed = b;
    placed[p] = 1;
    expect_black(&placed, point(8, 7), MoveLegality::RenjuOverline);
}

#[test]
fn open_four_with_two_winning_ends_is_counted_once() {
    let b = position(&[(4, 7), (5, 7), (6, 7)], &[]);
    let p = point(7, 7);
    expect_black(&b, p, MoveLegality::Legal);
    let mut placed = b;
    placed[p] = 1;
    for q in [point(3, 7), point(8, 7)] {
        expect_black(&placed, q, MoveLegality::Legal);
        let mut won = placed;
        won[q] = 1;
        assert!(caro_core::win(&won, q, 1, Rule::Renju));
    }
}

#[test]
fn real_double_four_in_crossing_and_single_directions() {
    let crossing = position(
        &[(4, 7), (5, 7), (6, 7), (7, 4), (7, 5), (7, 6)],
        &[],
    );
    let same_line = position(&[(4, 7), (6, 7), (8, 7), (10, 7)], &[]);
    for b in [crossing, same_line] {
        expect_black(&b, point(7, 7), MoveLegality::RenjuDoubleFour);
    }
}

#[test]
fn exact_five_takes_priority_over_crossing_overline() {
    let b = position(&[(7, 2), (7, 3), (7, 4), (7, 5), (7, 6)], &[]);
    let p = point(7, 7);
    expect_black(&b, p, MoveLegality::RenjuOverline);
    let mut crossing = b;
    for x in 3..7 {
        crossing[point(x, 7)] = 1;
    }
    expect_black(&crossing, p, MoveLegality::Legal);
    crossing[p] = 1;
    assert!(caro_core::win(&crossing, p, 1, Rule::Renju));
}

#[test]
fn swap2_valid_phase_matrix_preserves_checkpoint_values() {
    // The helper validates phase/ply consistency, not board capacity.
    let expected = [
        [true, true, true, false, false, false, false],
        [false, false, false, true, false, false, false],
        [false, false, false, true, true, false, false],
        [false, false, false, false, false, true, false],
        [false, false, false, true, true, true, true],
    ];
    for (phase, row) in expected.iter().enumerate() {
        for (ply, &valid) in row.iter().enumerate() {
            assert_eq!(valid_phase(phase as u8, ply), valid);
        }
    }
    for phase in [5, 6, u8::MAX] {
        for ply in 0..=6 {
            assert!(!valid_phase(phase, ply));
        }
    }
}

#[test]
fn swap2_direct_choice_and_extra_pair_for_both_colors() {
    assert_eq!(after_placement(0, 1), 0);
    assert_eq!(after_placement(0, 2), 0);
    assert_eq!(after_placement(0, 3), 1);
    assert_eq!(after_placement(2, 4), 2);
    assert_eq!(after_placement(2, 5), 3);
    for color in 1..=2 {
        let direct = choose_color(1, color).unwrap();
        let extra = choose_color(3, color).unwrap();
        assert_eq!(direct, 3 - color);
        assert_eq!(extra, color);
        for first_color in [direct, extra] {
            assert_eq!(actor(4, first_color, first_color), 1);
            assert_eq!(actor(4, 3 - first_color, first_color), 2);
        }
        for phase in [0, 2, 4, u8::MAX] {
            assert_eq!(choose_color(phase, color), None);
        }
    }
    for phase in [1, 3] {
        for invalid in [0, 3, u8::MAX] {
            assert_eq!(choose_color(phase, invalid), None);
        }
    }
}
