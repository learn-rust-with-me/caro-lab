//! Compare the frozen batch engine against the bounded interactive expert.
use caro_engine::expert::{search_expert, ExpertLimits};
use caro_engine::{choose, legal_for, Board, Rule, SearchControl, N};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

fn main() {
    let cases: &[&[usize]] = &[
        &[112, 113, 127, 97],
        &[112, 113, 111, 114, 97, 128, 82, 143],
        &[0, 30, 1, 32, 2, 34, 3, 36],
    ];
    println!(
        "position,engine,elapsed_ms,move,completed_depth,nodes,tactical_nodes,proof_nodes,proven_win,refuted_root_moves,table_allocated,table_bytes,table_entries"
    );
    for (i, moves) in cases.iter().enumerate() {
        let mut b: Board = [0; N * N];
        for (j, &p) in moves.iter().enumerate() {
            b[p] = (j % 2 + 1) as u8;
        }
        let side = (moves.len() % 2 + 1) as u8;
        let start = Instant::now();
        let legacy = choose(b, side, 3, Rule::Free, false).expect("legacy move");
        assert!(legal_for(&b, legacy, side, Rule::Free, false));
        println!(
            "{i},legacy,{},{legacy},,,,,,,,,",
            start.elapsed().as_millis()
        );

        let start = Instant::now();
        let cancel = AtomicBool::new(false);
        let control = SearchControl {
            cancel: &cancel,
            deadline: Some(start + Duration::from_secs(12)),
        };
        let result = search_expert(
            b,
            side,
            Rule::Free,
            false,
            ExpertLimits::default(),
            Some(&control),
        );
        let p = result.best_move.expect("expert move");
        assert!(legal_for(&b, p, side, Rule::Free, false));
        println!(
            "{i},expert,{},{p},{},{},{},{},{},{},{},{},{}",
            start.elapsed().as_millis(),
            result.completed_depth,
            result.nodes,
            result.tactical_nodes,
            result.proof_nodes,
            result.proven_win,
            result.refuted_root_moves,
            result.table_allocated,
            result.table_bytes,
            result.table_entries
        );
    }
}
