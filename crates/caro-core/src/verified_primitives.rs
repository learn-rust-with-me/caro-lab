//! Shared scalar kernels used by actual board, rule, placement and packed-key code.
//! Aeneas extracts this exact source file; do not maintain a separate Rust mirror.

#[inline]
pub fn valid_side(side: u8) -> bool {
    side == 1 || side == 2
}

#[inline]
pub fn board_in_bounds(x: i32, y: i32) -> bool {
    x >= 0 && y >= 0 && x < 15 && y < 15
}

#[inline]
pub fn valid_index(p: usize) -> bool {
    p < 225
}

#[inline]
pub fn empty_cell(cell: u8) -> bool {
    cell == 0
}

/// Only the cheap part of the opening restriction; the caller checks
/// whether the board is empty after this predicate succeeds.
#[inline]
pub fn opening_center(no_center: bool, p: usize) -> bool {
    no_center && p == 112
}

#[inline]
pub fn free_run_wins(stones: usize) -> bool {
    stones >= 5
}

#[inline]
pub fn exact_run_wins(stones: usize) -> bool {
    stones == 5
}

#[inline]
pub fn blocked_run_wins(stones: usize, blocked_both: bool) -> bool {
    stones == 5 && !blocked_both
}

#[inline]
pub fn boardkey_cell_valid(cell: u8) -> bool {
    cell <= 2
}

#[inline]
pub fn boardkey_word_index(p: usize) -> usize {
    p / 32
}

#[inline]
pub fn boardkey_shift(p: usize) -> usize {
    2 * (p % 32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_contracts_match_board_rule_and_key_boundaries() {
        for s in 0..=u8::MAX {
            assert_eq!(valid_side(s), (1..=2).contains(&s));
            assert_eq!(empty_cell(s), s == 0);
            assert_eq!(boardkey_cell_valid(s), s < 3);
        }
        for y in -2..=17 {
            for x in -2..=17 {
                assert_eq!(
                    board_in_bounds(x, y),
                    (0..15).contains(&x) && (0..15).contains(&y)
                );
            }
        }
        for p in 0..=512 {
            assert_eq!(valid_index(p), p < crate::N * crate::N);
            for restricted in [false, true] {
                assert_eq!(
                    opening_center(restricted, p),
                    restricted && p == crate::N * crate::N / 2
                );
            }
            assert_eq!(boardkey_word_index(p) * 32 + boardkey_shift(p) / 2, p);
            assert!(boardkey_shift(p) <= 62);
            if valid_index(p) {
                assert!(boardkey_word_index(p) < 8);
            }
        }
        for n in 0..=usize::BITS as usize {
            assert_eq!(free_run_wins(n), n >= 5);
            assert_eq!(exact_run_wins(n), n == 5);
            for blocked in [false, true] {
                assert_eq!(blocked_run_wins(n, blocked), n == 5 && !blocked);
            }
        }
    }
}
