//! Bounded learning sessions: a fixed seed schedule, conservative game budget,
//! time/memory guard, and prior verified failure memory. No automatic approval.
use super::*;
use crate::{append_pair, limits};
use std::fs::OpenOptions;
use std::time::Duration;

struct Budget {
    rounds: usize,
    games: usize,
    seconds: u64,
    patience: usize,
}

impl Budget {
    fn parse(args: &[String]) -> Result<Self, String> {
        if args.len() != 4 {
            return Err("expected MAX_ROUNDS MAX_GAMES MAX_SECONDS PATIENCE".into());
        }
        let num = |i: usize, max: u64| -> Result<u64, String> {
            let n = args[i].parse::<u64>().map_err(|_| "invalid budget")?;
            if !(1..=max).contains(&n) {
                return Err(format!("budget {} must be 1..={max}", i + 1));
            }
            Ok(n)
        };
        Ok(Self {
            rounds: num(0, 16)? as usize,
            games: num(1, 4096)? as usize,
            seconds: num(2, 86_400)?,
            patience: num(3, 16)? as usize,
        })
    }
}

fn game_cost(config: &Config) -> usize {
    2 * (config.champion.variants().len() * config.train_pairs + config.holdout_pairs)
}

/// Count audited experiments with no training improvement at the same
/// generation and level. Holdout outcomes are never used to tune candidates.
fn no_gain(history: &[(Config, usize)], generation: usize, level: u8) -> Result<usize, String> {
    let mut failures = 0;
    for (config, parent) in history {
        if *parent != generation || config.level != level {
            continue;
        }
        match fs::symlink_metadata(config.out.join("report.json")) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.to_string()),
            Ok(_) => {}
        }
        let report = audit::verify(config)?;
        if report["reason"] == "no_training_improvement" {
            failures += 1;
        }
    }
    Ok(failures)
}

pub(super) fn run_session(root: &Path, args: &[String]) -> Result<Value, String> {
    let state = load(root)?;
    let (generation, champion) = state.current();
    let first = prepare(root, &state, &args[..4])?;
    let budget = Budget::parse(&args[4..])?;
    let last_seed = first
        .seed
        .checked_add((budget.rounds - 1) as u64)
        .ok_or("seed schedule overflow")?;
    let deadline = Instant::now() + Duration::from_secs(budget.seconds);
    let initial_history = reservations(root, &state)?;
    let mut failures = no_gain(&initial_history, generation, first.level)?;
    let historical_failures = failures;

    let sessions = root.join("sessions");
    match fs::create_dir(&sessions) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => ensure_dir(&sessions)?,
        Err(e) => return Err(e.to_string()),
    }
    let session = sessions.join(format!("session-{:020}", first.seed));
    fs::create_dir(&session).map_err(|e| format!("cannot reserve learning session: {e}"))?;
    create_json(&session.join("plan.json"), &json!({
        "controller": "seaf-0.3.0", "generation": generation, "champion": weights(champion),
        "source_revision_claimed": state.source, "first_seed": first.seed, "last_seed": last_seed,
        "level": first.level, "train_pairs": first.train_pairs, "holdout_pairs": first.holdout_pairs,
        "max_rounds": budget.rounds, "max_games": budget.games, "max_seconds": budget.seconds,
        "patience": budget.patience, "prior_no_training_improvements": historical_failures,
        "promotion_mode": "human_review_only"
    })).map_err(|e| e.to_string())?;
    let mut events = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(session.join("events.jsonl"))
        .map_err(|e| e.to_string())?;
    let mut charged = 0;
    let mut attempts = 0;
    let mut completed = 0;
    let mut proposal = None;
    let mut reason = "round_budget_exhausted".to_owned();
    for seed in first.seed..=last_seed {
        if failures >= budget.patience {
            reason = "patience_exhausted_from_failure_memory".into();
            break;
        }
        let mut command = vec![seed.to_string()];
        command.extend_from_slice(&args[1..4]);
        let config = prepare(root, &state, &command)?;
        let cost = game_cost(&config);
        if charged + cost > budget.games {
            reason = "game_budget_exhausted".into();
            break;
        }
        if let Err(error) = limits::check(Some(deadline)) {
            reason = error;
            break;
        }
        attempts += 1;
        let history = reservations(root, &state)?;
        if let Some(blocker) = new_run_blocker(&config, generation, &history)? {
            append_pair(
                &mut events,
                &json!({"seed": seed, "event": "skipped", "reason": blocker}),
            )
            .map_err(|e| e.to_string())?;
            if blocker == "seed_already_reserved" || blocker == "opening_pool_overlap" {
                continue;
            }
            reason = blocker.into();
            break;
        }
        // Charge the worst case before running; a partial experiment cannot
        // cause a later round to exceed the declared game budget.
        charged += cost;
        append_pair(
            &mut events,
            &json!({"seed": seed, "event": "started", "charged_games": cost}),
        )
        .map_err(|e| e.to_string())?;
        match run_prepared(root, &state, &config, Some(deadline)) {
            Ok(result) => {
                completed += 1;
                let report = &result["report"];
                append_pair(
                    &mut events,
                    &json!({"seed": seed, "event": "verified", "report": report}),
                )
                .map_err(|e| e.to_string())?;
                if report["decision"] == "eligible_for_human_review" {
                    proposal = Some(seed);
                    reason = "candidate_awaiting_human_review".into();
                    break;
                }
                if report.get("holdout").is_some() {
                    reason = if config.level == 3 {
                        "level3_holdout_rejected_stop"
                    } else {
                        "screening_candidate_found_not_eligible"
                    }
                    .into();
                    break;
                }
                failures += 1;
                if failures >= budget.patience {
                    reason = "patience_exhausted_from_failure_memory".into();
                    break;
                }
            }
            Err(error) => {
                append_pair(
                    &mut events,
                    &json!({"seed": seed, "event": "failed_or_incomplete", "error": error}),
                )
                .map_err(|e| e.to_string())?;
                reason = format!("experiment_interrupted_or_invalid: {error}");
                break;
            }
        }
    }
    let report = json!({
        "controller": "seaf-0.3.0", "generation": generation, "attempts": attempts,
        "completed_experiments": completed, "max_games": budget.games,
        "charged_worst_case_games": charged, "prior_no_training_improvements": historical_failures,
        "total_no_training_improvements": failures, "candidate_seed_for_review": proposal,
        "stop_reason": reason, "production_changed": false
    });
    create_json(&session.join("report.json"), &report).map_err(|e| e.to_string())?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_bounds_and_conservative_game_count() {
        assert!(Budget::parse(&["16", "4096", "86400", "16"].map(str::to_owned)).is_ok());
        assert!(Budget::parse(&["17", "4096", "86400", "16"].map(str::to_owned)).is_err());
        assert!(Budget::parse(&["1", "0", "1", "1"].map(str::to_owned)).is_err());
        let config = Config {
            out: PathBuf::from("unused"),
            source_revision: "unused".into(),
            seed: 1,
            level: 3,
            train_pairs: 8,
            holdout_pairs: 32,
            champion: BASE,
        };
        assert_eq!(game_cost(&config), 128);
    }

    #[test]
    fn insufficient_budget_stops_without_reserving_a_game() {
        let root = super::super::tests::TestDir::new();
        init(&root.0, super::super::tests::SHA).unwrap();
        let report = run_session(
            &root.0,
            &["42", "1", "1", "2", "2", "1", "60", "2"].map(str::to_owned),
        )
        .unwrap();
        assert_eq!(report["stop_reason"], "game_budget_exhausted");
        assert_eq!(report["attempts"], 0);
        assert_eq!(report["charged_worst_case_games"], 0);
        assert!(reservations(&root.0, &load(&root.0).unwrap())
            .unwrap()
            .is_empty());
        assert!(run_session(
            &root.0,
            &["42", "1", "1", "2", "2", "1", "60", "2"].map(str::to_owned)
        )
        .is_err());
    }
}
