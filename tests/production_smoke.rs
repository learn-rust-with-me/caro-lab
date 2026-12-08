//! Cross-crate smoke tests. All files are temporary; never use live player data.
use caro_core::{Board, Rule, N};
use caro_storage::history_index::HistoryIndex;
use serde_json::json;
use std::{fs, io, path::PathBuf, sync::atomic::AtomicBool};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> io::Result<Self> {
        let path = std::env::temp_dir().join(format!("caro-smoke-{}", caro_selfplay::id()));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn engine_commit_recovery_catalog_review() -> io::Result<()> {
    let scratch = Scratch::new()?;
    let root = &scratch.0;
    let _lock = caro_storage::lock_project(root)?;
    let prefix = [0, 30, 1, 32, 2, 34, 3, 36];
    let mut board: Board = [0; N * N];
    for (i, &p) in prefix.iter().enumerate() {
        let side = (i % 2 + 1) as u8;
        assert!(caro_core::legal_for(&board, p, side, Rule::Free, false));
        board[p] = side;
        assert!(!caro_core::win(&board, p, side, Rule::Free));
    }
    let last = caro_engine::choose(board, 1, 3, Rule::Free, false).expect("forced win");
    assert_eq!(last, 4);
    board[last] = 1;
    assert!(caro_core::win(&board, last, 1, Rule::Free));
    let mut moves = prefix.to_vec();
    moves.push(last);
    let record = json!({
        "schema_version": 1, "date": "2026-01-01", "match_id": "smoke-a",
        "rule": "Free", "no_center": false, "reason": "board",
        "winner": 1, "moves": moves
    });
    assert!(caro_storage::valid_record(&record));
    caro_storage::commit_history(root, &record)?;
    // Simulate a crash after the projection but before pending-file removal.
    let pending = root.join("history-pending.json");
    fs::write(
        &pending,
        serde_json::to_vec(&record).map_err(io::Error::other)?,
    )?;
    caro_storage::recover_history(root)?;
    assert!(!pending.exists());
    let history = root.join("history");
    assert!(caro_storage::history_contains(&history, "smoke-a")?);
    assert_eq!(
        fs::read_to_string(history.join("2026-01-01.jsonl"))?
            .lines()
            .count(),
        1
    );
    let index = HistoryIndex::rebuild(&root.join("catalog.sqlite"), &history)?;
    assert_eq!(index.count()?, 1);
    let rows = index.page(None, 10)?;
    assert_eq!(rows[0].1, record);
    // Zero analysis budget is deliberate: check replay shape, not search timing.
    let review = caro_review::run(&rows[0].1, &AtomicBool::new(false), 0);
    assert!(review.warning.is_empty());
    assert_eq!(review.rows.len(), prefix.len() + 1);
    Ok(())
}

#[test]
fn paired_openings_and_controlled_search() {
    use caro_engine::diversity::Plan;
    let a = Plan::new(42, 0, Rule::Free, true);
    let b = Plan::new(42, 1, Rule::Free, true);
    assert_eq!(a.opening, b.opening);
    assert_eq!(a.x.name, b.o.name);
    assert_eq!(a.o.name, b.x.name);
    let restored = Plan::from_metadata(&a.metadata()).expect("current engine metadata");
    assert_eq!(a.metadata(), restored.metadata());
    let board: Board = [0; N * N];
    let p = restored
        .choose(board, 1, Rule::Free, true, 0)
        .expect("opening move");
    assert!(caro_core::legal_for(&board, p, 1, Rule::Free, true));
    let cancel = AtomicBool::new(true);
    let control = caro_engine::SearchControl {
        cancel: &cancel,
        deadline: None,
    };
    assert_eq!(
        restored.choose_controlled(board, 1, Rule::Free, true, 0, Some(&control)),
        None
    );
}
