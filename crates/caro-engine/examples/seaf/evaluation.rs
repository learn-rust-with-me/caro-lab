//! Independent, deterministic Champion–Challenger evaluation policy.
//! This module has no dependency on the game engine or the candidate generator.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Loss,
    Draw,
    Win,
}

impl Outcome {
    pub fn points(self) -> u32 {
        match self {
            Self::Loss => 0,
            Self::Draw => 1,
            Self::Win => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub pairs: u32,
    pub games_won: u32,
    pub games_drawn: u32,
    pub games_lost: u32,
    pub pairs_won: u32,
    pub pairs_tied: u32,
    pub pairs_lost: u32,
}

impl Summary {
    pub fn record(&mut self, as_first: Outcome, as_second: Outcome) {
        self.pairs += 1;
        for outcome in [as_first, as_second] {
            match outcome {
                Outcome::Win => self.games_won += 1,
                Outcome::Draw => self.games_drawn += 1,
                Outcome::Loss => self.games_lost += 1,
            }
        }
        match (as_first.points() + as_second.points()).cmp(&2) {
            std::cmp::Ordering::Greater => self.pairs_won += 1,
            std::cmp::Ordering::Equal => self.pairs_tied += 1,
            std::cmp::Ordering::Less => self.pairs_lost += 1,
        }
    }

    pub fn points(self) -> u32 {
        2 * self.games_won + self.games_drawn
    }

    pub fn score(self) -> f64 {
        if self.pairs == 0 {
            return 0.0;
        }
        f64::from(self.points()) / (4.0 * f64::from(self.pairs))
    }

    /// One-sided paired sign-test tail, treating equal-score pairs as ties.
    /// This is a screening statistic, not proof of generalization: the
    /// deterministic opening generator is not an independent population sample.
    pub fn sign_tail(self) -> f64 {
        let n = self.pairs_won + self.pairs_lost;
        if n == 0 || n > 128 || self.pairs_won <= self.pairs_lost {
            return 1.0;
        }
        let mut term = 0.5_f64.powi(n as i32);
        let mut tail = 0.0;
        for k in 0..=n {
            if k >= self.pairs_won {
                tail += term;
            }
            if k < n {
                term *= f64::from(n - k) / f64::from(k + 1);
            }
        }
        tail.min(1.0)
    }
}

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
