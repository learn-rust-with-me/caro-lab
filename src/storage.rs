pub use caro_storage::*;
#[cfg(test)]
mod integration_tests {
    use super::*;
    use crate::engine::{self, N};
    use serde_json::json;
    #[test]
    fn engine_history_review_roundtrip() {
        let d = std::env::temp_dir().join(crate::selfplay::id());
        let p = d.join("2026-12-08.jsonl");
        let moves = [0, 30, 1, 32, 2, 34, 3, 36, 4];
        let mut b = [0; N * N];
        for (i, &pos) in moves.iter().enumerate() {
            let side = (i % 2 + 1) as u8;
            assert!(engine::legal_for(&b, pos, side, engine::Rule::Free, false));
            b[pos] = side;
            assert_eq!(engine::win(&b, pos, side, engine::Rule::Free), i == 8);
        }
        let v = json!({"schema_version":1,"rule":"Free","reason":"board","winner":1,"match_id":"integration","moves":moves});
        append(&p, &v).unwrap();
        let loaded = load(&d);
        assert_eq!(loaded, vec![v]);
        let review =
            crate::deep_review::run(&loaded[0], &std::sync::atomic::AtomicBool::new(false), 1);
        assert_eq!(review.rows.len(), moves.len());
        assert!(review.warning.is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn selfplay_repairs_partial_line() {
        let d = std::env::temp_dir().join(crate::selfplay::id());
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("moves.jsonl");
        std::fs::write(&p, b"{broken").unwrap();
        append_jsonl(&p, &json!({"ply":1})).unwrap();
        assert_eq!(
            std::fs::read_to_string(&p).unwrap(),
            "{broken\n{\"ply\":1}\n"
        );
        std::fs::remove_dir_all(d).unwrap();
    }
}
