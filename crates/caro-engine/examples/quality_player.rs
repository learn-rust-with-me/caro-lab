//! Single-request benchmark worker for an independently operated evaluator.
//! Execute only inside an isolated, resource-limited engine environment.
//! The trusted referee must validate every response and measure performance
//! outside the worker. The worker makes no timing or quality attestations.
use caro_engine::{choose_profile, diversity::Profile, legal_for, win, Board, Rule, N};
use serde_json::{json, Value};
use std::io::{self, Read};

fn run(request: &Value) -> Result<usize, String> {
    let obj = request.as_object().ok_or("request must be a JSON object")?;
    if obj.len() != 3 || request["schema"] != "seaf-caro-worker/1" {
        return Err("invalid worker protocol".into());
    }
    let seed = request["seed"].as_u64().ok_or("seed must be u64")?;
    let moves = request["moves"]
        .as_array()
        .ok_or("moves must be an array")?;
    if moves.len() >= N * N {
        return Err("full or oversized board".into());
    }
    let mut board: Board = [0; N * N];
    for (i, m) in moves.iter().enumerate() {
        let p = m
            .as_u64()
            .filter(|p| *p < (N * N) as u64)
            .ok_or("invalid move index")? as usize;
        let side = (i % 2 + 1) as u8;
        if !legal_for(&board, p, side, Rule::Free, false) {
            return Err("illegal move history".into());
        }
        board[p] = side;
        if win(&board, p, side, Rule::Free) {
            return Err("terminal move history".into());
        }
    }
    let side = (moves.len() % 2 + 1) as u8;
    let p = choose_profile(
        board,
        side,
        3,
        Rule::Free,
        false,
        Profile {
            name: "seaf-independent-worker",
            attack: 100,
            defense: 100,
        },
        seed,
    )
    .ok_or("engine returned no move")?;
    if !legal_for(&board, p, side, Rule::Free, false) {
        return Err("engine returned illegal move".into());
    }
    Ok(p)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    io::stdin().lock().take(8193).read_to_end(&mut bytes)?;
    if bytes.is_empty() || bytes.len() > 8192 {
        return Err("request size limit".into());
    }
    let v: Value = serde_json::from_slice(&bytes)?;
    let p = run(&v)?;
    println!("{}", json!({"schema":"seaf-caro-worker/1","move":p}));
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn worker_rejects_invalid_history_and_terminal_positions() {
        for moves in [vec![0, 0], vec![225], vec![0, 30, 1, 32, 2, 34, 3, 36, 4]] {
            assert!(run(&json!({"schema":"seaf-caro-worker/1","moves":moves,"seed":1})).is_err());
        }
    }
    #[test]
    fn level_three_worker_finds_immediate_win() {
        let v = json!({"schema":"seaf-caro-worker/1","moves":[3,2,4,30,5,32,6,34],"seed":1});
        assert_eq!(run(&v).unwrap(), 7);
    }
}
