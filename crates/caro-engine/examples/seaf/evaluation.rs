//! Independent, deterministic Champion–Challenger evaluation policy.
//! This module has no dependency on the game engine or the candidate generator.

pub use seaf_core::{Outcome, Summary};

pub const MIN_HOLDOUT_PAIRS: u32 = 32;
pub const MIN_SCORE: f64 = 0.55;
pub const MAX_SIGN_TAIL: f64 = 0.05;

/// A passing result is only eligible for human review, never deployment.
pub fn review_gate(
    holdout: Summary,
    expected_pairs: u32,
    level: u8,
    tactical_pass: bool,
) -> Vec<&'static str> {
    let mut blockers = Vec::new();
    if holdout.pairs != expected_pairs || expected_pairs < MIN_HOLDOUT_PAIRS {
        blockers.push("incomplete_or_insufficient_holdout");
    }
    if level != 3 {
        blockers.push("not_level_3");
    }
    if !tactical_pass {
        blockers.push("tactical_regression");
    }
    if holdout.score() < MIN_SCORE {
        blockers.push("score_below_threshold");
    }
    if holdout.sign_tail() > MAX_SIGN_TAIL {
        blockers.push("paired_sign_screen_failed");
    }
    blockers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_split_is_neutral() {
        let mut s = Summary::default();
        for _ in 0..32 {
            s.record(Outcome::Win, Outcome::Loss);
        }
        assert_eq!(s.score(), 0.5);
        assert_eq!(s.pairs_tied, 32);
        assert_eq!(s.sign_tail(), 1.0);
        assert!(!review_gate(s, 32, 3, true).is_empty());
    }

    #[test]
    fn overwhelming_holdout_only_qualifies_for_review() {
        let mut s = Summary::default();
        for _ in 0..32 {
            s.record(Outcome::Win, Outcome::Win);
        }
        assert!(review_gate(s, 32, 3, true).is_empty());
        assert!(!review_gate(s, 33, 3, true).is_empty());
        assert!(!review_gate(s, 32, 2, true).is_empty());
        assert!(!review_gate(s, 32, 3, false).is_empty());
    }

    #[test]
    fn tiny_perfect_sample_cannot_pass() {
        let mut s = Summary::default();
        s.record(Outcome::Win, Outcome::Win);
        assert!(!review_gate(s, 1, 3, true).is_empty());
        assert!((s.sign_tail() - 0.5).abs() < 1e-12);
    }

    #[test]
    fn sign_tail_known_values() {
        let mut s = Summary::default();
        for _ in 0..5 {
            s.record(Outcome::Win, Outcome::Draw);
        }
        assert!((s.sign_tail() - 0.03125).abs() < 1e-12);
    }
}
