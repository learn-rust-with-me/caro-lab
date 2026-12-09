//! Reports actual completed selective depth and proof depth, not the configured maximum.
use caro_engine::{expert, Rule, SearchControl, N};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

fn main() {
    let cancel = AtomicBool::new(false);
    for (name, moves) in [
        ("opening", vec![112, 113, 97, 127]),
        ("midgame", vec![112, 113, 97, 127, 98, 99, 126, 128, 82, 81]),
        ("forced-four", vec![110, 95, 111, 94, 112, 96]),
        ("double-three", vec![111, 0, 113, 14, 97, 210, 127, 224]),
    ] {
        let mut b = [0; N * N];
        for (i, p) in moves.iter().copied().enumerate() {
            b[p] = (i % 2 + 1) as u8;
        }
        let start = Instant::now();
        let control = SearchControl {
            cancel: &cancel,
            deadline: Some(start + Duration::from_secs(8)),
        };
        let result = expert::choose(
            b,
            1,
            Rule::Free,
            false,
            expert::Limits::default(),
            Some(&control),
        );
        println!(
            "{name}: position={:?} depth={} vcf={:?} vct={:?} nodes={} elapsed_ms={}",
            result.position,
            result.completed_depth,
            result.forcing_depth,
            result.threat_depth,
            result.nodes,
            start.elapsed().as_millis()
        );
    }
}
