//! Small paired-color Expert II versus legacy gameplay diagnostic.
//! This measures the configured engines, not equal-compute strength or Elo.
use caro_engine::diversity::PROFILES;
use caro_engine::expert::{search_expert, ExpertLimits};
use caro_engine::{choose_controlled, legal_for, win, Board, Rule, SearchControl, SearchStyle, N};
use serde_json::json;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

const EXTRA_PLY_LIMIT: usize = 60;
const MOVE_BUDGET_SECS: u64 = 12;

// Nonterminal legal prefixes, fixed before measuring either engine.
const FIXTURES: [(Rule, &[usize]); 3] = [
    (Rule::Free, &[112, 113, 127, 97]),
    (Rule::Blocked, &[112, 128, 111, 98]),
    (Rule::Exact, &[112, 114, 142, 126]),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Win,
    Loss,
    Draw,
    Unfinished,
}

impl Outcome {
    fn label(self) -> &'static str {
        match self {
            Self::Win => "win",
            Self::Loss => "loss",
            Self::Draw => "draw",
            Self::Unfinished => "unfinished",
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Win => 0,
            Self::Loss => 1,
            Self::Draw => 2,
            Self::Unfinished => 3,
        }
    }
}

struct Game {
    board: Board,
    moves: Vec<usize>,
    side: u8,
    winner: Option<u8>,
    rule: Rule,
}

impl Game {
    fn new(rule: Rule, opening: &[usize]) -> Self {
        let mut game = Self {
            board: [0; N * N],
            moves: Vec::new(),
            side: 1,
            winner: None,
            rule,
        };
        for &p in opening {
            game.play(p);
        }
        assert!(!game.terminal(), "opening must be nonterminal");
        game
    }

    fn terminal(&self) -> bool {
        self.winner.is_some() || self.moves.len() == N * N
    }

    fn play(&mut self, p: usize) {
        assert!(!self.terminal(), "move after terminal position");
        assert!(
            legal_for(&self.board, p, self.side, self.rule, false),
            "illegal move {p} at ply {}",
            self.moves.len() + 1
        );
        self.board[p] = self.side;
        self.moves.push(p);
        if win(&self.board, p, self.side, self.rule) {
            self.winner = Some(self.side);
        }
        self.side = 3 - self.side;
    }

    fn outcome(&self, expert_side: u8) -> Outcome {
        match self.winner {
            Some(winner) if winner == expert_side => Outcome::Win,
            Some(_) => Outcome::Loss,
            None if self.terminal() => Outcome::Draw,
            None => Outcome::Unfinished,
        }
    }
}

fn play_match(fixture: usize, expert_side: u8) -> Outcome {
    let (rule, opening) = FIXTURES[fixture];
    let mut game = Game::new(rule, opening);
    let start = Instant::now();
    let cancel = AtomicBool::new(false);
    let mut turns = Vec::new();
    for _ in 0..EXTRA_PLY_LIMIT {
        if game.terminal() {
            break;
        }
        let side = game.side;
        let started = Instant::now();
        let control = SearchControl {
            cancel: &cancel,
            deadline: Some(started + Duration::from_secs(MOVE_BUDGET_SECS)),
        };
        let (chosen, diagnostics) = if side == expert_side {
            let result = search_expert(
                game.board,
                side,
                rule,
                false,
                ExpertLimits::default(),
                Some(&control),
            );
            assert!(result.nodes <= 200_000);
            assert!(result.completed_depth <= 13);
            assert!(result.table_bytes <= 8 * 1024 * 1024);
            (
                result.best_move,
                json!({
                    "completed_depth": result.completed_depth,
                    "nodes": result.nodes,
                    "proof_nodes": result.proof_nodes,
                    "tactical_nodes": result.tactical_nodes,
                    "proven_win": result.proven_win,
                    "refuted_root_moves": result.refuted_root_moves,
                    "table_bytes": result.table_bytes,
                    "table_entries": result.table_entries,
                }),
            )
        } else {
            let chosen = choose_controlled(
                game.board,
                side,
                3,
                rule,
                false,
                SearchStyle {
                    profile: PROFILES[0],
                    seed: 0,
                },
                Some(&control),
            );
            (chosen, serde_json::Value::Null)
        };
        let elapsed_ms = started.elapsed().as_millis() as u64;
        let p = chosen.expect("nonterminal position must have a legal engine move");
        game.play(p);
        turns.push(json!({
            "ply": game.moves.len(),
            "side": side,
            "engine": if side == expert_side { "expert" } else { "legacy" },
            "move": p,
            "elapsed_ms": elapsed_ms,
            "diagnostics": diagnostics,
        }));
    }
    let outcome = game.outcome(expert_side);
    let stop = if game.winner.is_some() {
        "win"
    } else if game.terminal() {
        "full_board"
    } else {
        "ply_cap"
    };
    // Full transcript; a cap is explicitly unfinished, never a draw.
    println!(
        "{}",
        json!({
            "kind": "game",
            "fixture": fixture,
            "rule": rule.stable_id(),
            "opening": opening,
            "expert_side": expert_side,
            "winner": game.winner,
            "outcome": outcome.label(),
            "stop": stop,
            "elapsed_ms": start.elapsed().as_millis() as u64,
            "moves": game.moves,
            "turns": turns,
        })
    );
    outcome
}

fn main() {
    let mut counts = [0_u32; 4];
    for fixture in 0..FIXTURES.len() {
        for expert_side in [1, 2] {
            let outcome = play_match(fixture, expert_side);
            counts[outcome.index()] += 1;
        }
    }
    println!(
        "{}",
        json!({
            "kind": "summary",
            "games": FIXTURES.len() * 2,
            "expert_wins": counts[0],
            "expert_losses": counts[1],
            "draws": counts[2],
            "unfinished": counts[3],
            "max_extra_plies": EXTRA_PLY_LIMIT,
            "soft_move_budget_secs": MOVE_BUDGET_SECS,
            "expert_main_depth_cap": 13,
            "expert_node_cap": 200000,
            "legacy_level": 3,
            "legacy_node_cap": 30000,
            "source_commit": std::env::var("GITHUB_SHA").ok(),
            "scope": "Small configured-engine diagnostic; not Elo or equal compute",
        })
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_openings_are_legal_and_nonterminal() {
        for (rule, opening) in FIXTURES {
            let game = Game::new(rule, opening);
            assert_eq!(game.moves, opening);
            assert_eq!(game.side, 1);
            assert!(!game.terminal());
            assert_eq!(game.outcome(1), Outcome::Unfinished);
            assert_eq!(game.outcome(2), Outcome::Unfinished);
        }
    }

    #[test]
    fn same_terminal_board_swaps_expert_win_and_loss() {
        let mut game = Game::new(Rule::Free, &[]);
        for p in [0, 30, 1, 32, 2, 34, 3, 36, 4] {
            game.play(p);
        }
        assert!(game.terminal());
        assert_eq!(game.winner, Some(1));
        assert_eq!(game.outcome(1), Outcome::Win);
        assert_eq!(game.outcome(2), Outcome::Loss);
    }

    #[test]
    #[should_panic(expected = "illegal move")]
    fn duplicate_placement_is_rejected() {
        let mut game = Game::new(Rule::Free, &[112]);
        game.play(112);
    }

    #[test]
    #[should_panic(expected = "move after terminal position")]
    fn no_move_after_win() {
        let mut game = Game::new(Rule::Free, &[]);
        for p in [0, 30, 1, 32, 2, 34, 3, 36, 4] {
            game.play(p);
        }
        game.play(42);
    }
}
