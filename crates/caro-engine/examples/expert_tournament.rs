//! Paired-opening strength comparison: expert vs legacy level 3.
//! Usage: expert_tournament [first_pair=0] [pairs=50] [budget_ms=150]
//!                   [opponent=legacy|vcf|vcf-nodes|pns|pns-nodes] [nodes=0]
//! Node mode compares VCT and VCF with equal node limits and no clock cutoff.
//! CSV is written to stdout. The shared deadline is a best-effort wall-clock
//! limit; actual times and achieved depth are reported, not assumed.
use caro_engine::{
    choose_controlled,
    diversity::{mix, Plan, PROFILES},
    expert, legal_for, win, Board, Rule, SearchControl, SearchStyle, N,
};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

const SEED: u64 = 0xca20_0015_2026;
const RULES: [Rule; 4] = [Rule::Free, Rule::Blocked, Rule::Exact, Rule::Renju];

#[derive(Default)]
struct MatchStats {
    winner: u8,
    plies: usize,
    expert_turns: u64,
    depth_sum: u64,
    max_depth: u8,
    max_proof: u8,
    max_threat: u8,
    threat_proofs: u64,
    expert_ms: u128,
    legacy_ms: u128,
    max_turn_ms: u128,
    over_budget: u64,
    max_turn_us: u128,
    trace: Vec<usize>,
    pns_attempts: u64,
    pns_proofs: u64,
    max_pns_depth: u8,
    pns_nodes: u64,
    pns_checks: usize,
}

fn play(
    opening: &[usize],
    rule: Rule,
    nc: bool,
    expert_side: u8,
    budget: u64,
    opponent: &str,
    nodes: u64,
) -> MatchStats {
    let mut b: Board = [0; N * N];
    let mut stats = MatchStats::default();
    for (i, &p) in opening.iter().enumerate() {
        let s = (i % 2 + 1) as u8;
        assert!(legal_for(&b, p, s, rule, nc));
        b[p] = s;
        assert!(!win(&b, p, s, rule));
        stats.plies += 1;
        stats.trace.push(p);
    }
    let cancel = AtomicBool::new(false);
    while stats.plies < N * N {
        let side = (stats.plies % 2 + 1) as u8;
        let start = Instant::now();
        let control = SearchControl {
            cancel: &cancel,
            deadline: (nodes == 0).then(|| start + Duration::from_millis(budget)),
        };
        let limits = if nodes == 0 {
            expert::Limits::default()
        } else {
            expert::Limits {
                max_nodes: nodes,
                ..expert::Limits::default()
            }
        };
        let pos = if side == expert_side {
            let result = if matches!(opponent, "pns" | "pns-nodes") {
                expert::choose_with_pns(b, side, rule, nc, limits, Some(&control))
            } else {
                expert::choose(b, side, rule, nc, limits, Some(&control))
            };
            assert!(result.nodes <= limits.max_nodes);
            stats.pns_attempts += u64::from(result.pns_attempted);
            stats.pns_proofs += u64::from(result.pns_depth.is_some());
            stats.max_pns_depth = stats.max_pns_depth.max(result.pns_depth.unwrap_or(0));
            stats.pns_nodes += result.pns_nodes;
            stats.pns_checks += result.pns_verification_checks;
            stats.expert_turns += 1;
            stats.depth_sum += u64::from(result.completed_depth);
            stats.max_depth = stats.max_depth.max(result.completed_depth);
            stats.max_proof = stats.max_proof.max(result.forcing_depth.unwrap_or(0));
            stats.max_threat = stats.max_threat.max(result.threat_depth.unwrap_or(0));
            stats.threat_proofs += u64::from(result.threat_depth.is_some());
            result.position
        } else if matches!(opponent, "pns" | "pns-nodes") {
            let result = expert::choose(b, side, rule, nc, limits, Some(&control));
            assert!(result.nodes <= limits.max_nodes);
            result.position
        } else if opponent != "legacy" {
            let result = expert::choose_vcf_only(b, side, rule, nc, limits, Some(&control));
            assert!(result.nodes <= limits.max_nodes);
            result.position
        } else {
            choose_controlled(
                b,
                side,
                3,
                rule,
                nc,
                SearchStyle {
                    profile: PROFILES[0],
                    seed: 0,
                },
                Some(&control),
            )
        };
        let elapsed = start.elapsed();
        let ms = elapsed.as_millis();
        stats.max_turn_ms = stats.max_turn_ms.max(ms);
        stats.max_turn_us = stats.max_turn_us.max(elapsed.as_micros());
        if nodes == 0 && elapsed > Duration::from_millis(budget) {
            stats.over_budget += 1;
        }
        if side == expert_side {
            stats.expert_ms += ms;
        } else {
            stats.legacy_ms += ms;
        }
        let Some(p) = pos else {
            assert!(
                !(0..N * N).any(|q| legal_for(&b, q, side, rule, nc)),
                "engine returned no move on a playable board"
            );
            break;
        };
        assert!(legal_for(&b, p, side, rule, nc), "illegal engine move");
        b[p] = side;
        stats.plies += 1;
        stats.trace.push(p);
        if win(&b, p, side, rule) {
            stats.winner = side;
            break;
        }
    }
    stats
}

fn main() {
    let mut args = std::env::args().skip(1);
    let first = args
        .next()
        .map_or(0, |s| s.parse::<u64>().expect("first pair"));
    let count = args
        .next()
        .map_or(50, |s| s.parse::<u64>().expect("pair count"));
    let budget = args
        .next()
        .map_or(150, |s| s.parse::<u64>().expect("budget ms"));
    let opponent = args.next().unwrap_or_else(|| "legacy".to_owned());
    let nodes = args
        .next()
        .map_or(0, |s| s.parse::<u64>().expect("node budget"));
    assert!(matches!(
        opponent.as_str(),
        "legacy" | "vcf" | "vcf-nodes" | "pns" | "pns-nodes"
    ));
    assert!(if matches!(opponent.as_str(), "vcf-nodes" | "pns-nodes") {
        (1..=350_000).contains(&nodes)
    } else {
        nodes == 0
    });
    let budget_label = if nodes == 0 { budget } else { 0 };
    assert!((1..=1000).contains(&count) && (10..=8000).contains(&budget) && first <= 1_000_000);
    println!("pair,rule,no_center,seed,expert_side,winner,outcome,plies,expert_turns,depth_sum,max_depth,max_proof,expert_ms,legacy_ms,max_turn_ms,over_budget,budget_ms,opening,opponent,max_threat,threat_proofs,node_budget,trace,max_turn_us,pns_attempts,pns_proofs,max_pns_depth,pns_nodes,pns_checks");
    for pair in first..first + count {
        let rule = if matches!(opponent.as_str(), "pns" | "pns-nodes") {
            [Rule::Free, Rule::Exact][(pair % 2) as usize]
        } else {
            RULES[(pair % RULES.len() as u64) as usize]
        };
        let nc = pair % 3 == 1;
        let seed = mix(SEED ^ pair);
        let opening = Plan::new(seed, pair * 2, rule, nc).opening;
        let opening_text = opening
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(":");
        for side in [1, 2] {
            let r = play(&opening, rule, nc, side, budget, &opponent, nodes);
            let trace = r
                .trace
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(":");
            let outcome = if r.winner == 0 {
                "draw"
            } else if r.winner == side {
                "win"
            } else {
                "loss"
            };
            println!("{pair},{rule:?},{nc},{seed},{side},{},{outcome},{},{},{},{},{},{},{},{},{},{budget_label},{opening_text},{opponent},{},{},{nodes},{trace},{},{},{},{},{},{}", r.winner, r.plies, r.expert_turns, r.depth_sum, r.max_depth, r.max_proof, r.expert_ms, r.legacy_ms, r.max_turn_ms, r.over_budget, r.max_threat, r.threat_proofs, r.max_turn_us, r.pns_attempts, r.pns_proofs, r.max_pns_depth, r.pns_nodes, r.pns_checks);
        }
    }
}
