//! Export a deterministic JSONL dataset under the same project lock as audit.
//! Export only completed board-result self-play matches, not PvP/PvE history.
use crate::{
    data_transfer::{self as io_util, invalid, OutputDir},
    dataset_audit::with_audited_index,
};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::{
    io::{self, BufWriter, Write},
    path::Path,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportStats {
    pub matches: u64,
    pub moves: u64,
    pub excluded_matches: u64,
}
fn sql(e: rusqlite::Error) -> io::Error {
    io::Error::other(e)
}
fn decode(s: &str) -> io::Result<Value> {
    serde_json::from_str(s).map_err(io::Error::other)
}
fn write_rows(db: &Connection, out: &Path) -> io::Result<ExportStats> {
    let mp = out.join("matches.jsonl");
    let pp = out.join("moves.jsonl");
    let mut games = BufWriter::new(io_util::new_file(&mp)?);
    let mut moves = BufWriter::new(io_util::new_file(&pp)?);
    let mut stats = ExportStats {
        matches: 0,
        moves: 0,
        excluded_matches: 0,
    };
    let mut stmt = db
        .prepare("SELECT id,payload FROM records WHERE kind='matches' ORDER BY id")
        .map_err(sql)?;
    let mut rows = stmt.query([]).map_err(sql)?;
    let mut find = db
        .prepare("SELECT payload FROM records WHERE kind='moves' AND id=?1 AND ply=?2")
        .map_err(sql)?;
    while let Some(row) = rows.next().map_err(sql)? {
        let id: String = row.get(0).map_err(sql)?;
        let v = decode(&row.get::<_, String>(1).map_err(sql)?)?;
        if v["reason"] != "board" {
            stats.excluded_matches += 1;
            continue;
        }
        let rule = caro_core::parse_rule(v["rule"].as_str().unwrap_or(""))
            .ok_or_else(|| invalid("Invalid audited rule"))?;
        let positions = v["moves"]
            .as_array()
            .ok_or_else(|| invalid("Missing audited positions"))?;
        // Select game-related fields only; never export human history,
        // private settings, checkpoints, filesystem paths or credentials.
        let game = json!({"schema_version":1,"match_id":id,"rule":format!("{rule:?}"),
            "no_center":v["no_center"].as_bool().unwrap_or(false),"winner":v["winner"],
            "reason":"board","moves":positions,"level":v["level"],"date":v["date"],
            "plan":v["plan"],"batch_run":v["batch_run"],"batch_index":v["batch_index"],
            "canonical_key":v["canonical_key"],"duplicate":v["duplicate"]});
        io_util::line(&mut games, &game)?;
        stats.matches += 1;
        for (i, pos) in positions.iter().enumerate() {
            let ply = (i + 1) as i64;
            let payload: String = find
                .query_row(params![id, ply], |r| r.get(0))
                .map_err(sql)?;
            let m = decode(&payload)?;
            if m["pos"] != *pos {
                return Err(invalid("Audited position mismatch"));
            }
            let record = json!({"schema_version":1,"match_id":id,"ply":ply,"side":i%2+1,
                "pos":pos,"elapsed_ms":m["elapsed_ms"],"source":m["source"]});
            io_util::line(&mut moves, &record)?;
            stats.moves += 1;
        }
    }
    games.flush()?;
    games.get_ref().sync_all()?;
    moves.flush()?;
    moves.get_ref().sync_all()?;
    Ok(stats)
}
pub fn export(root: &Path, destination: &Path) -> io::Result<ExportStats> {
    let root = io_util::directory(root)?;
    with_audited_index(&root, |db, report| {
        if !report.training_ready() {
            return Err(invalid(
                "Dataset is invalid or incomplete; run dataset_audit and recovery before export",
            ));
        }
        let count:i64=db.query_row("SELECT count(*) FROM records WHERE kind='matches' AND json_extract(payload,'$.reason')='board'",[],|r|r.get(0)).map_err(sql)?;
        if count == 0 {
            return Err(invalid(
                "No completed board-result self-play matches to export",
            ));
        }
        let output = OutputDir::new(&root, destination)?;
        let stats = write_rows(db, &output.path)?;
        if stats.matches != count as u64 {
            return Err(invalid("Unexpected export match count"));
        }
        let (mb, mh) = io_util::hash_file(&output.path.join("matches.jsonl"), None)?;
        let (pb, ph) = io_util::hash_file(&output.path.join("moves.jsonl"), None)?;
        io_util::json_file(
            &output.path.join("manifest.json"),
            &json!({
                "schema_version":1,"format":"caro-selfplay-jsonl","selection":"completed self-play board results",
                "audit_status":"consistent","matches":stats.matches,"moves":stats.moves,
                "excluded_non_board_matches":stats.excluded_matches,
                "canonical_duplicates":"retained with original flags; not independently verified",
                "board_size":caro_core::N,"position_encoding":"zero-based row-major","side_encoding":"1=X,2=O","winner_encoding":"0=draw,1=X,2=O",
                "files":[{"path":"matches.jsonl","bytes":mb,"sha256":mh},{"path":"moves.jsonl","bytes":pb,"sha256":ph}]
            }),
        )?;
        output.finish()?;
        Ok(stats)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let d = std::env::temp_dir().join(crate::test_id());
            fs::create_dir(&d).unwrap();
            Self(d)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    const POS: [usize; 9] = [0, 30, 1, 32, 2, 34, 3, 36, 4];
    fn seed(root: &Path, id: &str, mode: &str, complete: bool) {
        let v = json!({"schema_version":1,"date":"2026-12-09","match_id":id,"mode":mode,
            "rule":"Free","no_center":false,"winner":1,"reason":"board","moves":POS,
            "private_field":"do not export"});
        crate::append(&root.join("history/2026-12-09.jsonl"), &v).unwrap();
        if mode == "BotvBot" {
            crate::append_jsonl(&root.join("selfplay/2026-12-09/matches.jsonl"), &v).unwrap();
            for (i, &p) in POS.iter().enumerate() {
                if !complete && i == 2 {
                    continue;
                }
                let day = if i < 4 { "2026-12-08" } else { "2026-12-09" };
                crate::append_jsonl(
                    &root.join(format!("selfplay/{day}/moves.jsonl")),
                    &json!({"match_id":id,"ply":i+1,"side":i%2+1,"pos":p,"mode":"watch"}),
                )
                .unwrap();
            }
        }
    }
    #[test]
    fn exports_sorted_selfplay_only_with_verified_manifest() {
        let d = Temp::new();
        let src = d.0.join("data");
        fs::create_dir(&src).unwrap();
        seed(&src, "b", "BotvBot", true);
        seed(&src, "a", "BotvBot", true);
        seed(&src, "human", "PvP", true);
        let out = d.0.join("export");
        let s = export(&src, &out).unwrap();
        assert_eq!((s.matches, s.moves, s.excluded_matches), (2, 18, 0));
        let text = fs::read_to_string(out.join("matches.jsonl")).unwrap();
        let ids = text
            .lines()
            .map(|l| decode(l).unwrap()["match_id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        assert_eq!(ids, ["a", "b"]);
        assert!(!text.contains("private_field"));
        assert!(!text.contains("human"));
        let manifest: Value =
            serde_json::from_slice(&fs::read(out.join("manifest.json")).unwrap()).unwrap();
        let (_, hash) = io_util::hash_file(&out.join("moves.jsonl"), None).unwrap();
        assert_eq!(manifest["files"][1]["sha256"], hash);
        assert!(export(&src, &out).is_err());
    }
    #[test]
    fn invalid_or_incomplete_dataset_creates_no_export() {
        let d = Temp::new();
        let src = d.0.join("data");
        fs::create_dir(&src).unwrap();
        seed(&src, "bad", "BotvBot", false);
        let out = d.0.join("export");
        assert!(export(&src, &out).is_err());
        assert!(!out.exists());
    }
    #[test]
    fn rejects_empty_and_busy_source() {
        let d = Temp::new();
        let src = d.0.join("data");
        fs::create_dir(&src).unwrap();
        let out = d.0.join("export");
        assert!(export(&src, &out).is_err());
        assert!(!out.exists());
        seed(&src, "a", "BotvBot", true);
        let lock = crate::lock_project(&src).unwrap();
        assert!(export(&src, &out).is_err());
        drop(lock);
        assert!(!out.exists());
        assert!(export(&src, &src.join("nested")).is_err());
    }
}
