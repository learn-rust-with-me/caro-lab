//! Repeatable single-process smoke benchmark. Results are machine-specific.
use caro_engine::{choose, legal_for, Board, Rule, N};
use std::time::Instant;
fn main() {
    let samples: &[&[usize]] = &[
        &[],
        &[112, 113, 127, 97],
        &[112, 113, 111, 114, 97, 128, 82, 143],
        &[0, 30, 1, 32, 2, 34, 3, 36],
    ];
    println!("position,level,elapsed_us,move");
    for (i, moves) in samples.iter().enumerate() {
        let mut board: Board = [0; N * N];
        for (j, &p) in moves.iter().enumerate() {
            board[p] = (j % 2 + 1) as u8;
        }
        let side = (moves.len() % 2 + 1) as u8;
        for level in 1..=3 {
            for _ in 0..3 {
                let start = Instant::now();
                let p = choose(board, side, level, Rule::Free, false).expect("legal move");
                let micros = start.elapsed().as_micros();
                assert!(legal_for(&board, p, side, Rule::Free, false));
                println!("{i},{level},{micros},{p}");
            }
        }
    }
}
