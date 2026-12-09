//! Durable, local, revision-scoped experiment registry. No network or production writes.
//! Generation records and seed reservations use exclusive creation, not overwrite.
use super::{audit, create_json, run, weights, Config, Value, Weights};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

const SCHEMA: u32 = 1;
const MAX_GENERATIONS: usize = 256;
const BASE: Weights = Weights { attack: 100, defense: 100 };

fn string<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value[key].as_str().ok_or_else(|| format!("missing string: {key}"))
}

fn number(value: &Value, key: &str) -> Result<u64, String> {
    value[key].as_u64().ok_or_else(|| format!("missing number: {key}"))
}

fn decode_weights(value: &Value) -> Result<Weights, String> {
    let w = Weights {
        attack: value["attack"].as_i64().ok_or("missing attack weight")?,
        defense: value["defense"].as_i64().ok_or("missing defense weight")?,
    };
    if !w.valid() {
        return Err("invalid weights".into());
    }
    Ok(w)
}

fn valid_sha(sha: &str) -> bool {
    sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit())
}

fn valid_reviewer(reviewer: &str) -> bool {
    !reviewer.trim().is_empty() && reviewer.len() <= 128 && !reviewer.chars().any(char::is_control)
}

fn ensure_dir(path: &Path) -> Result<(), String> {
    if !fs::symlink_metadata(path).map_err(|e| e.to_string())?.is_dir() {
        return Err(format!("not a regular directory: {}", path.display()));
    }
    Ok(())
}

fn seed_dir(root: &Path, seed: u64) -> PathBuf {
    root.join("runs").join(format!("seed-{seed:020}"))
}

fn generation_path(root: &Path, generation: usize) -> PathBuf {
    root.join("generations").join(format!("{generation:06}.json"))
}

fn reservation(config: &Config, generation: usize) -> Value {
    json!({
        "schema": SCHEMA, "generation": generation, "seed": config.seed,
        "level": config.level, "train_pairs": config.train_pairs,
        "holdout_pairs": config.holdout_pairs, "champion": weights(config.champion),
        "source_revision_claimed": config.source_revision
    })
}

fn init(root: &Path, source: &str) -> Result<Value, String> {
    if !valid_sha(source) {
        return Err("SOURCE_SHA must be a 40-character Git commit hash".into());
    }
    fs::create_dir(root).map_err(|e| e.to_string())?;
    fs::create_dir(root.join("runs")).map_err(|e| e.to_string())?;
    fs::create_dir(root.join("generations")).map_err(|e| e.to_string())?;
    let meta = json!({"schema": SCHEMA, "source_revision_claimed": source,
        "initial_champion": weights(BASE), "promotion_mode": "experimental_human_review_only"});
    create_json(&root.join("registry.json"), &meta).map_err(|e| e.to_string())?;
    Ok(meta)
}

struct State {
    source: String,
    profiles: Vec<Weights>,
    records: Vec<Value>,
}

impl State {
    fn current(&self) -> (usize, Weights) {
        (self.profiles.len() - 1, *self.profiles.last().expect("initial profile"))
    }
}

fn read_config(root: &Path, seed: u64, state: &State) -> Result<(Config, usize), String> {
    let dir = seed_dir(root, seed);
    ensure_dir(&dir)?;
    let saved = audit::read_json(&dir.join("reservation.json"))?;
    let generation = usize::try_from(number(&saved, "generation")?).map_err(|_| "invalid generation")?;
    let champion = *state.profiles.get(generation).ok_or("unknown generation")?;
    let args = vec![
        dir.join("evidence").to_string_lossy().into_owned(),
        state.source.clone(), seed.to_string(), number(&saved, "level")?.to_string(),
        number(&saved, "train_pairs")?.to_string(), number(&saved, "holdout_pairs")?.to_string(),
        champion.attack.to_string(), champion.defense.to_string(),
    ];
    let config = Config::parse(&args)?;
    if saved != reservation(&config, generation) {
        return Err("reservation does not match registry generation or revision".into());
    }
    Ok((config, generation))
}

fn verified_run(root: &Path, seed: u64, state: &State) -> Result<(Value, usize), String> {
    let (config, generation) = read_config(root, seed, state)?;
    ensure_dir(&config.out)?;
    Ok((audit::verify(&config)?, generation))
}

fn load(root: &Path) -> Result<State, String> {
    ensure_dir(root)?;
    ensure_dir(&root.join("runs"))?;
    ensure_dir(&root.join("generations"))?;
    let meta = audit::read_json(&root.join("registry.json"))?;
    let source = string(&meta, "source_revision_claimed")?.to_owned();
    if !valid_sha(&source) || meta != json!({
        "schema": SCHEMA, "source_revision_claimed": source,
        "initial_champion": weights(BASE), "promotion_mode": "experimental_human_review_only"
    }) {
        return Err("invalid registry metadata".into());
    }
    let mut state = State { source, profiles: vec![BASE], records: Vec::new() };
    let mut entries = Vec::new();
    for entry in fs::read_dir(root.join("generations")).map_err(|e| e.to_string())? {
        entries.push(entry.map_err(|e| e.to_string())?.path());
        if entries.len() > MAX_GENERATIONS {
            return Err("generation limit reached or unexpected files".into());
        }
    }
    entries.sort();
    for (i, path) in entries.into_iter().enumerate() {
        let generation = i + 1;
        if path != generation_path(root, generation) {
            return Err("missing, unexpected or non-contiguous generation record".into());
        }
        let record = audit::read_json(&path)?;
        let seed = number(&record, "seed")?;
        let reviewer = string(&record, "reviewer")?;
        let (report, parent) = verified_run(root, seed, &state)?;
        if parent != i || !valid_reviewer(reviewer) || report["decision"] != "eligible_for_human_review" {
            return Err("invalid generation approval".into());
        }
        let challenger = decode_weights(&report["challenger"])?;
        if record != generation_record(&state, seed, reviewer, challenger) {
            return Err("generation record does not match audited evidence".into());
        }
        state.profiles.push(challenger);
        state.records.push(record);
    }
    Ok(state)
}

fn generation_record(state: &State, seed: u64, reviewer: &str, challenger: Weights) -> Value {
    let (parent, champion) = state.current();
    json!({
        "schema": SCHEMA, "generation": parent + 1, "parent": parent,
        "seed": seed, "reviewer": reviewer, "previous": weights(champion),
        "champion": weights(challenger), "source_revision_claimed": state.source,
        "scope": "experimental_only"
    })
}

fn run_registered(root: &Path, args: &[String]) -> Result<Value, String> {
    let state = load(root)?;
    let (generation, champion) = state.current();
    let seed = args[0].parse::<u64>().map_err(|_| "invalid seed")?;
    let dir = seed_dir(root, seed);
    let mut command = vec![dir.join("evidence").to_string_lossy().into_owned(),
        state.source.clone(), seed.to_string()];
    command.extend_from_slice(&args[1..]);
    command.extend([champion.attack.to_string(), champion.defense.to_string()]);
    let config = Config::parse(&command)?;
    // Reserve the seed before running. A crash or failed experiment still consumes it.
    fs::create_dir(&dir).map_err(|e| format!("cannot reserve seed {seed}: {e}"))?;
    create_json(&dir.join("reservation.json"), &reservation(&config, generation))
        .map_err(|e| e.to_string())?;
    run(&config).map_err(|e| e.to_string())?;
    let verified = audit::verify(&config)?;
    Ok(json!({"seed": seed, "generation": generation, "status": "verified",
        "report": verified, "production_changed": false}))
}

fn approve(root: &Path, seed: u64, reviewer: &str) -> Result<Value, String> {
    if !valid_reviewer(reviewer) {
        return Err("reviewer must be a nonempty label of at most 128 bytes".into());
    }
    let state = load(root)?;
    let (generation, _) = state.current();
    if generation >= MAX_GENERATIONS {
        return Err("generation limit reached".into());
    }
    let (report, parent) = verified_run(root, seed, &state)?;
    if parent != generation {
        return Err("stale experiment: current champion generation has changed".into());
    }
    if report["decision"] != "eligible_for_human_review" {
        return Err("experiment did not pass the independent review gate".into());
    }
    let challenger = decode_weights(&report["challenger"])?;
    let record = generation_record(&state, seed, reviewer, challenger);
    // Concurrent approvals for the same generation cannot both create this file.
    // A partial record after a crash fails closed; do not automatically delete it.
    create_json(&generation_path(root, generation + 1), &record).map_err(|e| e.to_string())?;
    Ok(record)
}

fn list(root: &Path) -> Result<Value, String> {
    let state = load(root)?;
    let (generation, champion) = state.current();
    let mut dirs = Vec::new();
    for entry in fs::read_dir(root.join("runs")).map_err(|e| e.to_string())? {
        dirs.push(entry.map_err(|e| e.to_string())?.path());
    }
    dirs.sort();
    let mut runs = Vec::new();
    for dir in dirs {
        let seed = dir.file_name().and_then(|n| n.to_str())
            .and_then(|n| n.strip_prefix("seed-")).and_then(|s| s.parse::<u64>().ok());
        let Some(seed) = seed.filter(|s| seed_dir(root, *s) == dir) else {
            runs.push(json!({"path": dir, "status": "unexpected_entry"}));
            continue;
        };
        if let Err(error) = ensure_dir(&dir) {
            runs.push(json!({"seed": seed, "status": "invalid", "error": error}));
            continue;
        }
        // A report file may be present but corrupt; distinguish it from an
        // interrupted run. Neither state can become an experimental champion.
        match fs::symlink_metadata(dir.join("evidence/report.json")) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                runs.push(json!({"seed": seed, "status": "incomplete"}));
            }
            _ => match verified_run(root, seed, &state) {
                Ok((report, parent)) => runs.push(json!({
                    "seed": seed, "generation": parent, "status": "verified",
                    "stale": parent != generation, "report": report
                })),
                Err(error) => runs.push(json!({"seed": seed, "status": "invalid", "error": error})),
            }
        }
    }
    Ok(json!({
        "schema": SCHEMA, "source_revision_claimed": state.source,
        "generation": generation, "experimental_champion": weights(champion),
        "approvals": state.records, "runs": runs, "production_changed": false
    }))
}

pub fn command(args: &[String]) -> Result<Value, String> {
    let usage = "usage: seaf registry init ROOT SOURCE_SHA | run ROOT SEED LEVEL TRAIN_PAIRS HOLDOUT_PAIRS | list ROOT | approve ROOT SEED REVIEWER";
    match args.first().map(String::as_str) {
        Some("init") if args.len() == 3 => init(Path::new(&args[1]), &args[2]),
        Some("run") if args.len() == 6 => run_registered(Path::new(&args[1]), &args[2..]),
        Some("list") if args.len() == 2 => list(Path::new(&args[1])),
        Some("approve") if args.len() == 4 => {
            let seed = args[2].parse::<u64>().map_err(|_| "invalid seed")?;
            approve(Path::new(&args[1]), seed, &args[3])
        }
        _ => Err(usage.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TestDir(PathBuf);
    impl TestDir {
        fn new() -> Self {
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                .unwrap().as_nanos();
            Self(std::env::temp_dir().join(format!("seaf-registry-{}-{nonce}-{}",
                std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed))))
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    const SHA: &str = "0123456789012345678901234567890123456789";

    #[test]
    fn interrupted_run_consumes_seed_and_cannot_be_approved() {
        let root = TestDir::new();
        init(&root.0, SHA).unwrap();
        fs::create_dir(seed_dir(&root.0, 42)).unwrap();
        let listed = list(&root.0).unwrap();
        assert_eq!(listed["runs"][0]["status"], "incomplete");
        let args = ["42", "1", "1", "1"].map(str::to_owned);
        assert!(run_registered(&root.0, &args).is_err());
        assert!(approve(&root.0, 42, "reviewer").is_err());
        assert_eq!(load(&root.0).unwrap().current(), (0, BASE));
    }

    #[test]
    fn registry_replays_real_smoke_run_and_detects_corruption() {
        let root = TestDir::new();
        init(&root.0, SHA).unwrap();
        assert!(init(&root.0, SHA).is_err());
        let args = ["5", "1", "1", "1"].map(str::to_owned);
        let result = run_registered(&root.0, &args).unwrap();
        assert_eq!(result["status"], "verified");
        assert_eq!(list(&root.0).unwrap()["runs"][0]["status"], "verified");
        assert!(approve(&root.0, 5, "reviewer").is_err());
        assert!(run_registered(&root.0, &args).is_err());
        let report = seed_dir(&root.0, 5).join("evidence/report.json");
        let mut altered = audit::read_json(&report).unwrap();
        altered["decision"] = json!("eligible_for_human_review");
        fs::write(&report, altered.to_string()).unwrap();
        assert_eq!(list(&root.0).unwrap()["runs"][0]["status"], "invalid");
        assert!(approve(&root.0, 5, "reviewer").is_err());
    }

    #[test]
    fn corrupted_generation_chain_fails_closed() {
        let root = TestDir::new();
        init(&root.0, SHA).unwrap();
        create_json(&generation_path(&root.0, 2), &json!({})).unwrap();
        assert!(load(&root.0).is_err());
    }
}
