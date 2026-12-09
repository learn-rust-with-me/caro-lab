//! SEAF v0.4.0: an offline, bounded Champion–Challenger improvement experiment.
//! No shell execution, network access, production configuration writes or auto-deploy.
#[path = "seaf/adapter.rs"]
mod adapter;
#[path = "seaf/arena.rs"]
mod arena;
#[path = "seaf/audit.rs"]
mod audit;
#[path = "seaf/evaluation.rs"]
mod evaluation;
#[path = "seaf/limits.rs"]
mod limits;
#[path = "seaf/registry.rs"]
mod registry;

use arena::{Game, Opening, Weights};
use evaluation::Summary;
use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

const POLICY_VERSION: &str = "seaf-0.1.0";

#[derive(Debug)]
struct Config {
    out: PathBuf,
    source_revision: String,
    seed: u64,
    level: u8,
    train_pairs: usize,
    holdout_pairs: usize,
    champion: Weights,
}

impl Config {
    fn parse(args: &[String]) -> Result<Self, String> {
        if args.len() != 6 && args.len() != 8 {
            return Err("usage: seaf RUN_DIR SOURCE_SHA SEED LEVEL TRAIN_PAIRS HOLDOUT_PAIRS [ATTACK DEFENSE]".into());
        }
        let number = |i: usize| {
            args[i]
                .parse::<u64>()
                .map_err(|_| format!("invalid numeric argument {}", i + 1))
        };
        let source_revision = args[1].clone();
        if source_revision.len() != 40 || !source_revision.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("SOURCE_SHA must be a 40-character Git commit hash".into());
        }
        let level = number(3)?;
        let train = number(4)?;
        let holdout = number(5)?;
        if !(1..=3).contains(&level) || !(1..=64).contains(&train) || !(1..=128).contains(&holdout)
        {
            return Err("bounds: LEVEL 1..3, TRAIN_PAIRS 1..64, HOLDOUT_PAIRS 1..128".into());
        }
        let weight = |i: usize| -> Result<i64, String> {
            let value = number(i)?;
            if !(50..=200).contains(&value) {
                return Err("weights must be in 50..200".into());
            }
            Ok(value as i64)
        };
        let champion = if args.len() == 8 {
            Weights {
                attack: weight(6)?,
                defense: weight(7)?,
            }
        } else {
            Weights {
                attack: 100,
                defense: 100,
            }
        };
        Ok(Self {
            out: PathBuf::from(&args[0]),
            source_revision,
            seed: number(2)?,
            level: level as u8,
            train_pairs: train as usize,
            holdout_pairs: holdout as usize,
            champion,
        })
    }
}

fn weights(w: Weights) -> Value {
    json!({"attack": w.attack, "defense": w.defense})
}

fn summary(s: Summary) -> Value {
    json!({
        "pairs": s.pairs, "games_won": s.games_won, "games_drawn": s.games_drawn,
        "games_lost": s.games_lost, "pairs_won": s.pairs_won,
        "pairs_tied": s.pairs_tied, "pairs_lost": s.pairs_lost,
        "score": s.score(), "sign_tail_screen": s.sign_tail()
    })
}

fn game(g: &Game) -> Value {
    json!({
        "candidate_side": g.candidate_side, "winner": g.winner,
        "candidate_points": g.outcome.points(), "moves": g.moves,
        "elapsed_ms": g.elapsed_ms
    })
}

fn create_json(path: &Path, value: &Value) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(&bytes)?;
    file.write_all(b"\n")?;
    file.sync_all()
}

fn append_pair(journal: &mut File, value: &Value) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(value).map_err(io::Error::other)?;
    bytes.push(b'\n');
    journal.write_all(&bytes)?;
    journal.sync_all()
}

fn manifest(config: &Config, training: &[Opening], holdout: &[Opening]) -> Value {
    let variants = config.champion.variants();
    json!({
        "policy": POLICY_VERSION, "engine_version": env!("CARGO_PKG_VERSION"),
        "source_revision_claimed": config.source_revision,
        "seed": config.seed, "level": config.level, "rule": "Free",
        "champion": weights(config.champion),
        "candidate_pool": variants.iter().copied().map(weights).collect::<Vec<_>>(),
        "training_openings": training, "holdout_openings": holdout,
        "promotion_mode": "human_review_only"
    })
}

fn run(config: &Config) -> Result<Value, Box<dyn std::error::Error>> {
    run_until(config, None)
}

fn run_until(
    config: &Config,
    deadline: Option<Instant>,
) -> Result<Value, Box<dyn std::error::Error>> {
    limits::check(deadline)?;
    let pool = arena::openings(config.seed, config.train_pairs + config.holdout_pairs)?;
    let (training, holdout) = pool.split_at(config.train_pairs);
    // Refuse to overwrite or resume an existing run, even after a crash.
    fs::create_dir(&config.out)?;
    create_json(
        &config.out.join("manifest.json"),
        &manifest(config, training, holdout),
    )?;
    adapter::run(config, training, holdout, deadline)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "registry") {
        match registry::command(&args[1..]) {
            Ok(report) => println!("{report}"),
            Err(error) => {
                eprintln!("registry: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    let config = match Config::parse(&args) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    match run(&config) {
        Ok(report) => println!("{report}"),
        Err(error) => {
            eprintln!("experiment failed; do not promote from a partial run: {error}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn args() -> Vec<String> {
        [
            "run",
            "0123456789012345678901234567890123456789",
            "42",
            "1",
            "1",
            "1",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }

    #[test]
    fn config_rejects_unbounded_experiment_and_invalid_sha() {
        let mut a = args();
        assert!(Config::parse(&a).is_ok());
        a[5] = "129".into();
        assert!(Config::parse(&a).is_err());
        a[5] = "1".into();
        a[1] = "unknown".into();
        assert!(Config::parse(&a).is_err());
    }

    #[test]
    fn evidence_cannot_overwrite_existing_file() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("seaf-evidence-{}-{nonce}.json", std::process::id()));
        create_json(&path, &json!({"first": true})).unwrap();
        assert!(create_json(&path, &json!({"first": false})).is_err());
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap(),
            json!({"first": true})
        );
        fs::remove_file(path).unwrap();
    }
}
