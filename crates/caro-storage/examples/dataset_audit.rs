//! Offline, non-destructive dataset verification.
//! Exit 0 = consistent and complete, 1 = invalid, 2 = incomplete or audit I/O error.
use std::{io, path::PathBuf, process::ExitCode};

fn run() -> io::Result<ExitCode> {
    let mut root = None;
    let mut json_output = false;
    for arg in std::env::args_os().skip(1) {
        if arg == "--json" && !json_output {
            json_output = true;
        } else if root.is_none() && !arg.to_string_lossy().starts_with('-') {
            root = Some(PathBuf::from(arg));
        } else {
            return Err(io::Error::other("Usage: dataset_audit DATA_DIR [--json]"));
        }
    }
    let root = root.ok_or_else(|| io::Error::other("Usage: dataset_audit DATA_DIR [--json]"))?;
    let report = caro_storage::dataset_audit::audit(&root)?;
    if json_output {
        println!(
            "{}",
            serde_json::to_string_pretty(&report.json()).map_err(io::Error::other)?
        );
    } else {
        for (kind, c) in [
            ("history", &report.history),
            ("moves", &report.moves),
            ("matches", &report.matches),
        ] {
            println!(
                "{kind}: valid={} invalid={} duplicate={}",
                c.valid, c.invalid, c.duplicates
            );
        }
        println!("cross: missing_moves={} extra_moves={} mismatched_moves={} missing_history={} missing_matches={} mismatched_history={}",
            report.missing_moves,report.extra_moves,report.mismatched_moves,report.missing_history,
            report.missing_matches,report.mismatched_history);
        println!("recovery: active_batch={} invalid_journal={} journal_mismatch={} pending_projection={} active_prefix_moves={} unresolved_moves={} store_present={} store_errors={} pending_commits={} legacy_pending={}",
            report.active_batch,report.invalid_journal,report.journal_mismatch,report.pending_projection,
            report.active_prefix_moves,report.unresolved_moves,report.store_present,report.store_errors,
            report.pending_commits,report.legacy_pending);
        println!("training_ready={}", report.training_ready());
        for d in &report.diagnostics {
            eprintln!("{d}");
        }
    }
    Ok(if report.has_errors() {
        ExitCode::from(1)
    } else if report.has_pending() {
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    })
}
fn main() -> ExitCode {
    run().unwrap_or_else(|e| {
        eprintln!("Dataset audit failed: {e}");
        ExitCode::from(2)
    })
}
