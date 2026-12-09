//! Engine-neutral paired comparison statistics. Outcomes are relative to the challenger.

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


/// Stable selection: only an improvement over neutral can advance, and ties
/// preserve the declared generator order. Holdout results never enter selection.
pub fn prefer_candidate(candidate: Summary, best: Option<Summary>) -> bool {
    candidate.score() > 0.5 && best.is_none_or(|prior| candidate.points() > prior.points())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_is_not_an_improvement_and_ties_keep_order() {
        let mut neutral = Summary::default();
        neutral.record(Outcome::Win, Outcome::Loss);
        assert_eq!(neutral.score(), 0.5);
        assert!(!prefer_candidate(neutral, None));
        let mut winning = Summary::default();
        winning.record(Outcome::Win, Outcome::Draw);
        assert!(prefer_candidate(winning, Some(neutral)));
        assert!(!prefer_candidate(winning, Some(winning)));
    }

    #[test]
    fn paired_sign_statistic_is_preserved() {
        let mut s = Summary::default();
        for _ in 0..5 {
            s.record(Outcome::Win, Outcome::Draw);
        }
        assert!((s.sign_tail() - 0.03125).abs() < 1e-12);
    }
}
