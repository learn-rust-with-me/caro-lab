//! Opt-in mapping from the actual Expert solver result to untrusted evidence.
//! The solver's proven_win flag is diagnostic, not an independent proof.
use crate::certification::{certify_move, replay, Config, Limits, Report};
use crate::expert::{search_expert, ExpertLimits, ExpertResult};
use crate::SearchControl;

#[derive(Debug)]
pub struct ExpertWitnessReport {
    pub engine: Option<ExpertResult>,
    pub witness: Report,
}

/// Replay first, invoke the existing Expert implementation unchanged,
/// then construct evidence for exactly its returned move. The two
/// budgets remain separate; the same optional cancellation/deadline
/// applies to both. The witness must still pass independent Lean CI.
pub fn search_expert_with_witness<'a>(
    cfg: Config,
    history: &[usize],
    search_limits: ExpertLimits,
    witness_limits: Limits,
    control: Option<&'a SearchControl<'a>>,
) -> ExpertWitnessReport {
    let Some(board) = replay(cfg, history) else {
        return ExpertWitnessReport {
            engine: None,
            witness: Report::InvalidHistory,
        };
    };
    let engine = search_expert(
        board,
        cfg.attacker,
        cfg.rule,
        cfg.no_center,
        search_limits,
        control,
    );
    let witness = match engine.best_move {
        Some(candidate) => certify_move(cfg, history, candidate, witness_limits, control),
        None => Report::Unknown { visited_nodes: 0 },
    };
    ExpertWitnessReport {
        engine: Some(engine),
        witness,
    }
}
