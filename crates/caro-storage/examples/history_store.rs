//! Offline diagnostic and recovery utility. Acquires the project lock.
//! status may initialize the v1 store; never rewrites legacy JSONL.
use std::{io, path::PathBuf};
fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let cmd = args
        .next()
        .ok_or_else(|| io::Error::other("Usage: history_store status|recover DATA_DIR"))?;
    let root = PathBuf::from(
        args.next()
            .ok_or_else(|| io::Error::other("Missing data directory"))?,
    );
    if args.next().is_some() || !root.is_dir() || (cmd != "status" && cmd != "recover") {
        return Err(io::Error::other(
            "Usage: history_store status|recover DATA_DIR (existing directory)",
        ));
    }
    let _lock = caro_storage::lock_project(&root)?;
    if cmd == "recover" {
        caro_storage::recover_history(&root)?;
    }
    let store = caro_storage::HistoryStore::open(&root)?;
    let s = store.integrity()?;
    println!(
        "schema={} committed={} pending={} legacy={} conflicts={}",
        s.schema, s.committed, s.pending, s.legacy, s.conflicts
    );
    if s.pending > 0 || s.conflicts > 0 || root.join("history-pending.json").exists() {
        return Err(io::Error::other(
            "Pending or conflicting history; retain source and investigate",
        ));
    }
    Ok(())
}
