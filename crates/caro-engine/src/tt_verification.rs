//! Test-only bridge: exercise the actual private engine hash and TT path.
//! The generated Lean input contains data and executable checks, not axioms.
use super::*;
use std::fmt::Write;

const SEEDS: [u64; 4] = [17, 101, 991, 65_537];
const COUNT: usize = 2_933;

fn stones(board: &Board) -> Vec<(usize, u8)> {
    board
        .iter()
        .enumerate()
        .filter_map(|(p, &s)| (s != 0).then_some((p, s)))
        .collect()
}

fn seeded_board(seed: u64) -> Board {
    let mut board = [0; N * N];
    for i in 0..16 {
        let mut p = (mix(seed + i) % (N * N) as u64) as usize;
        while board[p] != 0 {
            p = (p + 1) % (N * N);
        }
        board[p] = 1 + (i % 2) as u8;
    }
    board
}

fn emit_hash_case(out: &mut String, board: &Board, p: usize, side: u8) {
    assert_eq!(board[p], 0);
    let old = zobrist(board, side);
    let mut child = *board;
    child[p] = side;
    let full = zobrist(&child, 3 - side);
    let delta = next_hash(old, p, side);
    assert_eq!(delta, full);
    assert_eq!(next_hash(delta, p, side), old);
    let before = stones(board);
    let after = stones(&child);
    writeln!(out, "#guard hashBoard {before:?} {side} == {old}").unwrap();
    writeln!(out, "#guard hashBoard {after:?} {} == {full}", 3 - side).unwrap();
    writeln!(out, "#guard nextHash {old} {p} {side} == {delta}").unwrap();
    writeln!(out, "#guard nextHash {delta} {p} {side} == {old}").unwrap();
}

fn hash_cases(out: &mut String) {
    let empty = [0; N * N];
    for side in 1..=2 {
        for p in 0..N * N {
            emit_hash_case(out, &empty, p, side);
        }
    }
    for seed in SEEDS {
        let board = seeded_board(seed);
        for side in 1..=2 {
            for p in (0..N * N).filter(|&p| board[p] == 0).take(16) {
                emit_hash_case(out, &board, p, side);
            }
        }
    }
}

fn bound_name(bound: Bound) -> &'static str {
    match bound {
        Bound::Exact => ".exact",
        Bound::Lower => ".lower",
        Bound::Upper => ".upper",
    }
}

fn lean_key(key: u64, board: &Board, side: u8, depth: u8) -> String {
    format!("(⟨{key}, {:?}, {side}, {depth}⟩ : ProbeKey)", stones(board))
}

fn lean_option(value: Option<i64>) -> String {
    value.map_or("none".to_owned(), |v| format!("some ({v})"))
}

fn search(root: u8, seed: u64, limit: u64) -> Search<'static> {
    Search {
        control: None,
        table: Default::default(),
        nodes: 0,
        limit,
        root,
        width: 2,
        r: Rule::Free,
        profile: PROFILES[0],
        seed,
    }
}

/// A single-node budget isolates the actual Search::visit probe. The small
/// query boards have no immediate terminal move; a miss recurses and returns
/// None, while a hit returns before the budget-blocked recursive call.
fn probe_cases(out: &mut String) {
    let mut board = [0; N * N];
    board[0] = 1;
    board[224] = 2;
    let key = zobrist(&board, 1);
    for bound in [Bound::Exact, Bound::Lower, Bound::Upper] {
        for value in [i64::MIN, -7, -1, 0, 1, 7, i64::MAX] {
            for window in [(-8, -2), (-2, 2), (2, 8), (0, 0), (-7, 7)] {
                for variant in 0..5 {
                    let mut query = board;
                    let mut query_key = key;
                    let mut side = 1;
                    let mut depth = 2;
                    match variant {
                        1 => query_key ^= 1,
                        2 => query[14] = 2, // deliberately same full hash
                        3 => side = 2,
                        4 => depth = 3,
                        _ => {}
                    }
                    let before = query;
                    let mut scores = Scores::new(&query, Rule::Free);
                    let old_scores = scores.values;
                    let mut engine = search(side, 0, 1);
                    engine.table.insert(
                        key,
                        Entry {
                            board,
                            side: 1,
                            depth: 2,
                            value,
                            bound,
                            best: 112,
                        },
                    );
                    let actual = engine.visit(
                        &mut query,
                        &mut scores,
                        side,
                        depth,
                        window,
                        query_key,
                    );
                    let expected = if variant != 0 {
                        None
                    } else {
                        match bound {
                            Bound::Exact => Some(value),
                            Bound::Lower if value >= window.1 => Some(value),
                            Bound::Upper if value <= window.0 => Some(value),
                            _ => None,
                        }
                    };
                    assert_eq!(actual, expected);
                    assert_eq!(engine.nodes, 1);
                    assert_eq!(query, before);
                    assert_eq!(scores.values, old_scores);
                    let stored = lean_key(key, &board, 1, 2);
                    let requested = lean_key(query_key, &query, side, depth);
                    writeln!(
                        out,
                        "#guard probe {stored} {requested} {} ({value}) ({}) ({}) == {}",
                        bound_name(bound),
                        window.0,
                        window.1,
                        lean_option(actual)
                    )
                    .unwrap();
                }
            }
        }
    }
}

/// Full traversal of the *same ranked finite tree*, with fresh scores,
/// no transposition table, no alpha-beta cutoff and no incremental state.
/// This is not an oracle for the unpruned game tree.
fn reference_value(board: &Board, side: u8, root: u8, depth: u8, seed: u64) -> i64 {
    if board.iter().all(|&v| v != 0) {
        return 0;
    }
    let scores = Scores::new(board, Rule::Free);
    if depth == 0 {
        return eval(board, &scores, root, Rule::Free, PROFILES[0], seed)
            .clamp(-40_000_000, 40_000_000);
    }
    let moves = ranked(
        board,
        &scores,
        side,
        2,
        Rule::Free,
        false,
        SearchStyle {
            profile: PROFILES[0],
            seed,
        },
    );
    let values = moves.into_iter().map(|p| {
        let mut child = *board;
        child[p] = side;
        if win(&child, p, side, Rule::Free) {
            if side == root {
                50_000_000 + i64::from(depth)
            } else {
                -50_000_000 - i64::from(depth)
            }
        } else {
            reference_value(&child, 3 - side, root, depth - 1, seed)
        }
    });
    if side == root {
        values.max().unwrap_or(0)
    } else {
        values.min().unwrap_or(0)
    }
}

fn cache_cases(out: &mut String) {
    for seed in SEEDS {
        let initial = seeded_board(seed);
        for side in 1..=2 {
            for depth in [2, 3] {
                let truth = reference_value(&initial, side, side, depth, seed);
                let key = zobrist(&initial, side);
                let mut board = initial;
                let mut scores = Scores::new(&board, Rule::Free);
                let old_scores = scores.values;
                let mut engine = search(side, seed, 100_000);
                // Warm the same table with fail-high, fail-low and then
                // a full-window query. Re-query each window to force reuse.
                for (a, b) in [
                    (truth - 2, truth - 1),
                    (truth + 1, truth + 2),
                    (-100_000_000, 100_000_000),
                ] {
                    let actual = engine
                        .visit(&mut board, &mut scores, side, depth, (a, b), key)
                        .expect("small ranked tree fits budget");
                    assert_eq!(actual.clamp(a, b), truth.clamp(a, b));
                    let entry = engine.table.get(&key).expect("stored root");
                    let kind = bound_name(entry.bound);
                    assert_eq!(entry.value, actual);
                    assert_eq!(entry.depth, depth);
                    assert!(match entry.bound {
                        Bound::Exact => actual == truth,
                        Bound::Lower => actual <= truth,
                        Bound::Upper => truth <= actual,
                    });
                    let before = engine.nodes;
                    let reused = engine
                        .visit(&mut board, &mut scores, side, depth, (a, b), key)
                        .expect("valid cache hit");
                    assert_eq!(reused, actual);
                    assert_eq!(engine.nodes, before + 1);
                    assert_eq!(board, initial);
                    assert_eq!(scores.values, old_scores);
                    writeln!(
                        out,
                        "#guard CaroVerify.AlphaBeta.clip ({a}) ({b}) ({actual}) == CaroVerify.AlphaBeta.clip ({a}) ({b}) ({truth})"
                    )
                    .unwrap();
                    writeln!(
                        out,
                        "#guard decide (classifyBound ({a}) ({b}) ({actual}) = {kind})"
                    )
                    .unwrap();
                }
            }
        }
    }
}

#[test]
fn incremental_hash_matches_full_recompute_and_undo() {
    hash_cases(&mut String::new());
}

#[test]
fn actual_tt_rejects_collisions_wrong_turn_depth_and_noncuts() {
    probe_cases(&mut String::new());
}

#[test]
fn warm_cache_matches_full_ranked_tree_reference() {
    cache_cases(&mut String::new());
}

#[test]
fn export_fixtures() {
    // Only this explicitly invoked test writes the caller-provided CI file.
    let Some(path) = std::env::var_os("CARO_LEAN_TT_FIXTURES") else {
        return;
    };
    let mut out = String::from(
        "import CaroVerify\nopen CaroVerify.Transposition\nset_option maxRecDepth 4096\n",
    );
    hash_cases(&mut out);
    probe_cases(&mut out);
    cache_cases(&mut out);
    assert_eq!(out.lines().filter(|l| l.starts_with("#guard ")).count(), COUNT);
    std::fs::write(path, out).expect("write explicit CI fixture");
}
