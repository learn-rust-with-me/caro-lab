//! SEAF v0.4 — engine-neutral, bounded, review-only experiment orchestration.
//!
//! Adapters and evaluators are trusted implementations. This library does not
//! authenticate evidence, isolate arbitrary code, or approve/deploy candidates.
#![forbid(unsafe_code)]

mod scoring;
pub use scoring::{prefer_candidate, Outcome, Summary};
use std::collections::BTreeSet;

pub const MAX_CANDIDATES: usize = 64;
pub const MAX_CASES_PER_SPLIT: usize = 128;
pub const MAX_TRIALS: usize = 4096;

/// Domain-specific configuration and stable case identity.
pub trait ApplicationAdapter {
    type Candidate: Clone + Eq;
    type Case;
    type CaseKey: Ord;
    type Evidence;

    fn candidate_valid(&self, candidate: &Self::Candidate) -> bool;
    fn case_key(&self, case: &Self::Case) -> Self::CaseKey;
}

/// The generator receives only the current champion, never the holdout set.
pub trait CandidateGenerator<A: ApplicationAdapter> {
    fn generate(&self, champion: &A::Candidate) -> Result<Vec<A::Candidate>, String>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Training,
    Holdout,
}

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Self::Training => "training",
            Self::Holdout => "holdout",
        }
    }
}

pub struct PairObservation<E> {
    pub outcomes: [Outcome; 2],
    pub evidence: E,
}

/// An independently supplied evaluator. Both measurements in a pair compare
/// the same candidate with the champion, in a balanced domain-specific setup.
pub trait Evaluator<A: ApplicationAdapter> {
    fn screen(&mut self, candidate: &A::Candidate) -> Result<bool, String>;
    fn evaluate(
        &mut self,
        champion: &A::Candidate,
        candidate: &A::Candidate,
        case: &A::Case,
        case_index: usize,
    ) -> Result<PairObservation<A::Evidence>, String>;
}

/// Passing a policy only makes a candidate eligible for review.
pub trait PolicyEngine {
    fn review(
        &self,
        holdout: Summary,
        expected_pairs: u32,
        regression_pass: bool,
    ) -> Vec<&'static str>;
}

/// The host supplies durable or in-memory evidence storage. A storage failure
/// aborts the experiment. No successful report is returned on incomplete work.
pub trait MemoryStore<A: ApplicationAdapter> {
    fn record(
        &mut self,
        stage: Stage,
        index: usize,
        candidate: &A::Candidate,
        case: &A::Case,
        observation: &PairObservation<A::Evidence>,
    ) -> Result<(), String>;

    fn finish(&mut self, report: &Report<A::Candidate>) -> Result<(), String>;
}

pub struct Plan<'a, A: ApplicationAdapter> {
    pub champion: &'a A::Candidate,
    pub training: &'a [A::Case],
    pub holdout: &'a [A::Case],
    /// Worst-case number of paired trials, not elapsed time or CPU quota.
    pub max_trials: usize,
}

#[derive(Clone, Debug)]
pub struct Training<C> {
    pub candidate: C,
    pub screen_pass: bool,
    pub summary: Option<Summary>,
}

#[derive(Clone, Debug)]
pub struct Holdout<C> {
    pub candidate: C,
    pub summary: Summary,
    pub blockers: Vec<&'static str>,
}

#[derive(Clone, Debug)]
pub struct Report<C> {
    pub training: Vec<Training<C>>,
    pub holdout: Option<Holdout<C>>,
}

impl<C> Report<C> {
    pub fn eligible_for_human_review(&self) -> bool {
        self.holdout.as_ref().is_some_and(|h| h.blockers.is_empty())
    }
}

fn validate<A: ApplicationAdapter>(
    adapter: &A,
    plan: &Plan<'_, A>,
    candidates: &[A::Candidate],
) -> Result<(), String> {
    if !adapter.candidate_valid(plan.champion) {
        return Err("invalid champion".into());
    }
    if candidates.is_empty() || candidates.len() > MAX_CANDIDATES {
        return Err("invalid candidate count".into());
    }
    for (i, candidate) in candidates.iter().enumerate() {
        if !adapter.candidate_valid(candidate)
            || candidate == plan.champion
            || candidates[..i].contains(candidate)
        {
            return Err("invalid or duplicate candidate".into());
        }
    }
    if plan.training.is_empty()
        || plan.holdout.is_empty()
        || plan.training.len() > MAX_CASES_PER_SPLIT
        || plan.holdout.len() > MAX_CASES_PER_SPLIT
        || plan.max_trials == 0
        || plan.max_trials > MAX_TRIALS
    {
        return Err("invalid experiment bounds".into());
    }
    let cost = candidates.len() * plan.training.len() + plan.holdout.len();
    if cost > plan.max_trials {
        return Err("trial budget insufficient".into());
    }
    let mut seen = BTreeSet::new();
    for case in plan.training.iter().chain(plan.holdout) {
        if !seen.insert(adapter.case_key(case)) {
            return Err("duplicate or overlapping case identity".into());
        }
    }
    Ok(())
}

struct Runner<'a, A: ApplicationAdapter, E, M> {
    evaluator: &'a mut E,
    memory: &'a mut M,
    champion: &'a A::Candidate,
}

impl<A, E, M> Runner<'_, A, E, M>
where
    A: ApplicationAdapter,
    E: Evaluator<A>,
    M: MemoryStore<A>,
{
    fn evaluate(
        &mut self,
        stage: Stage,
        candidate: &A::Candidate,
        cases: &[A::Case],
        offset: usize,
    ) -> Result<Summary, String> {
        let mut summary = Summary::default();
        for (i, case) in cases.iter().enumerate() {
            let index = offset + i;
            let observation = self
                .evaluator
                .evaluate(self.champion, candidate, case, index)?;
            self.memory
                .record(stage, index, candidate, case, &observation)?;
            summary.record(observation.outcomes[0], observation.outcomes[1]);
        }
        Ok(summary)
    }
}

/// Run a bounded experiment. Training selects exactly one candidate, if any.
/// Only that candidate is evaluated on holdout. The policy has no deployment API.
pub fn run_experiment<A, G, E, M, P>(
    adapter: &A,
    generator: &G,
    evaluator: &mut E,
    memory: &mut M,
    policy: &P,
    plan: Plan<'_, A>,
) -> Result<Report<A::Candidate>, String>
where
    A: ApplicationAdapter,
    G: CandidateGenerator<A>,
    E: Evaluator<A>,
    M: MemoryStore<A>,
    P: PolicyEngine,
{
    let candidates = generator.generate(plan.champion)?;
    validate(adapter, &plan, &candidates)?;
    let mut runner = Runner::<A, E, M> {
        evaluator,
        memory,
        champion: plan.champion,
    };
    let mut training = Vec::with_capacity(candidates.len());
    let mut selected: Option<(A::Candidate, Summary)> = None;
    for candidate in candidates {
        let screen_pass = runner.evaluator.screen(&candidate)?;
        let summary = if screen_pass {
            Some(runner.evaluate(Stage::Training, &candidate, plan.training, 0)?)
        } else {
            None
        };
        if let Some(s) = summary {
            if prefer_candidate(s, selected.as_ref().map(|(_, best)| *best)) {
                selected = Some((candidate.clone(), s));
            }
        }
        training.push(Training {
            candidate,
            screen_pass,
            summary,
        });
    }
    let holdout = if let Some((candidate, _)) = selected {
        let summary = runner.evaluate(
            Stage::Holdout,
            &candidate,
            plan.holdout,
            plan.training.len(),
        )?;
        let regression_pass =
            runner.evaluator.screen(plan.champion)? && runner.evaluator.screen(&candidate)?;
        let blockers = policy.review(summary, plan.holdout.len() as u32, regression_pass);
        Some(Holdout {
            candidate,
            summary,
            blockers,
        })
    } else {
        None
    };
    let report = Report { training, holdout };
    runner.memory.finish(&report)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Adapter;
    impl ApplicationAdapter for Adapter {
        type Candidate = u8;
        type Case = u8;
        type CaseKey = u8;
        type Evidence = ();
        fn candidate_valid(&self, c: &u8) -> bool {
            *c <= 3
        }
        fn case_key(&self, case: &u8) -> u8 {
            *case
        }
    }

    struct Generator(Vec<u8>);
    impl CandidateGenerator<Adapter> for Generator {
        fn generate(&self, _: &u8) -> Result<Vec<u8>, String> {
            Ok(self.0.clone())
        }
    }

    struct Eval {
        calls: usize,
        fail_at: Option<usize>,
    }
    impl Evaluator<Adapter> for Eval {
        fn screen(&mut self, _: &u8) -> Result<bool, String> {
            Ok(true)
        }
        fn evaluate(
            &mut self,
            _: &u8,
            candidate: &u8,
            _: &u8,
            _: usize,
        ) -> Result<PairObservation<()>, String> {
            self.calls += 1;
            if self.fail_at == Some(self.calls) {
                return Err("incomplete evaluation".into());
            }
            let outcome = if *candidate == 3 {
                Outcome::Draw
            } else {
                Outcome::Win
            };
            Ok(PairObservation {
                outcomes: [outcome; 2],
                evidence: (),
            })
        }
    }

    #[derive(Default)]
    struct Store {
        rows: Vec<(Stage, usize, u8)>,
        finished: bool,
        fail_write: bool,
    }
    impl MemoryStore<Adapter> for Store {
        fn record(
            &mut self,
            stage: Stage,
            i: usize,
            c: &u8,
            _: &u8,
            _: &PairObservation<()>,
        ) -> Result<(), String> {
            if self.fail_write {
                return Err("disk full".into());
            }
            self.rows.push((stage, i, *c));
            Ok(())
        }
        fn finish(&mut self, _: &Report<u8>) -> Result<(), String> {
            self.finished = true;
            Ok(())
        }
    }

    struct Policy;
    impl PolicyEngine for Policy {
        fn review(&self, _: Summary, _: u32, _: bool) -> Vec<&'static str> {
            vec!["demo_not_production"]
        }
    }

    fn trial(
        generator: Vec<u8>,
        training: &[u8],
        holdout: &[u8],
        max_trials: usize,
        evaluator: &mut Eval,
        store: &mut Store,
    ) -> Result<Report<u8>, String> {
        run_experiment(
            &Adapter,
            &Generator(generator),
            evaluator,
            store,
            &Policy,
            Plan {
                champion: &0,
                training,
                holdout,
                max_trials,
            },
        )
    }

    #[test]
    fn stable_selection_only_one_holdout_and_policy_blocks() {
        let mut e = Eval {
            calls: 0,
            fail_at: None,
        };
        let mut s = Store::default();
        let report = trial(vec![2, 1], &[10, 11], &[20], 5, &mut e, &mut s).unwrap();
        assert_eq!(e.calls, 5);
        assert_eq!(s.rows.last(), Some(&(Stage::Holdout, 2, 2)));
        assert_eq!(report.holdout.as_ref().unwrap().candidate, 2);
        assert!(!report.eligible_for_human_review());
        assert!(s.finished);
    }

    #[test]
    fn duplicate_candidates_cases_and_small_budget_reject_before_evaluation() {
        let mut e = Eval {
            calls: 0,
            fail_at: None,
        };
        let mut s = Store::default();
        assert!(trial(vec![1, 1], &[10], &[20], 3, &mut e, &mut s).is_err());
        assert!(trial(vec![0], &[10], &[20], 2, &mut e, &mut s).is_err());
        assert!(trial(vec![1], &[10], &[10], 2, &mut e, &mut s).is_err());
        assert!(trial(vec![1], &[10], &[20], 1, &mut e, &mut s).is_err());
        assert_eq!(e.calls, 0);
        assert!(s.rows.is_empty());
        assert!(!s.finished);
    }

    #[test]
    fn neutral_training_never_exposes_holdout() {
        let mut e = Eval {
            calls: 0,
            fail_at: None,
        };
        let mut s = Store::default();
        let report = trial(vec![3], &[10], &[20], 2, &mut e, &mut s).unwrap();
        assert!(report.holdout.is_none());
        assert_eq!(e.calls, 1);
        assert!(s.finished);
    }

    #[test]
    fn evaluator_or_store_failure_prevents_finish() {
        let mut e = Eval {
            calls: 0,
            fail_at: Some(2),
        };
        let mut s = Store::default();
        assert!(trial(vec![1], &[10], &[20], 2, &mut e, &mut s).is_err());
        assert_eq!(s.rows.len(), 1);
        assert!(!s.finished);
        let mut e = Eval {
            calls: 0,
            fail_at: None,
        };
        let mut s = Store {
            fail_write: true,
            ..Store::default()
        };
        assert!(trial(vec![1], &[10], &[20], 2, &mut e, &mut s).is_err());
        assert_eq!(e.calls, 1);
        assert!(!s.finished);
    }
}
