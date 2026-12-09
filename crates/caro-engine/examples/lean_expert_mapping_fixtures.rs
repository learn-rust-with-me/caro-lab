//! Execute the real Expert VCF/VCT solver on its own production baseline.
//! Export its chosen move and independently reconstructed continuation.
use caro_engine::certification::{Config, Limits, Report, Witness};
use caro_engine::expert::{ExpertLimits, ExpertResult};
use caro_engine::expert_certification::search_expert_with_witness;
use caro_engine::Rule;
#[cfg(test)]
use caro_engine::SearchControl;
#[cfg(test)]
use std::sync::atomic::AtomicBool;

const IMMEDIATE: &[usize] = &[108, 0, 109, 14, 110, 210, 111, 224];
const VCF: &[usize] = &[110, 0, 111, 14, 112, 210];
const VCT: &[usize] = &[111, 0, 113, 14, 97, 210, 127, 224];
const COUNTER: &[usize] = &[111, 0, 113, 1, 97, 2, 127, 3];

fn config() -> Config {
    Config {
        rule: Rule::Free,
        attacker: 1,
        no_center: false,
    }
}

fn search_limits() -> ExpertLimits {
    ExpertLimits {
        max_depth: 9,
        max_nodes: 200_000,
    }
}

fn build(history: &[usize], depth: u8) -> (ExpertResult, Witness) {
    let report = search_expert_with_witness(
        config(),
        history,
        search_limits(),
        Limits {
            max_plies: depth,
            ..Limits::default()
        },
        None,
    );
    let result = report.engine.expect("valid replay");
    let Report::Witness(w) = report.witness else {
        panic!("expert move {:?} has no bounded witness", result.best_move);
    };
    assert_eq!(result.best_move, Some(w.candidate));
    assert_eq!(w.plies, depth);
    assert_eq!(w.attack_menus[0], vec![w.candidate]);
    assert!(w.visited_nodes <= Limits::default().max_nodes);
    if depth > 1 {
        // This ensures the production positive tactical solver, not just
        // an immediate or heuristic fallback, returned the candidate.
        assert!(result.proven_win, "Expert did not report tactical proof");
        assert!(result.proof_nodes > 0);
    }
    (result, w)
}

fn continuation(w: &Witness) -> String {
    w.attack_menus[1..]
        .iter()
        .rev()
        .fold(".terminal".to_owned(), |next, moves| {
            format!("(.defend (.attack {moves:?} {next}))")
        })
}

fn main() {
    println!("import CaroVerify\nopen CaroVerify CaroVerify.Threat");
    println!("set_option maxRecDepth 4096");
    println!("set_option maxHeartbeats 50000000");
    println!("-- Expert baseline: 48b9ff42e318bdd798fd3a905d77e12db02d533d");
    println!("-- Search limits: max_depth=9, max_nodes=200000; witness cap=250000");
    println!("def expertCfg : RuleConfig := ⟨.free, .x, false⟩");
    for (name, history, depth) in [
        ("expertImmediate", IMMEDIATE, 1),
        ("expertVcf", VCF, 3),
        ("expertVct", VCT, 5),
    ] {
        let (result, w) = build(history, depth);
        let candidate = w.candidate;
        let child = continuation(&w);
        println!(
            "-- {name}: proven_win={}, proof_nodes={}, total_nodes={}, witness_nodes={}",
            result.proven_win, result.proof_nodes, result.nodes, w.visited_nodes
        );
        println!("def {name}History : List Nat := {history:?}");
        println!("def {name}Move : Nat := {candidate}");
        println!("def {name}Continuation : Policy := {child}");
        println!("#guard (replayRules expertCfg {name}History).isSome");
        println!("#guard verifyEngineMove expertCfg {name}History {name}Move {depth} {name}Continuation");
        println!("#guard !(verifyEngineMove expertCfg {name}History {name}Move {} {name}Continuation)", depth - 1);
        println!("#guard !(verifyEngineMove expertCfg {name}History {} {depth} {name}Continuation)", history[0]);
        println!("#guard !(verifyEngineMove expertCfg [0,0] {name}Move {depth} {name}Continuation)");
    }
    println!("#guard !(verifyEngineMove (⟨.renju, .x, false⟩ : RuleConfig) expertVctHistory expertVctMove 5 expertVctContinuation)");
    println!("#guard !(verifyEngineMove expertCfg {COUNTER:?} expertVctMove 5 expertVctContinuation)");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expert_immediate_and_vcf() {
        build(IMMEDIATE, 1);
        build(VCF, 3);
    }

    #[test]
    fn expert_vct_is_bound_to_actual_result() {
        let (_, w) = build(VCT, 5);
        assert_eq!(w.candidate, 112);
    }

    #[test]
    fn proven_flag_alone_is_not_a_witness() {
        let r = search_expert_with_witness(
            config(),
            VCF,
            search_limits(),
            Limits {
                max_nodes: 0,
                ..Limits::default()
            },
            None,
        );
        assert!(r.engine.expect("valid replay").proven_win);
        assert_eq!(r.witness, Report::Unknown { visited_nodes: 0 });
    }

    #[test]
    fn invalid_history_and_cancel_do_not_prove_win() {
        let r = search_expert_with_witness(
            config(),
            &[0, 0],
            search_limits(),
            Limits::default(),
            None,
        );
        assert!(r.engine.is_none());
        assert_eq!(r.witness, Report::InvalidHistory);
        let cancel = AtomicBool::new(true);
        let control = SearchControl {
            cancel: &cancel,
            deadline: None,
        };
        let r = search_expert_with_witness(
            config(),
            VCT,
            search_limits(),
            Limits::default(),
            Some(&control),
        );
        assert!(r.engine.expect("valid replay").best_move.is_none());
        assert_eq!(r.witness, Report::Unknown { visited_nodes: 0 });
    }
}
