//! Bridge real engine choices to independently checked Lean continuations.
use caro_engine::certification::{certify_move, Config, Limits, Report, Witness};
use caro_engine::{choose, Board, Rule, N};
#[cfg(test)]
use caro_engine::SearchControl;
#[cfg(test)]
use std::sync::atomic::AtomicBool;

const IMMEDIATE: &[usize] = &[108, 0, 109, 14, 110, 210, 111, 224];
const VCF: &[usize] = &[110, 0, 111, 14, 112, 210];
const VCT: &[usize] = &[111, 0, 113, 14, 97, 210, 127, 224];
const COUNTER: &[usize] = &[111, 0, 113, 1, 97, 2, 127, 3];

fn config(rule: Rule) -> Config {
    Config {
        rule,
        attacker: 1,
        no_center: false,
    }
}

fn board(history: &[usize]) -> Board {
    let mut board = [0; N * N];
    for (i, &p) in history.iter().enumerate() {
        board[p] = if i % 2 == 0 { 1 } else { 2 };
    }
    board
}

fn actual_choice(history: &[usize]) -> usize {
    choose(board(history), 1, 1, Rule::Free, false).expect("engine move")
}

fn build(history: &[usize], depth: u8) -> Witness {
    let candidate = actual_choice(history);
    let Report::Witness(w) = certify_move(
        config(Rule::Free),
        history,
        candidate,
        Limits {
            max_plies: depth,
            ..Limits::default()
        },
        None,
    ) else {
        panic!("no witness for actual engine move {candidate}");
    };
    assert_eq!(w.candidate, candidate);
    assert_eq!(w.plies, depth);
    assert_eq!(w.attack_menus.len(), usize::from(depth.div_ceil(2)));
    assert_eq!(w.attack_menus[0], vec![candidate]);
    assert!(w.visited_nodes <= Limits::default().max_nodes);
    w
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
    println!("def engineCfg : RuleConfig := ⟨.free, .x, false⟩");
    for (name, history, depth) in [
        ("engineImmediate", IMMEDIATE, 1),
        ("engineVcf", VCF, 3),
        ("engineVct", VCT, 5),
    ] {
        let w = build(history, depth);
        let candidate = w.candidate;
        let child = continuation(&w);
        println!("def {name}History : List Nat := {history:?}");
        println!("def {name}Move : Nat := {candidate}");
        println!("def {name}Continuation : Policy := {child}");
        println!("#guard (replayRules engineCfg {name}History).isSome");
        println!("#guard verifyEngineMove engineCfg {name}History {name}Move {depth} {name}Continuation");
        println!("#guard !(verifyEngineMove engineCfg {name}History {name}Move {} {name}Continuation)", depth - 1);
        println!("#guard !(verifyEngineMove engineCfg {name}History {} {depth} {name}Continuation)", history[0]);
        println!("#guard !(verifyEngineMove engineCfg [0,0] {name}Move {depth} {name}Continuation)");
    }
    println!("#guard !(verifyEngineMove (⟨.renju, .x, false⟩ : RuleConfig) engineVctHistory engineVctMove 5 engineVctContinuation)");
    println!("#guard !(verifyEngineMove engineCfg {COUNTER:?} engineVctMove 5 engineVctContinuation)");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_engine_immediate_and_vcf() {
        build(IMMEDIATE, 1);
        build(VCF, 3);
    }

    #[test]
    fn actual_engine_vct() {
        assert_eq!(actual_choice(VCT), 112);
        build(VCT, 5);
    }

    #[test]
    fn illegal_root_and_invalid_history() {
        assert_eq!(
            certify_move(config(Rule::Free), &[0, 0], 112, Limits::default(), None),
            Report::InvalidHistory
        );
        assert_eq!(
            certify_move(config(Rule::Free), VCT, 111, Limits::default(), None),
            Report::InvalidCandidate
        );
        assert_eq!(
            certify_move(config(Rule::Renju), VCT, 112, Limits::default(), None),
            Report::InvalidCandidate
        );
    }

    #[test]
    fn exhaustion_cancel_and_counterwin_are_unknown() {
        let c = config(Rule::Free);
        let zero = Limits {
            max_nodes: 0,
            ..Limits::default()
        };
        assert_eq!(
            certify_move(c, VCT, 112, zero, None),
            Report::Unknown { visited_nodes: 0 }
        );
        let short = Limits {
            max_plies: 3,
            ..Limits::default()
        };
        assert!(matches!(
            certify_move(c, VCT, 112, short, None),
            Report::Unknown { .. }
        ));
        assert!(matches!(
            certify_move(c, COUNTER, 112, Limits::default(), None),
            Report::Unknown { .. }
        ));
        let cancel = AtomicBool::new(true);
        let control = SearchControl {
            cancel: &cancel,
            deadline: None,
        };
        assert_eq!(
            certify_move(c, VCT, 112, Limits::default(), Some(&control)),
            Report::Unknown { visited_nodes: 0 }
        );
    }
}
