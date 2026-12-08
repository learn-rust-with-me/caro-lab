//! Subprocess crash tests and synthetic stress of the actual coordinator.
//! Fixtures are legal short terminal games, not strength/engine benchmarks.
use crate::{
    journal::Journal,
    test_process::{self, Temp},
    worker_checkpoint::Checkpoint,
    Progress, Rule,
};
use std::{path::Path, sync::atomic::AtomicBool, time::Instant};
const POS: [usize; 9] = [0, 30, 1, 32, 2, 34, 3, 36, 4];

fn seed(root: &Path, count: u32, partial_first: bool) {
    let _lock = crate::storage::lock_project(root).unwrap();
    let journal = Journal::open(root, count, Rule::Free, false, false).unwrap();
    let seed = journal.header["seed"].as_u64().unwrap();
    let run = journal.header["run"].as_str().unwrap();
    let dir = crate::worker_checkpoint::directory(root, run).unwrap();
    for i in 0..count {
        let (c, m) = Checkpoint::open(&dir, seed, i, Rule::Free, false).unwrap();
        assert!(m.is_empty());
        let n = if i == 0 && partial_first {
            8
        } else {
            POS.len()
        };
        for (ply, &p) in POS[..n].iter().enumerate() {
            c.append(ply + 1, p, 1).unwrap();
        }
    }
}
fn finish(root: &Path, count: u32, workers: usize) {
    let progress = Progress::new(count);
    {
        let _lock = test_process::after_release(|| crate::storage::lock_project(root)).unwrap();
        assert!(crate::run_batch_with_workers(
            root,
            count,
            Rule::Free,
            false,
            &AtomicBool::new(false),
            &progress,
            crate::BatchOptions {
                resume: true,
                workers
            }
        )
        .unwrap());
    }
    assert_eq!(progress.snapshot().completed, count);
    assert_eq!(progress.results().counts, [0, count, 0]);
    assert!(!crate::pending(root));
    let report =
        test_process::after_release(|| crate::storage::dataset_audit::audit(root)).unwrap();
    assert!(report.training_ready(), "{report:?}");
    assert_eq!(report.history.valid, u64::from(count));
    assert_eq!(report.matches.valid, u64::from(count));
    assert_eq!(report.moves.valid, u64::from(count) * 9);
}
#[test]
fn child_entry() {
    let Some((case, scenario)) = test_process::child_case() else {
        return;
    };
    assert_eq!(scenario, "batch");
    let root = case.join("data");
    let _lock = crate::storage::lock_project(&root).unwrap();
    crate::run_batch_with_workers(
        &root,
        2,
        Rule::Free,
        false,
        &AtomicBool::new(false),
        &Progress::new(2),
        crate::BatchOptions {
            resume: true,
            workers: 1,
        },
    )
    .unwrap();
    panic!("Child missed requested batch crash point");
}
#[test]
fn killed_batch_resumes_worker_and_journal_boundaries() {
    let _serial = test_process::parent_case_guard();
    for point in [
        "worker-after-checkpoint",
        "batch-after-move-journal",
        "batch-after-match-journal",
        "batch-after-match-projection",
    ] {
        let t = Temp::new();
        let root = t.0.join("data");
        seed(&root, 2, point == "worker-after-checkpoint");
        test_process::kill_at(&t.0, "crash_tests::child_entry", "batch", point);
        assert!(crate::pending(&root));
        // A one-worker child is resumed with two workers when available.
        // The worker checkpoint and authoritative journal must agree.
        finish(&root, 2, crate::worker_limit());
        eprintln!("PROCESS_CRASH_PASS {point}");
    }
}
fn synthetic(count: u32, workers: usize) {
    let _serial = test_process::parent_case_guard();
    let t = Temp::new();
    let root = t.0.join("data");
    seed(&root, count, false);
    let start = Instant::now();
    finish(&root, count, workers);
    eprintln!(
        "SYNTHETIC_STRESS_PASS games={count} workers={workers} replay_audit_seconds={:.3}",
        start.elapsed().as_secs_f64()
    );
}
#[test]
fn synthetic_storage_100() {
    synthetic(100, 1);
    if crate::worker_limit() > 1 {
        synthetic(100, 2);
    }
}
#[test]
#[ignore = "extended synthetic stress: 1000 legal scripted matches"]
fn synthetic_storage_1000() {
    synthetic(1000, crate::worker_limit());
}
