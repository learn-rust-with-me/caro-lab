//! Experimental PNS diagnostics; never part of interactive move selection.
use caro_engine::{expert::proof, Rule, SearchControl, N};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

fn main() {
    let cancel = AtomicBool::new(false);
    for (name, stones) in [
        ("open-three", vec![110, 0, 111, 14, 112, 224]),
        ("double-three", vec![111, 0, 113, 14, 97, 210, 127, 224]),
        ("quiet", vec![112, 113, 97, 127]),
    ] {
        for rule in [Rule::Free, Rule::Exact] {
            let mut b = [0; N * N];
            for (i, p) in stones.iter().copied().enumerate() {
                b[p] = (i % 2 + 1) as u8;
            }
            let start = Instant::now();
            let control = SearchControl {
                cancel: &cancel,
                deadline: Some(start + Duration::from_secs(2)),
            };
            let r = proof::solve(b, 1, rule, false, proof::Limits::default(), Some(&control));
            let certified = r.certificate.is_some();
            assert_eq!(certified, r.position.is_some());
            assert_eq!(certified, r.proven_depth.is_some());
            assert_eq!(certified, r.proof_number == 0);
            println!(
                "{name} {rule:?}: move={:?} proven_depth={:?} nodes={} expansions={} pn={} dn={} certified={} verification_checks={} elapsed_us={}",
                r.position,
                r.proven_depth,
                r.nodes,
                r.expansions,
                r.proof_number,
                r.disproof_number,
                certified,
                r.verification_checks,
                start.elapsed().as_micros()
            );
        }
    }
}
