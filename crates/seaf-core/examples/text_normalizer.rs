//! A second, non-game adapter: deterministic text-normalization experiment.
//! Synthetic fixtures demonstrate the interface, not translation quality.
use seaf_core::{
    run_experiment, ApplicationAdapter, CandidateGenerator, Evaluator, MemoryStore, Outcome,
    PairObservation, Plan, PolicyEngine, Report, Stage, Summary,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    Trim,
    Collapse,
    Uppercase,
}

struct Case {
    id: usize,
    inputs: [(String, String); 2],
}

struct TextAdapter;
impl ApplicationAdapter for TextAdapter {
    type Candidate = Method;
    type Case = Case;
    type CaseKey = usize;
    type Evidence = [bool; 4];

    fn candidate_valid(&self, _: &Method) -> bool {
        true
    }
    fn case_key(&self, case: &Case) -> usize {
        case.id
    }
}

struct Generator;
impl CandidateGenerator<TextAdapter> for Generator {
    fn generate(&self, champion: &Method) -> Result<Vec<Method>, String> {
        Ok([Method::Trim, Method::Collapse, Method::Uppercase]
            .into_iter()
            .filter(|m| m != champion)
            .collect())
    }
}

fn normalize(method: Method, input: &str) -> String {
    match method {
        Method::Trim => input.trim().to_owned(),
        Method::Collapse => input.split_whitespace().collect::<Vec<_>>().join(" "),
        Method::Uppercase => input.trim().to_uppercase(),
    }
}

struct TextEvaluator;
impl Evaluator<TextAdapter> for TextEvaluator {
    fn screen(&mut self, candidate: &Method) -> Result<bool, String> {
        Ok(normalize(*candidate, "  Rust Tiếng Việt  ") == "Rust Tiếng Việt")
    }
    fn evaluate(
        &mut self,
        champion: &Method,
        candidate: &Method,
        case: &Case,
        _: usize,
    ) -> Result<PairObservation<[bool; 4]>, String> {
        let mut outcomes = [Outcome::Draw; 2];
        let mut evidence = [false; 4];
        for (i, (input, expected)) in case.inputs.iter().enumerate() {
            let baseline = normalize(*champion, input) == *expected;
            let proposed = normalize(*candidate, input) == *expected;
            evidence[2 * i] = baseline;
            evidence[2 * i + 1] = proposed;
            outcomes[i] = match (baseline, proposed) {
                (false, true) => Outcome::Win,
                (true, false) => Outcome::Loss,
                _ => Outcome::Draw,
            };
        }
        Ok(PairObservation { outcomes, evidence })
    }
}

#[derive(Default)]
struct Journal {
    training: usize,
    holdout: usize,
    correct_candidate_outputs: usize,
    finished: bool,
}
impl MemoryStore<TextAdapter> for Journal {
    fn record(
        &mut self,
        stage: Stage,
        _: usize,
        _: &Method,
        _: &Case,
        observation: &PairObservation<[bool; 4]>,
    ) -> Result<(), String> {
        match stage {
            Stage::Training => self.training += 1,
            Stage::Holdout => self.holdout += 1,
        }
        self.correct_candidate_outputs +=
            usize::from(observation.evidence[1]) + usize::from(observation.evidence[3]);
        Ok(())
    }
    fn finish(&mut self, _: &Report<Method>) -> Result<(), String> {
        self.finished = true;
        Ok(())
    }
}

struct DemoPolicy;
impl PolicyEngine for DemoPolicy {
    fn review(
        &self,
        summary: Summary,
        expected_pairs: u32,
        regression_pass: bool,
    ) -> Vec<&'static str> {
        let mut blockers = Vec::new();
        if !regression_pass {
            blockers.push("text_regression");
        }
        if expected_pairs < 32
            || summary.pairs != expected_pairs
            || summary.score() < 0.55
            || summary.sign_tail() > 0.05
        {
            blockers.push("insufficient_text_evidence");
        }
        blockers
    }
}

fn fixtures(start: usize, count: usize) -> Vec<Case> {
    (start..start + count)
        .map(|id| Case {
            id,
            inputs: [
                (
                    format!("  Rust\t Tiếng  Việt {id} "),
                    format!("Rust Tiếng Việt {id}"),
                ),
                (
                    format!(" PDF\n document   {id} "),
                    format!("PDF document {id}"),
                ),
            ],
        })
        .collect()
}

fn experiment() -> Result<(Report<Method>, Journal), String> {
    let training = fixtures(0, 4);
    let holdout = fixtures(100, 32);
    let mut journal = Journal::default();
    let report = run_experiment(
        &TextAdapter,
        &Generator,
        &mut TextEvaluator,
        &mut journal,
        &DemoPolicy,
        Plan {
            champion: &Method::Trim,
            training: &training,
            holdout: &holdout,
            max_trials: 40,
        },
    )?;
    Ok((report, journal))
}

fn main() -> Result<(), String> {
    let (report, journal) = experiment()?;
    println!("synthetic demo: {report:?}");
    println!(
        "training pairs: {}; holdout pairs: {}; correct outputs: {}; review eligible: {}",
        journal.training,
        journal.holdout,
        journal.correct_candidate_outputs,
        report.eligible_for_human_review()
    );
    println!("No production changes. Synthetic fixtures only.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_non_game_adapter_uses_shared_runner() {
        let (report, journal) = experiment().unwrap();
        let holdout = report.holdout.as_ref().unwrap();
        assert_eq!(holdout.candidate, Method::Collapse);
        assert_eq!(holdout.summary.score(), 1.0);
        assert!(report.eligible_for_human_review());
        assert_eq!(journal.training, 4);
        assert_eq!(journal.holdout, 32);
        assert_eq!(journal.correct_candidate_outputs, 72);
        assert!(journal.finished);
        assert!(
            !report
                .training
                .iter()
                .find(|t| t.candidate == Method::Uppercase)
                .unwrap()
                .screen_pass
        );
    }
}
