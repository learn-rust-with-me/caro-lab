//! Explicit release-mode acceptance runner. Use a disposable CARO_DATA_DIR.
use caro_engine::Rule;
use caro_selfplay::learning::{self, Progress};
use std::sync::atomic::AtomicBool;

fn main() -> std::io::Result<()> {
    let root = caro_storage::runtime_paths::data_dir()?;
    let _lock = caro_storage::lock_project(&root)?;
    let progress = Progress::default();
    let before = learning::load(&root, Rule::Free, false);
    let after = learning::run_cycle(
        &root,
        Rule::Free,
        false,
        &AtomicBool::new(false),
        &progress,
    )?;
    println!("before={before:?}");
    println!("after={after:?}");
    println!("completed_games={}", progress.completed());
    assert_eq!(after.attempts, before.attempts + 1);
    assert_eq!(learning::load(&root, Rule::Free, false), after);
    Ok(())
}
