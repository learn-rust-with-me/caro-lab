//! Caro-specific implementation of the universal SEAF interfaces.
//! Keep the legacy evidence schema so existing registries remain auditable.
use super::{
    append_pair, arena, create_json, evaluation, game, limits, summary, weights, Config, Game,
    Opening, Value, Weights, POLICY_VERSION,
};
use seaf_core::{
    run_experiment, ApplicationAdapter, CandidateGenerator, Evaluator, MemoryStore,
    PairObservation, Plan, PolicyEngine, Report, Stage, Summary,
};
use serde_json::json;
use std::fs::{File, OpenOptions};
use std::time::Instant;

struct CaroAdapter;
impl ApplicationAdapter for CaroAdapter {
    type Candidate = Weights;
    type Case = Opening;
    type CaseKey = Opening;
    type Evidence = [Game; 2];

    fn candidate_valid(&self, candidate: &Weights) -> bool {
        candidate.valid()
    }
    // Preserve the legacy standalone ordered-opening identity. Registered runs
    // separately enforce v0.3's stronger final-board isolation before play.
    fn case_key(&self, case: &Opening) -> Opening {
        arena::canonical(*case)
    }
}

struct Generator;
impl CandidateGenerator<CaroAdapter> for Generator {
    fn generate(&self, champion: &Weights) -> Result<Vec<Weights>, String> {
        Ok(champion.variants())
    }
}

struct CaroEvaluator<'a> {
    config: &'a Config,
    deadline: Option<Instant>,
}
impl Evaluator<CaroAdapter> for CaroEvaluator<'_> {
    fn screen(&mut self, candidate: &Weights) -> Result<bool, String> {
        limits::check(self.deadline)?;
        let passed = arena::tactical_pass(*candidate, self.config.level);
        limits::check(self.deadline)?;
        Ok(passed)
    }
    fn evaluate(
        &mut self,
        champion: &Weights,
        challenger: &Weights,
        opening: &Opening,
        index: usize,
    ) -> Result<PairObservation<[Game; 2]>, String> {
        let seed = caro_engine::diversity::mix(self.config.seed ^ index as u64);
        let a = arena::play_until(
            *opening,
            *champion,
            *challenger,
            1,
            self.config.level,
            seed,
            self.deadline,
        )?;
        let b = arena::play_until(
            *opening,
            *champion,
            *challenger,
            2,
            self.config.level,
            seed,
            self.deadline,
        )?;
        Ok(PairObservation {
            outcomes: [a.outcome, b.outcome],
            evidence: [a, b],
        })
    }
}

struct CaroPolicy(u8);
impl PolicyEngine for CaroPolicy {
    fn review(
        &self,
        holdout: Summary,
        expected_pairs: u32,
        regression_pass: bool,
    ) -> Vec<&'static str> {
        evaluation::review_gate(holdout, expected_pairs, self.0, regression_pass)
    }
}

fn report_json(config: &Config, report: &Report<Weights>) -> Value {
    let candidates: Vec<Value> = report
        .training
        .iter()
        .map(|t| {
            json!({
                "weights": weights(t.candidate), "tactical_pass": t.screen_pass,
                "training": t.summary.map(summary)
            })
        })
        .collect();
    let mut result = json!({
        "policy": POLICY_VERSION, "source_revision_claimed": config.source_revision,
        "champion": weights(config.champion), "level": config.level,
        "training": candidates, "decision": "retain_champion",
        "production_changed": false, "reason": "no_training_improvement"
    });
    if let Some(holdout) = &report.holdout {
        result["challenger"] = weights(holdout.candidate);
        result["holdout"] = summary(holdout.summary);
        result["gate_blockers"] = json!(holdout.blockers);
        result["decision"] = json!(if report.eligible_for_human_review() {
            "eligible_for_human_review"
        } else {
            "retain_champion"
        });
        result["reason"] = json!(if report.eligible_for_human_review() {
            "screen_passed_not_deployed"
        } else {
            "holdout_gate_blocked"
        });
    }
    result
}

struct CaroJournal<'a> {
    config: &'a Config,
    file: File,
    deadline: Option<Instant>,
}
impl MemoryStore<CaroAdapter> for CaroJournal<'_> {
    fn record(
        &mut self,
        stage: Stage,
        index: usize,
        candidate: &Weights,
        opening: &Opening,
        observation: &PairObservation<[Game; 2]>,
    ) -> Result<(), String> {
        limits::check(self.deadline)?;
        let seed = caro_engine::diversity::mix(self.config.seed ^ index as u64);
        append_pair(
            &mut self.file,
            &json!({
                "stage": stage.name(), "opening_index": index, "opening": opening,
                "seed": seed, "challenger": weights(*candidate),
                "games": [game(&observation.evidence[0]), game(&observation.evidence[1])]
            }),
        )
        .map_err(|e| e.to_string())?;
        eprintln!("{}: recorded opening {}", stage.name(), index);
        Ok(())
    }

    fn finish(&mut self, report: &Report<Weights>) -> Result<(), String> {
        limits::check(self.deadline)?;
        create_json(
            &self.config.out.join("report.json"),
            &report_json(self.config, report),
        )
        .map_err(|e| e.to_string())
    }
}

pub(super) fn run(
    config: &Config,
    training: &[Opening],
    holdout: &[Opening],
    deadline: Option<Instant>,
) -> Result<Value, Box<dyn std::error::Error>> {
    let mut evaluator = CaroEvaluator { config, deadline };
    let mut memory = CaroJournal {
        config,
        deadline,
        file: OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(config.out.join("pairs.jsonl"))?,
    };
    let report = run_experiment(
        &CaroAdapter,
        &Generator,
        &mut evaluator,
        &mut memory,
        &CaroPolicy(config.level),
        Plan {
            champion: &config.champion,
            training,
            holdout,
            max_trials: config.champion.variants().len() * training.len() + holdout.len(),
        },
    )?;
    Ok(report_json(config, &report))
}
