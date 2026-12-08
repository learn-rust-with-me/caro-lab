//! Actual subprocess termination at durable commit and publication boundaries.
use crate::{
    backup, dataset_audit, dataset_export,
    test_process::{self, Temp},
    HistoryStore,
};
use serde_json::{json, Value};
use std::{fs, path::Path};
const POS: [usize; 9] = [0, 30, 1, 32, 2, 34, 3, 36, 4];
fn record() -> Value {
    json!({"schema_version":1,"date":"2026-12-08","match_id":"watched-crash",
        "rule":"Free","no_center":false,"winner":1,"reason":"board",
        "mode":"BotvBot","moves":POS,"level":3})
}
fn seed_moves(root: &Path) {
    let _lock = crate::lock_project(root).unwrap();
    for (i, p) in POS.into_iter().enumerate() {
        crate::append_jsonl(
            &root.join("selfplay/2026-12-08/moves.jsonl"),
            &json!({"match_id":"watched-crash","mode":"watch","ply":i+1,"side":i%2+1,"pos":p}),
        )
        .unwrap();
    }
}
fn seed_complete(root: &Path) {
    seed_moves(root);
    let _lock = crate::lock_project(root).unwrap();
    crate::commit_history(root, &record()).unwrap();
}
#[test]
fn child_entry() {
    let Some((case, scenario)) = test_process::child_case() else {
        return;
    };
    let root = case.join("data");
    let out = case.join("output");
    match scenario.as_str() {
        "commit" => {
            let _lock = crate::lock_project(&root).unwrap();
            crate::commit_history(&root, &record()).unwrap();
        }
        "backup" => {
            backup::create_backup(&root, &out).unwrap();
        }
        "restore" => {
            backup::restore_backup(&case.join("backup"), &out).unwrap();
        }
        "export" => {
            dataset_export::export(&root, &out).unwrap();
        }
        _ => panic!("Invalid storage child scenario"),
    }
    panic!("Child missed requested crash point");
}
#[test]
fn killed_history_writer_recovers_all_four_boundaries() {
    let _serial = test_process::parent_case_guard();
    for (point, pending) in [
        ("history-after-stage", 1),
        ("history-after-jsonl", 1),
        ("history-after-watch", 1),
        ("history-after-ack", 0),
    ] {
        let t = Temp::new();
        let root = t.0.join("data");
        seed_moves(&root);
        test_process::kill_at(&t.0, "crash_tests::child_entry", "commit", point);
        {
            // Process exit must release the exclusive lock.
            let _lock = test_process::after_release(|| crate::lock_project(&root)).unwrap();
            assert_eq!(
                HistoryStore::open(&root)
                    .unwrap()
                    .integrity()
                    .unwrap()
                    .pending,
                pending,
                "{point}"
            );
            crate::recover_history(&root).unwrap();
            crate::recover_history(&root).unwrap();
            crate::commit_history(&root, &record()).unwrap();
            let status = HistoryStore::open(&root).unwrap().integrity().unwrap();
            assert_eq!(
                (status.committed, status.pending, status.conflicts),
                (1, 0, 0)
            );
        }
        assert_eq!(crate::load(&root.join("history")), vec![record()]);
        for f in [
            "history/2026-12-08.jsonl",
            "selfplay/2026-12-08/matches.jsonl",
        ] {
            let content = fs::read_to_string(root.join(f)).unwrap();
            assert_eq!(content.lines().count(), 1, "{point}: {f}");
            assert_eq!(
                serde_json::from_str::<Value>(content.trim()).unwrap(),
                record()
            );
        }
        let report = test_process::after_release(|| dataset_audit::audit(&root)).unwrap();
        assert!(report.training_ready(), "{point}: {report:?}");
        assert_eq!(report.moves.valid, 9);
        eprintln!("PROCESS_CRASH_PASS {point}");
    }
}
#[test]
fn killed_maintenance_outputs_never_become_valid() {
    let _serial = test_process::parent_case_guard();
    for scenario in ["backup", "restore", "export"] {
        let t = Temp::new();
        let root = t.0.join("data");
        seed_complete(&root);
        let b = t.0.join("backup");
        if scenario == "restore" {
            backup::create_backup(&root, &b).unwrap();
        }
        test_process::kill_at(
            &t.0,
            "crash_tests::child_entry",
            scenario,
            "transfer-before-publish",
        );
        let out = t.0.join("output");
        assert!(out.join(".caro-transfer-incomplete").is_file());
        assert!(crate::lock_project(&out).is_err());
        assert!(backup::verify_backup(&out).is_err());
        let retry = t.0.join("retry");
        match scenario {
            "backup" => {
                assert!(backup::create_backup(&root, &out).is_err());
                backup::create_backup(&root, &retry).unwrap();
                backup::verify_backup(&retry).unwrap();
            }
            "restore" => {
                assert!(backup::restore_backup(&b, &out).is_err());
                backup::restore_backup(&b, &retry).unwrap();
                assert!(dataset_audit::audit(&retry).unwrap().training_ready());
            }
            "export" => {
                assert!(dataset_export::export(&root, &out).is_err());
                let s = dataset_export::export(&root, &retry).unwrap();
                assert_eq!((s.matches, s.moves), (1, 9));
                assert!(retry.join("manifest.json").is_file());
            }
            _ => unreachable!(),
        }
        assert!(test_process::after_release(|| dataset_audit::audit(&root))
            .unwrap()
            .training_ready());
        eprintln!("PROCESS_CRASH_PASS {scenario}-publication");
    }
}
