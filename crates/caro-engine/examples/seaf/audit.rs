//! Verify evidence by replaying legal moves and reconstructing selection and scores.
//! This is consistency validation, not cryptographic provenance or a rerun of the search.
use super::{
    arena, evaluation, manifest, summary, weights, Config, Opening, Summary, Value, Weights,
};
use caro_engine::{legal_for, win, Board, Rule, N};
use serde_json::json;
use std::fs::File;
use std::io::Read;
use std::path::Path;

const MAX_FILE: u64 = 8 * 1024 * 1024;

pub fn read_text(path: &Path) -> Result<String, String> {
    let meta = std::fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return Err(format!("not a bounded regular file: {}", path.display()));
    }
    let mut data = Vec::new();
    File::open(path)
        .and_then(|f| f.take(MAX_FILE + 1).read_to_end(&mut data))
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > MAX_FILE {
        return Err("file exceeds evidence limit".into());
    }
    String::from_utf8(data).map_err(|e| e.to_string())
}

pub fn read_json(path: &Path) -> Result<Value, String> {
    serde_json::from_str(&read_text(path)?).map_err(|e| format!("{}: {e}", path.display()))
}

fn replay(g: &Value, opening: Opening, side: u8) -> Result<evaluation::Outcome, String> {
    if g["candidate_side"].as_u64() != Some(u64::from(side)) || g["elapsed_ms"].as_u64().is_none() {
        return Err("invalid candidate side or timing".into());
    }
    let moves = g["moves"].as_array().ok_or("missing move array")?;
    if !(opening.len()..=N * N).contains(&moves.len()) {
        return Err("invalid move count".into());
    }
    let mut board: Board = [0; N * N];
    let mut winner = 0;
    for (i, value) in moves.iter().enumerate() {
        let p = value
            .as_u64()
            .filter(|p| *p < (N * N) as u64)
            .ok_or("invalid move index")? as usize;
        let turn = (i % 2 + 1) as u8;
        if winner != 0
            || (i < opening.len() && p != opening[i])
            || !legal_for(&board, p, turn, Rule::Free, false)
        {
            return Err(format!("invalid replay at ply {}", i + 1));
        }
        board[p] = turn;
        if win(&board, p, turn, Rule::Free) {
            winner = turn;
        }
    }
    if (winner == 0 && moves.len() != N * N) || g["winner"] != json!(winner) {
        return Err("incomplete game or incorrect winner".into());
    }
    let outcome = if winner == 0 {
        evaluation::Outcome::Draw
    } else if winner == side {
        evaluation::Outcome::Win
    } else {
        evaluation::Outcome::Loss
    };
    if g["candidate_points"] != json!(outcome.points()) {
        return Err("incorrect game score".into());
    }
    Ok(outcome)
}

struct Reader<'a> {
    config: &'a Config,
    lines: std::str::Lines<'a>,
}

impl Reader<'_> {
    fn evaluate(
        &mut self,
        stage: &str,
        candidate: Weights,
        openings: &[Opening],
        offset: usize,
    ) -> Result<Summary, String> {
        let mut result = Summary::default();
        for (i, &opening) in openings.iter().enumerate() {
            let index = offset + i;
            let line = self.lines.next().ok_or("missing completed pair")?;
            let pair: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
            let seed = caro_engine::diversity::mix(self.config.seed ^ index as u64);
            if pair["stage"] != json!(stage)
                || pair["opening_index"] != json!(index)
                || pair["opening"] != json!(opening)
                || pair["seed"] != json!(seed)
                || pair["challenger"] != weights(candidate)
            {
                return Err(format!("unexpected pair identity: {stage}/{index}"));
            }
            let games = pair["games"].as_array().ok_or("missing games")?;
            if games.len() != 2 {
                return Err("expected exactly two color-swapped games".into());
            }
            result.record(
                replay(&games[0], opening, 1)?,
                replay(&games[1], opening, 2)?,
            );
        }
        Ok(result)
    }
}

pub fn verify(config: &Config) -> Result<Value, String> {
    let pool = arena::openings(config.seed, config.train_pairs + config.holdout_pairs)?;
    let (training, holdout) = pool.split_at(config.train_pairs);
    if read_json(&config.out.join("manifest.json"))? != manifest(config, training, holdout) {
        return Err("manifest does not match reservation and deterministic opening pool".into());
    }
    let raw = read_text(&config.out.join("pairs.jsonl"))?;
    if !raw.is_empty() && !raw.ends_with('\n') {
        return Err("unterminated pair journal".into());
    }
    let mut reader = Reader {
        config,
        lines: raw.lines(),
    };
    let mut candidates = Vec::new();
    let mut selected: Option<(Weights, Summary)> = None;
    for variant in config.champion.variants() {
        let tactical = arena::tactical_pass(variant, config.level);
        let result = if tactical {
            Some(reader.evaluate("training", variant, training, 0)?)
        } else {
            None
        };
        candidates.push(json!({
            "weights": weights(variant), "tactical_pass": tactical,
            "training": result.map(summary)
        }));
        if let Some(s) = result {
            if seaf_core::prefer_candidate(s, selected.as_ref().map(|(_, best)| *best)) {
                selected = Some((variant, s));
            }
        }
    }
    let mut expected = json!({
        "policy": super::POLICY_VERSION, "source_revision_claimed": config.source_revision,
        "champion": weights(config.champion), "level": config.level,
        "training": candidates, "decision": "retain_champion",
        "production_changed": false, "reason": "no_training_improvement"
    });
    if let Some((challenger, _)) = selected {
        let validated = reader.evaluate("holdout", challenger, holdout, config.train_pairs)?;
        let tactical = arena::tactical_pass(config.champion, config.level)
            && arena::tactical_pass(challenger, config.level);
        let blockers = evaluation::review_gate(
            validated,
            config.holdout_pairs as u32,
            config.level,
            tactical,
        );
        expected["challenger"] = weights(challenger);
        expected["holdout"] = summary(validated);
        expected["gate_blockers"] = json!(blockers);
        expected["decision"] = json!(if blockers.is_empty() {
            "eligible_for_human_review"
        } else {
            "retain_champion"
        });
        expected["reason"] = json!(if blockers.is_empty() {
            "screen_passed_not_deployed"
        } else {
            "holdout_gate_blocked"
        });
    }
    if reader.lines.next().is_some() {
        return Err("unexpected extra pair records".into());
    }
    // Round trip with the same JSON parser as the persisted report.
    let normalized: Value =
        serde_json::from_str(&expected.to_string()).map_err(|e| e.to_string())?;
    if read_json(&config.out.join("report.json"))? != normalized {
        return Err("report does not match independently reconstructed evidence".into());
    }
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_incomplete_and_wrong_winner() {
        let opening = [112, 113, 127, 128];
        let mut game = json!({"candidate_side": 1, "winner": 0, "elapsed_ms": 0,
            "candidate_points": 1, "moves": opening});
        assert!(replay(&game, opening, 1).is_err());
        game["winner"] = json!(1);
        assert!(replay(&game, opening, 1).is_err());
    }

    #[test]
    fn rejects_illegal_move_and_post_win() {
        let opening = [0, 30, 1, 32];
        let moves = [0, 30, 1, 32, 2, 34, 3, 36, 4];
        let mut g = json!({"candidate_side": 1, "winner": 1, "elapsed_ms": 1,
            "candidate_points": 2, "moves": moves});
        assert_eq!(replay(&g, opening, 1).unwrap(), evaluation::Outcome::Win);
        g["moves"] = json!([0, 30, 1, 32, 2, 34, 3, 36, 4, 38]);
        assert!(replay(&g, opening, 1).is_err());
        g["moves"] = json!([0, 30, 1, 32, 2, 34, 3, 36, 0]);
        assert!(replay(&g, opening, 1).is_err());
    }
}
