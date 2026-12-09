//! Offline, read-only dataset cross-validation using a disposable disk index.
//! The project lock is held for the entire audit. No recovery is performed.
use caro_core::{self as rules, Rule, N};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, BufRead, BufReader, Read},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_LINE: u64 = crate::MAX_JSONL_BYTES as u64;
const MAX_DIAGNOSTICS: usize = 50;

#[derive(Debug, Default)]
pub struct RowCounts {
    pub valid: u64,
    pub invalid: u64,
    pub duplicates: u64,
}
impl RowCounts {
    fn json(&self) -> Value {
        json!({"valid":self.valid,"invalid":self.invalid,"duplicate":self.duplicates})
    }
}

#[derive(Debug, Default)]
pub struct AuditReport {
    pub history: RowCounts,
    pub moves: RowCounts,
    pub matches: RowCounts,
    pub missing_moves: u64,
    pub extra_moves: u64,
    pub mismatched_moves: u64,
    pub missing_history: u64,
    pub missing_matches: u64,
    pub mismatched_history: u64,
    pub active_batch: bool,
    pub active_run: Option<String>,
    pub invalid_journal: u64,
    pub journal_mismatch: u64,
    pub pending_projection: u64,
    pub active_prefix_moves: u64,
    pub unresolved_moves: u64,
    pub store_present: bool,
    pub store_errors: u64,
    pub pending_commits: u64,
    pub legacy_pending: bool,
    pub diagnostics: Vec<String>,
}
impl AuditReport {
    pub fn has_errors(&self) -> bool {
        [&self.history, &self.moves, &self.matches]
            .iter()
            .any(|c| c.invalid > 0 || c.duplicates > 0)
            || self.missing_moves > 0
            || self.extra_moves > 0
            || self.mismatched_moves > 0
            || self.missing_history > 0
            || self.missing_matches > 0
            || self.mismatched_history > 0
            || self.invalid_journal > 0
            || self.journal_mismatch > 0
            || self.store_errors > 0
    }

    /// Incomplete or abandoned games are not automatically corruption, but
    /// this audit does not certify the whole dataset for training while any
    /// unresolved data or active recovery exists.
    pub fn has_pending(&self) -> bool {
        self.active_batch
            || self.pending_projection > 0
            || self.unresolved_moves > 0
            || self.pending_commits > 0
            || self.legacy_pending
    }

    pub fn training_ready(&self) -> bool {
        !self.has_errors() && !self.has_pending()
    }

    pub fn json(&self) -> Value {
        json!({
            "schema_version":1,
            "status":if self.has_errors() {"invalid"} else if self.has_pending() {"incomplete"} else {"consistent"},
            "training_ready":self.training_ready(),
            "history":self.history.json(), "moves":self.moves.json(), "matches":self.matches.json(),
            "cross_validation":{
                "missing_moves":self.missing_moves,"extra_moves":self.extra_moves,
                "mismatched_moves":self.mismatched_moves,"missing_history":self.missing_history,
                "missing_matches":self.missing_matches,"mismatched_history":self.mismatched_history
            },
            "recovery":{
                "active_batch":self.active_batch,"active_run":self.active_run,"invalid_journal":self.invalid_journal,
                "journal_mismatch":self.journal_mismatch,"pending_projection":self.pending_projection,
                "active_prefix_moves":self.active_prefix_moves,"unresolved_moves":self.unresolved_moves,
                "store_present":self.store_present,"store_errors":self.store_errors,
                "pending_commits":self.pending_commits,"legacy_pending":self.legacy_pending
            },
            "diagnostics":self.diagnostics,
            "diagnostic_limit":MAX_DIAGNOSTICS
        })
    }

    fn note(&mut self, message: String) {
        if self.diagnostics.len() < MAX_DIAGNOSTICS {
            self.diagnostics.push(message);
        }
    }
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> io::Result<Self> {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "caro-cross-audit-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("Audit scratch cleanup: {e}");
        }
    }
}
fn sql(e: rusqlite::Error) -> io::Error {
    io::Error::other(e)
}
fn invalid(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}
fn parse(s: &str) -> io::Result<Value> {
    serde_json::from_str(s).map_err(io::Error::other)
}

fn match_id(v: &Value) -> Option<&str> {
    v["match_id"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 512)
}
fn rule(v: &Value) -> Option<Rule> {
    rules::parse_rule(v["rule"].as_str()?)
}
fn no_center(v: &Value) -> bool {
    v["no_center"].as_bool().unwrap_or(false)
}
fn day_shape(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}
fn valid_move(v: &Value) -> bool {
    match_id(v).is_some()
        && v["ply"].as_u64().is_some_and(|p| {
            (1..=(N * N) as u64).contains(&p) && v["side"].as_u64() == Some((p - 1) % 2 + 1)
        })
        && v["pos"].as_u64().is_some_and(|p| p < (N * N) as u64)
        && (v["rule"].is_null() || rule(v).is_some())
        && (v["no_center"].is_null() || v["no_center"].is_boolean())
}
fn no_legal_move(v: &Value) -> bool {
    let Some(r) = rule(v) else {
        return false;
    };
    let Some(moves) = v["moves"].as_array() else {
        return false;
    };
    if v["winner"].as_u64() != Some(0) || moves.len() >= N * N {
        return false;
    }
    let mut b = [0; N * N];
    for (i, m) in moves.iter().enumerate() {
        let side = (i % 2 + 1) as u8;
        let Some(pos) = m.as_u64().filter(|&p| p < (N * N) as u64) else {
            return false;
        };
        let p = pos as usize;
        if !rules::legal_for(&b, p, side, r, no_center(v)) {
            return false;
        }
        b[p] = side;
        if rules::win(&b, p, side, r) {
            return false;
        }
    }
    !(0..N * N).any(|p| rules::legal_for(&b, p, (moves.len() % 2 + 1) as u8, r, no_center(v)))
}
fn valid_match(v: &Value) -> bool {
    match_id(v).is_some()
        && (v["mode"].is_null() || v["mode"] == "BotvBot")
        && if v["reason"] == "no_legal_move" {
            no_legal_move(v)
        } else {
            super::valid_record(v)
        }
}
fn valid_history(v: &Value) -> bool {
    match_id(v).is_some() && super::valid_record(v)
}
fn selfplay(v: &Value) -> bool {
    v["mode"] == "BotvBot" || !v["batch_run"].is_null()
}

/// A capped reader never allocates an entire unbounded damaged line.
fn lines(
    path: &Path,
    mut visit: impl FnMut(u64, Option<Value>) -> io::Result<()>,
) -> io::Result<()> {
    let mut reader = BufReader::new(crate::open_data_file(path)?);
    let mut line = Vec::new();
    let mut n = 0;
    loop {
        line.clear();
        let bytes = (&mut reader)
            .take(MAX_LINE + 1)
            .read_until(b'\n', &mut line)?;
        if bytes == 0 {
            break;
        }
        n += 1;
        if bytes as u64 > MAX_LINE {
            return Err(invalid(&format!(
                "Oversized line: {}:{n}; source retained",
                path.display()
            )));
        }
        if line.iter().all(|x| x.is_ascii_whitespace()) {
            continue;
        }
        visit(n, serde_json::from_slice(&line).ok())?;
    }
    Ok(())
}
fn index(path: &Path) -> io::Result<Connection> {
    let db = Connection::open(path).map_err(sql)?;
    db.execute_batch(
        "PRAGMA cache_size=-4096; PRAGMA temp_store=FILE;
         CREATE TABLE records(
             kind TEXT NOT NULL,id TEXT NOT NULL,ply INTEGER NOT NULL,
             day TEXT NOT NULL,payload TEXT NOT NULL,location TEXT NOT NULL,
             PRIMARY KEY(kind,id,ply)
         ) WITHOUT ROWID;",
    )
    .map_err(sql)?;
    Ok(db)
}
fn insert(db: &Connection, kind: &str, v: &Value, day: &str, location: &str) -> io::Result<bool> {
    let id = match_id(v).ok_or_else(|| invalid("Missing match ID"))?;
    let ply = if kind == "moves" || kind == "journal_moves" {
        v["ply"].as_i64().ok_or_else(|| invalid("Missing ply"))?
    } else {
        0
    };
    let payload = serde_json::to_string(v).map_err(io::Error::other)?;
    Ok(db.execute(
        "INSERT OR IGNORE INTO records(kind,id,ply,day,payload,location) VALUES (?1,?2,?3,?4,?5,?6)",
        params![kind,id,ply,day,payload,location]
    ).map_err(sql)?==1)
}
struct Entry {
    day: String,
    value: Value,
    location: String,
}
fn lookup(db: &Connection, kind: &str, id: &str, ply: i64) -> io::Result<Option<Entry>> {
    let row: Option<(String, String, String)> = db
        .query_row(
            "SELECT day,payload,location FROM records WHERE kind=?1 AND id=?2 AND ply=?3",
            params![kind, id, ply],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(sql)?;
    row.map(|(day, payload, location)| {
        Ok(Entry {
            day,
            value: parse(&payload)?,
            location,
        })
    })
    .transpose()
}
fn count_for<'a>(report: &'a mut AuditReport, kind: &str) -> &'a mut RowCounts {
    match kind {
        "history" => &mut report.history,
        "moves" => &mut report.moves,
        _ => &mut report.matches,
    }
}
fn scan(
    db: &Connection,
    path: &Path,
    kind: &str,
    day: &str,
    report: &mut AuditReport,
) -> io::Result<()> {
    lines(path, |n, parsed| {
        let loc = format!("{}:{n}", path.display());
        let v = parsed
            .filter(|v| match kind {
                "history" => valid_history(v),
                "moves" => valid_move(v),
                _ => valid_match(v),
            })
            .filter(|v| {
                // Old records can omit date; explicit dates must agree with
                // daily filenames when a daily date is available.
                v["date"].is_null()
                    || (v["date"].as_str().is_some_and(day_shape)
                        && (!day_shape(day) || v["date"].as_str() == Some(day)))
            });
        if let Some(v) = v {
            if insert(db, kind, &v, day, &loc)? {
                count_for(report, kind).valid += 1;
            } else {
                count_for(report, kind).duplicates += 1;
                report.note(format!("Duplicate {kind}: {loc}"));
            }
        } else {
            count_for(report, kind).invalid += 1;
            report.note(format!("Invalid {kind}: {loc}"));
        }
        Ok(())
    })
}

fn visit_dir(dir: &Path, mut f: impl FnMut(fs::DirEntry) -> io::Result<()>) -> io::Result<()> {
    crate::check_data_directory(dir)?;
    match fs::read_dir(dir) {
        Ok(entries) => {
            for entry in entries {
                f(entry?)?;
            }
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}
fn scan_daily(db: &Connection, root: &Path, report: &mut AuditReport) -> io::Result<()> {
    visit_dir(&root.join("history"), |e| {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) == Some("jsonl") {
            let day = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            scan(db, &p, "history", day, report)?;
        }
        Ok(())
    })?;
    visit_dir(&root.join("selfplay"), |e| {
        if !e.file_type()?.is_dir() {
            return Ok(());
        }
        let name = e.file_name();
        let day = name.to_str().unwrap_or("");
        for kind in ["moves", "matches"] {
            let path = e.path().join(format!("{kind}.jsonl"));
            match fs::symlink_metadata(&path) {
                Ok(m) if m.is_file() => scan(db, &path, kind, day, report)?,
                Ok(_) => return Err(invalid("Unexpected self-play log file type")),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    })
}

struct Active {
    run: String,
    count: u64,
    rule: Rule,
    nc: bool,
    index: u64,
    board: rules::Board,
    moves: Vec<usize>,
    winner: u8,
}
impl Active {
    fn header(v: &Value) -> Option<Self> {
        let run = v["run"]
            .as_str()
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 128
                    && s.bytes().all(|c| c.is_ascii_digit() || c == b'-')
            })?
            .to_owned();
        if v["kind"] != "header"
            || v["version"] != 1
            || v["seed"].as_u64().is_none()
            || v["engine"].as_str().filter(|s| !s.is_empty()).is_none()
        {
            return None;
        }
        Some(Self {
            run,
            count: v["count"].as_u64().filter(|n| (1..=10000).contains(n))?,
            rule: rule(v)?,
            nc: v["nc"].as_bool()?,
            index: 0,
            board: [0; N * N],
            moves: Vec::new(),
            winner: 0,
        })
    }
    fn accept(&mut self, event: &Value) -> Option<&'static str> {
        let day = event["date"].as_str().filter(|s| day_shape(s))?;
        let v = &event["record"];
        if self.index >= self.count
            || match_id(v) != Some(format!("{}-{}", self.run, self.index).as_str())
            || v["batch_run"].as_str() != Some(self.run.as_str())
            || rule(v) != Some(self.rule)
            || v["no_center"].as_bool() != Some(self.nc)
        {
            return None;
        }
        match event["kind"].as_str()? {
            "move" => {
                let p = v["pos"].as_u64().filter(|&p| p < (N * N) as u64)? as usize;
                let side = (self.moves.len() % 2 + 1) as u8;
                if self.winner != 0
                    || !valid_move(v)
                    || v["ply"].as_u64() != Some(self.moves.len() as u64 + 1)
                    || !rules::legal_for(&self.board, p, side, self.rule, self.nc)
                {
                    return None;
                }
                self.board[p] = side;
                self.moves.push(p);
                if rules::win(&self.board, p, side, self.rule) {
                    self.winner = side;
                }
                Some("journal_moves")
            }
            "match" => {
                if !valid_match(v)
                    || v["date"].as_str() != Some(day)
                    || v["moves"] != json!(self.moves)
                    || v["winner"].as_u64() != Some(self.winner as u64)
                    || v["batch_index"].as_u64() != Some(self.index)
                    || (v["reason"] != "board" && v["reason"] != "no_legal_move")
                {
                    return None;
                }
                self.index += 1;
                self.board = [0; N * N];
                self.moves.clear();
                self.winner = 0;
                Some("journal_matches")
            }
            _ => None,
        }
    }
}
fn scan_active(db: &Connection, root: &Path, report: &mut AuditReport) -> io::Result<()> {
    let path = root.join("checkpoints/selfplay-active.jsonl");
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
        Ok(m) if !m.is_file() => return Err(invalid("Invalid active journal file type")),
        Ok(_) => {}
    }
    report.active_batch = true;
    let mut header: Option<Active> = None;
    let mut seen_header = false;
    let mut broken = false;
    lines(&path, |n, v| {
        if broken {
            return Ok(());
        }
        if !seen_header {
            seen_header = true;
            header = v.as_ref().and_then(Active::header);
            if let Some(h) = &header {
                report.active_run = Some(h.run.clone());
            } else {
                broken = true;
            }
        } else if let Some((event, kind)) = v
            .as_ref()
            .and_then(|event| header.as_mut()?.accept(event).map(|kind| (event, kind)))
        {
            let day = event["date"].as_str().unwrap_or("");
            if !insert(
                db,
                kind,
                &event["record"],
                day,
                &format!("{}:{n}", path.display()),
            )? {
                broken = true;
            }
        } else {
            broken = true;
        }
        if broken {
            report.invalid_journal += 1;
            report.note(format!(
                "Invalid active journal at {}:{n}; later events not trusted",
                path.display()
            ));
        }
        Ok(())
    })?;
    if !seen_header {
        report.invalid_journal += 1;
        report.note("Active journal is empty".into());
    }
    Ok(())
}

fn optional_eq(a: &Value, b: &Value, field: &str) -> bool {
    a[field].is_null() || b[field].is_null() || a[field] == b[field]
}
fn same_match(a: &Value, b: &Value) -> bool {
    a["moves"] == b["moves"]
        && a["winner"] == b["winner"]
        && rule(a) == rule(b)
        && no_center(a) == no_center(b)
        && [
            "reason",
            "mode",
            "date",
            "level",
            "batch_run",
            "batch_index",
            "plan",
        ]
        .iter()
        .all(|f| optional_eq(a, b, f))
}
fn same_move(m: &Value, game: &Value, p: &Value) -> bool {
    let expected_mode = if game["batch_run"].is_null() {
        "watch"
    } else {
        "batch"
    };
    m["pos"] == *p
        && (m["rule"].is_null() || rule(m) == rule(game))
        && (m["no_center"].is_null() || m["no_center"].as_bool() == Some(no_center(game)))
        && (m["mode"].is_null() || m["mode"] == expected_mode)
        && (m["batch_run"].is_null() || m["batch_run"] == game["batch_run"])
        && ["level", "plan"].iter().all(|f| optional_eq(m, game, f))
}

/// All lookups are across dates. At most a single game and move are decoded
/// at once; no dataset-sized HashMap or Vec is retained in memory.
fn cross(db: &Connection, report: &mut AuditReport) -> io::Result<()> {
    {
        let mut stmt = db
            .prepare("SELECT id,payload,location FROM records WHERE kind='matches' ORDER BY id")
            .map_err(sql)?;
        let mut rows = stmt.query([]).map_err(sql)?;
        while let Some(row) = rows.next().map_err(sql)? {
            let id: String = row.get(0).map_err(sql)?;
            let v = parse(&row.get::<_, String>(1).map_err(sql)?)?;
            let loc: String = row.get(2).map_err(sql)?;
            let positions = v["moves"]
                .as_array()
                .ok_or_else(|| invalid("Missing validated moves"))?;
            for (i, pos) in positions.iter().enumerate() {
                let ply = (i + 1) as i64;
                match lookup(db, "moves", &id, ply)? {
                    None => {
                        // A verified active journal can explain an unprojected
                        // move, but only if that move agrees with the match.
                        let pending = if report.invalid_journal == 0 {
                            lookup(db, "journal_moves", &id, ply)?
                                .is_some_and(|e| same_move(&e.value, &v, pos))
                        } else {
                            false
                        };
                        if !pending {
                            report.missing_moves += 1;
                            report.note(format!("Missing move {id} ply {ply}: {loc}"));
                        }
                    }
                    Some(m) if !same_move(&m.value, &v, pos) => {
                        report.mismatched_moves += 1;
                        report.note(format!("Move mismatch {id} ply {ply}: {}", m.location));
                    }
                    _ => {}
                }
            }
            let extra: i64 = db
                .query_row(
                    "SELECT count(*) FROM records WHERE kind='moves' AND id=?1 AND ply>?2",
                    params![id, positions.len() as i64],
                    |r| r.get(0),
                )
                .map_err(sql)?;
            if extra > 0 {
                report.extra_moves += extra as u64;
                report.note(format!("Extra moves {id}: {extra}"));
            }
            match lookup(db, "history", &id, 0)? {
                Some(h)
                    if v["reason"] == "no_legal_move"
                        || !same_match(&v, &h.value)
                        || (!h.value["mode"].is_null() && !selfplay(&h.value)) =>
                {
                    report.mismatched_history += 1;
                    report.note(format!("History mismatch {id}: {}", h.location));
                }
                None if v["reason"] != "no_legal_move" => {
                    // Completed active batch match may still await projection.
                    let pending = (report.invalid_journal == 0
                        && lookup(db, "journal_matches", &id, 0)?.is_some_and(|e| e.value == v))
                        || lookup(db, "pending_store", &id, 0)?.is_some_and(|e| e.value == v);
                    if !pending {
                        report.missing_history += 1;
                        report.note(format!("Missing history {id}: {loc}"));
                    }
                }
                _ => {}
            }
        }
    }
    {
        let mut stmt = db
            .prepare("SELECT id,payload,location FROM records WHERE kind='history' ORDER BY id")
            .map_err(sql)?;
        let mut rows = stmt.query([]).map_err(sql)?;
        while let Some(row) = rows.next().map_err(sql)? {
            let id: String = row.get(0).map_err(sql)?;
            let v = parse(&row.get::<_, String>(1).map_err(sql)?)?;
            let loc: String = row.get(2).map_err(sql)?;
            if selfplay(&v) && lookup(db, "matches", &id, 0)?.is_none() {
                let pending = (report.invalid_journal == 0
                    && lookup(db, "journal_matches", &id, 0)?
                        .is_some_and(|e| same_match(&e.value, &v)))
                    || lookup(db, "pending_store", &id, 0)?.is_some_and(|e| e.value == v);
                if !pending {
                    report.missing_matches += 1;
                    report.note(format!("Missing self-play match {id}: {loc}"));
                }
            }
        }
    }
    // An incomplete/abandoned watch game is not assumed to be corrupt.
    // Exact events in a valid active batch are separately identified.
    {
        let mut stmt = db
            .prepare(
                "SELECT m.id,m.ply,m.day,m.payload,m.location FROM records m
            WHERE m.kind='moves' AND NOT EXISTS(SELECT 1 FROM records g
            WHERE g.kind='matches' AND g.id=m.id AND g.ply=0)",
            )
            .map_err(sql)?;
        let mut rows = stmt.query([]).map_err(sql)?;
        while let Some(row) = rows.next().map_err(sql)? {
            let id: String = row.get(0).map_err(sql)?;
            let ply: i64 = row.get(1).map_err(sql)?;
            let day: String = row.get(2).map_err(sql)?;
            let v = parse(&row.get::<_, String>(3).map_err(sql)?)?;
            let loc: String = row.get(4).map_err(sql)?;
            if report.invalid_journal == 0
                && lookup(db, "journal_moves", &id, ply)?
                    .is_some_and(|e| e.value == v && e.day == day)
            {
                report.active_prefix_moves += 1;
            } else {
                report.unresolved_moves += 1;
                report.note(format!(
                    "Move without completed match {id} ply {ply}: {loc}"
                ));
            }
        }
    }
    Ok(())
}

fn compare_active(db: &Connection, report: &mut AuditReport) -> io::Result<()> {
    if !report.active_batch || report.invalid_journal > 0 {
        return Ok(());
    }
    let mut stmt = db
        .prepare(
            "SELECT kind,id,ply,day,payload FROM records
        WHERE kind IN ('journal_moves','journal_matches')",
        )
        .map_err(sql)?;
    let mut rows = stmt.query([]).map_err(sql)?;
    while let Some(row) = rows.next().map_err(sql)? {
        let kind: String = row.get(0).map_err(sql)?;
        let id: String = row.get(1).map_err(sql)?;
        let ply: i64 = row.get(2).map_err(sql)?;
        let day: String = row.get(3).map_err(sql)?;
        let v = parse(&row.get::<_, String>(4).map_err(sql)?)?;
        let projection = if kind == "journal_moves" {
            "moves"
        } else {
            "matches"
        };
        match lookup(db, projection, &id, ply)? {
            Some(e) if e.value == v && e.day == day => {}
            Some(_) => {
                report.journal_mismatch += 1;
                report.note(format!(
                    "Active journal differs from {projection}: {id} ply {ply}"
                ));
            }
            None => {
                report.pending_projection += 1;
            }
        }
        if kind == "journal_matches" && v["reason"] == "board" {
            match lookup(db, "history", &id, 0)? {
                Some(e) if e.value == v && e.day == day => {}
                Some(_) => {
                    report.journal_mismatch += 1;
                    report.note(format!("Journal/history mismatch {id}"));
                }
                None => {
                    report.pending_projection += 1;
                }
            }
        }
    }
    // The journal is authoritative for its active run in both directions.
    // Projection-only events for that run are not a valid recovery prefix.
    if let Some(run) = report.active_run.clone() {
        let mut stmt=db.prepare("SELECT kind,id,ply,payload FROM records WHERE kind IN ('moves','matches') AND id LIKE ?1").map_err(sql)?;
        let pattern = format!("{run}-%");
        let mut rows = stmt.query([&pattern]).map_err(sql)?;
        while let Some(row) = rows.next().map_err(sql)? {
            let kind: String = row.get(0).map_err(sql)?;
            let id: String = row.get(1).map_err(sql)?;
            let ply: i64 = row.get(2).map_err(sql)?;
            let v = parse(&row.get::<_, String>(3).map_err(sql)?)?;
            if v["batch_run"].as_str() != Some(run.as_str()) {
                continue;
            }
            let source = if kind == "moves" {
                "journal_moves"
            } else {
                "journal_matches"
            };
            if lookup(db, source, &id, ply)?.is_none() {
                report.journal_mismatch += 1;
                report.note(format!(
                    "Projection without active journal event: {id} ply {ply}"
                ));
            }
        }
    }
    Ok(())
}

/// Inspect the new durable history store without creating or migrating it.
fn compare_store(db: &Connection, root: &Path, report: &mut AuditReport) -> io::Result<()> {
    let path = root.join("checkpoints/history-commits.sqlite");
    let legacy = root.join("history-pending.json");
    report.legacy_pending = legacy.exists();
    if report.legacy_pending {
        report.note("Legacy pending history exists; run recovery separately".into());
    }
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
        Ok(m) if !m.is_file() => return Err(invalid("Unexpected history commit store type")),
        Ok(_) => {}
    }
    report.store_present = true;
    let store =
        Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(sql)?;
    store
        .execute_batch("PRAGMA query_only=ON; PRAGMA cache_size=-4096; PRAGMA temp_store=FILE;")
        .map_err(sql)?;
    let version: i64 = store
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(sql)?;
    if version != 1 {
        report.store_errors += 1;
        report.note(format!("Unsupported commit-store schema {version}"));
        return Ok(());
    }
    let check: String = store
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(sql)?;
    if check != "ok" {
        report.store_errors += 1;
        report.note("Commit-store integrity_check failed".into());
        return Ok(());
    }
    {
        let mut stmt = store
            .prepare(
                "SELECT id,CASE WHEN length(CAST(payload AS BLOB))<1048576
            THEN payload ELSE NULL END,day,projected,conflict FROM history_commits ORDER BY id",
            )
            .map_err(sql)?;
        let mut rows = stmt.query([]).map_err(sql)?;
        while let Some(row) = rows.next().map_err(sql)? {
            let id: String = row.get(0).map_err(sql)?;
            let payload: Option<String> = row.get(1).map_err(sql)?;
            let day: Option<String> = row.get(2).map_err(sql)?;
            let projected: i64 = row.get(3).map_err(sql)?;
            let conflict: i64 = row.get(4).map_err(sql)?;
            if projected == 0 {
                report.pending_commits += 1;
            }
            let v = payload
                .as_deref()
                .and_then(|s| serde_json::from_str::<Value>(s).ok());
            let Some(v) = v.filter(|v| {
                valid_history(v)
                    && match_id(v) == Some(id.as_str())
                    && day
                        .as_deref()
                        .is_none_or(|d| v["date"].as_str() == Some(d) && day_shape(d))
            }) else {
                report.store_errors += 1;
                report.note(format!("Invalid commit payload {id}"));
                continue;
            };
            if conflict != 0 || !(0..=1).contains(&projected) {
                report.store_errors += 1;
                report.note(format!("Conflicting commit {id}"));
            }
            if projected == 0 && conflict == 0 {
                insert(
                    db,
                    "pending_store",
                    &v,
                    day.as_deref().unwrap_or(""),
                    "SQLite pending commit",
                )?;
            }
            match lookup(db, "history", &id, 0)? {
                Some(e) if e.value != v || day.as_deref().is_some_and(|d| e.day != d) => {
                    report.store_errors += 1;
                    report.note(format!("Commit/history mismatch {id}"));
                }
                None if projected == 1 => {
                    report.store_errors += 1;
                    report.note(format!("Projected commit missing from history {id}"));
                }
                _ => {}
            }
            if projected == 1 && day.is_some() && v["mode"] == "BotvBot" {
                match lookup(db, "matches", &id, 0)? {
                    Some(e) if e.value == v && day.as_deref() == Some(e.day.as_str()) => {}
                    _ => {
                        report.store_errors += 1;
                        report.note(format!("Commit/self-play match mismatch {id}"));
                    }
                }
            }
        }
    }
    let mut stmt = db
        .prepare("SELECT id FROM records WHERE kind='history'")
        .map_err(sql)?;
    let mut rows = stmt.query([]).map_err(sql)?;
    while let Some(row) = rows.next().map_err(sql)? {
        let id: String = row.get(0).map_err(sql)?;
        let exists: bool = store
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM history_commits WHERE id=?1)",
                [&id],
                |r| r.get(0),
            )
            .map_err(sql)?;
        if !exists {
            report.store_errors += 1;
            report.note(format!("History not registered in commit store {id}"));
        }
    }
    Ok(())
}

/// Acquire the exclusive lock, create private scratch storage, then scan
/// source data. The lock file is the only possible new file in data/.
pub fn audit(root: &Path) -> io::Result<AuditReport> {
    with_audited_index(root, |_, report| Ok(report))
}

pub(crate) fn with_audited_index<T>(
    root: &Path,
    use_index: impl FnOnce(&Connection, AuditReport) -> io::Result<T>,
) -> io::Result<T> {
    let root = crate::data_transfer::directory(root)?;
    let _lock = crate::data_transfer::lock_source(&root)?;
    let scratch = Scratch::new()?;
    let mut db = index(&scratch.0.join("audit.sqlite"))?;
    let mut report = AuditReport::default();
    {
        let tx = db.transaction().map_err(sql)?;
        scan_daily(&tx, &root, &mut report)?;
        scan_active(&tx, &root, &mut report)?;
        tx.commit().map_err(sql)?;
    }
    compare_active(&db, &mut report)?;
    compare_store(&db, &root, &mut report)?;
    cross(&db, &mut report)?;
    use_index(&db, report)
}

#[cfg(test)]
mod tests {
    use super::*;

    const POS: [usize; 9] = [0, 30, 1, 32, 2, 34, 3, 36, 4];
    fn root() -> Scratch {
        let dir = std::env::temp_dir().join(crate::test_id());
        fs::create_dir(&dir).unwrap();
        Scratch(dir)
    }
    fn game(id: &str) -> Value {
        json!({"schema_version":1,"match_id":id,"date":"2026-12-09",
            "mode":"BotvBot","rule":"Free","no_center":false,"winner":1,
            "reason":"board","moves":POS,"level":3})
    }
    fn move_row(id: &str, i: usize, p: usize) -> Value {
        json!({"match_id":id,"ply":i+1,"side":i%2+1,"pos":p,"mode":"watch"})
    }
    fn put(root: &Path, path: &str, v: &Value) {
        crate::append_jsonl(&root.join(path), v).unwrap();
    }
    fn good(root: &Path, id: &str) {
        let v = game(id);
        put(root, "history/2026-12-09.jsonl", &v);
        put(root, "selfplay/2026-12-09/matches.jsonl", &v);
        for (i, &p) in POS.iter().enumerate() {
            let day = if i < 4 { "2026-12-08" } else { "2026-12-09" };
            put(
                root,
                &format!("selfplay/{day}/moves.jsonl"),
                &move_row(id, i, p),
            );
        }
    }
    #[test]
    fn cross_day_complete_and_pvp_history() {
        let d = root();
        good(&d.0, "a");
        let mut human = game("human");
        human["mode"] = json!("PvP");
        put(&d.0, "history/2026-12-09.jsonl", &human);
        let r = audit(&d.0).unwrap();
        assert!(r.training_ready(), "{r:?}");
        assert_eq!(r.moves.valid, 9);
        assert_eq!(r.history.valid, 2);
        assert!(!d.0.join("checkpoints/history-commits.sqlite").exists());
    }
    #[test]
    fn detects_missing_wrong_and_extra_ply() {
        let d = root();
        let v = game("a");
        put(&d.0, "history/2026-12-09.jsonl", &v);
        put(&d.0, "selfplay/2026-12-09/matches.jsonl", &v);
        for (i, &p) in POS.iter().enumerate() {
            if i == 3 {
                continue;
            }
            put(
                &d.0,
                "selfplay/2026-12-09/moves.jsonl",
                &move_row("a", i, if i == 2 { 99 } else { p }),
            );
        }
        put(
            &d.0,
            "selfplay/2026-12-09/moves.jsonl",
            &move_row("a", 9, 40),
        );
        let r = audit(&d.0).unwrap();
        assert_eq!(
            (r.missing_moves, r.mismatched_moves, r.extra_moves),
            (1, 1, 1)
        );
        assert!(r.has_errors());
        assert!(!r.training_ready());
    }
    #[test]
    fn detects_duplicates_and_invalid_rows_without_repair() {
        let d = root();
        good(&d.0, "a");
        let p = d.0.join("selfplay/2026-12-10/moves.jsonl");
        crate::append_jsonl(&p, &move_row("a", 0, 0)).unwrap();
        crate::append_jsonl(&p, &move_row("b", 0, 225)).unwrap();
        let before = fs::read(&p).unwrap();
        let r = audit(&d.0).unwrap();
        assert_eq!((r.moves.duplicates, r.moves.invalid), (1, 1));
        assert_eq!(fs::read(p).unwrap(), before);
    }
    #[test]
    fn detects_missing_and_conflicting_match_history() {
        let d = root();
        good(&d.0, "a");
        let mut other = game("a");
        other["moves"] = json!([15, 45, 16, 47, 17, 49, 18, 51, 19]);
        fs::write(
            d.0.join("history/2026-12-09.jsonl"),
            format!("{}\n{}\n", other, game("history-only")),
        )
        .unwrap();
        put(
            &d.0,
            "selfplay/2026-12-09/matches.jsonl",
            &game("match-only"),
        );
        let r = audit(&d.0).unwrap();
        assert_eq!(
            (r.mismatched_history, r.missing_matches, r.missing_history),
            (1, 1, 1)
        );
    }
    fn active(root: &Path) -> Value {
        let header = json!({"kind":"header","version":1,"engine":"test","run":"123-4-5",
            "count":2,"seed":42,"rule":"Free","nc":false});
        put(root, "checkpoints/selfplay-active.jsonl", &header);
        let v = json!({"match_id":"123-4-5-0","batch_run":"123-4-5","mode":"batch",
            "ply":1,"side":1,"pos":112,"rule":"Free","no_center":false});
        put(
            root,
            "checkpoints/selfplay-active.jsonl",
            &json!({"kind":"move","date":"2026-12-08","record":v}),
        );
        v
    }
    #[test]
    fn active_prefix_separate_from_unresolved_watch_moves() {
        let d = root();
        let v = active(&d.0);
        put(&d.0, "selfplay/2026-12-08/moves.jsonl", &v);
        put(
            &d.0,
            "selfplay/2026-12-08/moves.jsonl",
            &move_row("watch-incomplete", 0, 112),
        );
        let r = audit(&d.0).unwrap();
        assert!(!r.has_errors(), "{r:?}");
        assert!(r.has_pending());
        assert_eq!(
            (
                r.active_prefix_moves,
                r.unresolved_moves,
                r.pending_projection
            ),
            (1, 1, 0)
        );
    }
    #[test]
    fn distinguishes_pending_projection_and_journal_disagreement() {
        let d = root();
        let mut v = active(&d.0);
        let r = audit(&d.0).unwrap();
        assert_eq!(r.pending_projection, 1);
        assert!(!r.has_errors());
        v["pos"] = json!(113);
        put(&d.0, "selfplay/2026-12-08/moves.jsonl", &v);
        let r = audit(&d.0).unwrap();
        assert_eq!(r.journal_mismatch, 1);
        assert!(r.has_errors());
    }
    #[test]
    fn projection_ahead_of_active_journal_is_detected() {
        let d = root();
        let mut v = active(&d.0);
        put(&d.0, "selfplay/2026-12-08/moves.jsonl", &v);
        v["ply"] = json!(2);
        v["side"] = json!(2);
        v["pos"] = json!(113);
        put(&d.0, "selfplay/2026-12-08/moves.jsonl", &v);
        let r = audit(&d.0).unwrap();
        assert_eq!(r.journal_mismatch, 1);
        assert!(r.has_errors());
    }
    #[test]
    fn invalid_journal_is_not_repaired_by_audit() {
        let d = root();
        let _ = active(&d.0);
        use std::io::Write;
        let p = d.0.join("checkpoints/selfplay-active.jsonl");
        fs::OpenOptions::new()
            .append(true)
            .open(&p)
            .unwrap()
            .write_all(b"{broken")
            .unwrap();
        let before = fs::read(&p).unwrap();
        let r = audit(&d.0).unwrap();
        assert_eq!(r.invalid_journal, 1);
        assert!(r.has_errors());
        assert_eq!(fs::read(p).unwrap(), before);
    }
    #[test]
    fn verifies_commit_store_and_detects_missing_projection() {
        let d = root();
        let mut v = game("a");
        v["mode"] = json!("PvP");
        crate::commit_history(&d.0, &v).unwrap();
        let r = audit(&d.0).unwrap();
        assert!(r.store_present);
        assert!(r.training_ready(), "{r:?}");
        fs::remove_file(d.0.join("history/2026-12-09.jsonl")).unwrap();
        let r = audit(&d.0).unwrap();
        assert_eq!(r.store_errors, 1);
        assert!(!r.training_ready());
    }
    #[test]
    fn reports_durable_pending_commit_without_recovering() {
        let d = root();
        let mut v = game("a");
        v["mode"] = json!("BotvBot");
        fs::create_dir_all(d.0.join("checkpoints")).unwrap();
        fs::write(d.0.join("selfplay"), b"blocked").unwrap();
        assert!(crate::commit_history(&d.0, &v).is_err());
        fs::remove_file(d.0.join("selfplay")).unwrap();
        // No projected match is expected yet, but the history projection may
        // already exist. This must never be reported as training-ready.
        let r = audit(&d.0).unwrap();
        assert_eq!(r.pending_commits, 1);
        assert!(r.has_pending());
        assert!(!r.has_errors(), "{r:?}");
        assert!(!d.0.join("selfplay/2026-12-09/matches.jsonl").exists());
    }
    #[cfg(unix)]
    #[test]
    fn linked_daily_history_is_rejected_without_reading_target() {
        use std::os::unix::fs::symlink;
        let d = root();
        let history = d.0.join("history");
        fs::create_dir_all(&history).unwrap();
        let target = d.0.join("outside.jsonl");
        fs::write(&target, b"untouched").unwrap();
        let alias = history.join("2026-12-09.jsonl");
        symlink(&target, &alias).unwrap();
        assert!(audit(&d.0).is_err());
        assert_eq!(fs::read(target).unwrap(), b"untouched");
    }

    #[test]
    fn oversized_line_fails_without_unbounded_read() {
        let d = root();
        let p = d.0.join("history/2026-12-09.jsonl");
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, vec![b'x'; MAX_LINE as usize + 1]).unwrap();
        assert_eq!(audit(&d.0).unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert_eq!(fs::metadata(&p).unwrap().len(), MAX_LINE + 1);
    }
}
