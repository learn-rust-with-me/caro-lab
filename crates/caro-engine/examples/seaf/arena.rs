//! Caro Lab adapter. Uses the production engine's public API without changing it.
use super::evaluation::Outcome;
use caro_engine::diversity::{mix, Profile};
use caro_engine::{
    choose_controlled, choose_profile, legal_for, win, Board, Rule, SearchControl, SearchStyle, N,
};
use std::collections::BTreeSet;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Weights {
    pub attack: i64,
    pub defense: i64,
}

impl Weights {
    pub fn valid(self) -> bool {
        (50..=200).contains(&self.attack) && (50..=200).contains(&self.defense)
    }

    fn profile(self) -> Profile {
        Profile {
            name: "seaf-experiment",
            attack: self.attack,
            defense: self.defense,
        }
    }

    pub fn variants(self) -> Vec<Self> {
        let mut variants = Vec::new();
        for (da, dd) in [(10, 0), (-10, 0), (0, 10), (0, -10)] {
            let candidate = Self {
                attack: self.attack + da,
                defense: self.defense + dd,
            };
            if candidate.valid() && candidate != self && !variants.contains(&candidate) {
                variants.push(candidate);
            }
        }
        variants
    }
}

pub type Opening = [usize; 4];

/// Opening identity under the eight board symmetries, preserving move order.
pub(super) fn canonical(opening: Opening) -> Opening {
    (0..8)
        .map(|transform| {
            opening.map(|p| {
                let (mut x, mut y) = (p % N, p / N);
                if transform >= 4 {
                    x = N - 1 - x;
                }
                for _ in 0..transform % 4 {
                    (x, y) = (N - 1 - y, x);
                }
                y * N + x
            })
        })
        .min()
        .expect("eight transforms")
}

/// Canonical final four-ply board, ignoring the ordering of same-color stones.
pub fn position_key(opening: Opening) -> Opening {
    let [a, b, c, d] = opening;
    [[a, b, c, d], [c, b, a, d], [a, d, c, b], [c, d, a, b]]
        .into_iter()
        .map(canonical)
        .min()
        .expect("four permutations")
}

/// A single pool is split once, so training and holdout cannot contain the
/// same ordered opening up to rotations or reflections.
pub fn openings(seed: u64, count: usize) -> Result<Vec<Opening>, String> {
    let mut state = seed;
    let mut seen = BTreeSet::new();
    let mut result = Vec::new();
    for _ in 0..100_000 {
        if result.len() == count {
            return Ok(result);
        }
        let mut opening = [N * N / 2; 4];
        let mut filled = 1;
        while filled < opening.len() {
            state = mix(state);
            let x = N / 2 - 3 + (state % 7) as usize;
            state = mix(state);
            let y = N / 2 - 3 + (state % 7) as usize;
            let p = y * N + x;
            if !opening[..filled].contains(&p) {
                opening[filled] = p;
                filled += 1;
            }
        }
        if seen.insert(canonical(opening)) {
            result.push(opening);
        }
    }
    Err("opening generation exhausted".into())
}

#[derive(Debug)]
pub struct Game {
    pub outcome: Outcome,
    pub moves: Vec<usize>,
    pub candidate_side: u8,
    pub winner: u8,
    pub elapsed_ms: u64,
}

#[cfg(test)]
pub fn play(
    opening: Opening,
    champion: Weights,
    challenger: Weights,
    candidate_side: u8,
    level: u8,
    seed: u64,
) -> Result<Game, String> {
    play_until(
        opening,
        champion,
        challenger,
        candidate_side,
        level,
        seed,
        None,
    )
}

pub fn play_until(
    opening: Opening,
    champion: Weights,
    challenger: Weights,
    candidate_side: u8,
    level: u8,
    seed: u64,
    deadline: Option<Instant>,
) -> Result<Game, String> {
    super::limits::check(deadline)?;
    if !champion.valid()
        || !challenger.valid()
        || !(1..=2).contains(&candidate_side)
        || !(1..=3).contains(&level)
    {
        return Err("invalid arena configuration".into());
    }
    let start = Instant::now();
    let mut board: Board = [0; N * N];
    let mut moves = Vec::new();
    for p in opening {
        let side = (moves.len() % 2 + 1) as u8;
        if !legal_for(&board, p, side, Rule::Free, false) {
            return Err("invalid opening".into());
        }
        board[p] = side;
        moves.push(p);
    }
    let mut winner = 0;
    let cancel = AtomicBool::new(false);
    let control = SearchControl {
        cancel: &cancel,
        deadline,
    };
    while moves.len() < N * N {
        super::limits::check(deadline)?;
        let side = (moves.len() % 2 + 1) as u8;
        let weights = if side == candidate_side {
            challenger
        } else {
            champion
        };
        // Both versions have the same search level and tie-breaking seed for
        // the same ply. No wall-clock race influences move selection.
        let p = choose_controlled(
            board,
            side,
            level,
            Rule::Free,
            false,
            SearchStyle {
                profile: weights.profile(),
                seed: mix(seed ^ moves.len() as u64),
            },
            Some(&control),
        );
        // A search can return its best-so-far move after cancellation. Never
        // score that move or the partial game as if the normal search completed.
        super::limits::check(deadline)?;
        let p =
            p.ok_or_else(|| "engine returned no move on a non-full free-rule board".to_owned())?;
        if !legal_for(&board, p, side, Rule::Free, false) {
            return Err(format!("illegal move at ply {}", moves.len() + 1));
        }
        board[p] = side;
        moves.push(p);
        if win(&board, p, side, Rule::Free) {
            winner = side;
            break;
        }
    }
    let outcome = match winner {
        0 => Outcome::Draw,
        w if w == candidate_side => Outcome::Win,
        _ => Outcome::Loss,
    };
    Ok(Game {
        outcome,
        moves,
        candidate_side,
        winner,
        elapsed_ms: start.elapsed().as_millis().min(u128::from(u64::MAX)) as u64,
    })
}

/// Minimal independent tactical gate: win immediately and block a single
/// immediate loss. This is not a comprehensive threat or rules test suite.
pub fn tactical_pass(weights: Weights, level: u8) -> bool {
    for (stone, side) in [(1, 1), (2, 1), (2, 2), (1, 2)] {
        let mut board = [0; N * N];
        let row = N / 2 * N;
        for x in 3..7 {
            board[row + x] = stone;
        }
        board[row + 2] = 3 - stone;
        let selected = choose_profile(board, side, level, Rule::Free, false, weights.profile(), 0);
        if selected != Some(row + 7) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_pool_is_repeatable_and_symmetry_disjoint() {
        let a = openings(42, 192).unwrap();
        assert_eq!(a, openings(42, 192).unwrap());
        assert_eq!(
            a.iter()
                .copied()
                .map(canonical)
                .collect::<BTreeSet<_>>()
                .len(),
            192
        );
        for opening in a {
            let mut board = [0; N * N];
            for (i, p) in opening.into_iter().enumerate() {
                let side = (i % 2 + 1) as u8;
                assert!(legal_for(&board, p, side, Rule::Free, false));
                board[p] = side;
            }
        }
    }

    #[test]
    fn position_key_ignores_same_color_order_and_symmetry() {
        let a = [112, 113, 127, 128];
        let b = [127, 128, 112, 113];
        let c = a.map(|p| (p / N) * N + N - 1 - p % N);
        assert_eq!(position_key(a), position_key(b));
        assert_eq!(position_key(a), position_key(c));
    }

    #[test]
    fn expired_deadline_discards_game() {
        let w = Weights {
            attack: 100,
            defense: 100,
        };
        assert!(play_until([112, 113, 127, 128], w, w, 1, 1, 5, Some(Instant::now())).is_err());
    }

    #[test]
    fn bounded_candidates_at_edges() {
        let base = Weights {
            attack: 50,
            defense: 200,
        };
        let variants = base.variants();
        assert_eq!(variants.len(), 2);
        assert!(variants.iter().all(|v| v.valid() && *v != base));
    }

    #[test]
    fn existing_engine_passes_basic_tactical_gate() {
        assert!(tactical_pass(
            Weights {
                attack: 100,
                defense: 100
            },
            3
        ));
    }

    #[test]
    fn invalid_opening_is_rejected() {
        let w = Weights {
            attack: 100,
            defense: 100,
        };
        assert!(play([0, 0, 1, 2], w, w, 1, 1, 0).is_err());
    }

    #[test]
    fn real_level_one_pair_completes_and_records_legal_moves() {
        let w = Weights {
            attack: 100,
            defense: 100,
        };
        let opening = openings(5, 1).unwrap()[0];
        let a = play(opening, w, w, 1, 1, 5).unwrap();
        let b = play(opening, w, w, 2, 1, 5).unwrap();
        assert_eq!(a.moves, b.moves);
        assert_eq!(a.winner, b.winner);
        assert_eq!(a.outcome.points() + b.outcome.points(), 2);
        let mut board = [0; N * N];
        for (i, p) in a.moves.into_iter().enumerate() {
            let side = (i % 2 + 1) as u8;
            assert!(legal_for(&board, p, side, Rule::Free, false));
            board[p] = side;
        }
    }
}
