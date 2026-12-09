//! Test-only bridge for the actual Expert packed table internals.
use super::*;
use crate::diversity::mix;
use std::collections::HashMap;
use std::fmt::Write;

const GUARDS: usize = 4_456;
const SEEDS: [u64; 4] = [17, 101, 991, 65_537];

fn decode(key: BoardKey) -> Board {
    std::array::from_fn(|i| ((key.0[i / 32] >> (2 * (i % 32))) & 3) as u8)
}

fn pack_case(out: &mut String, board: &Board, term: &str) {
    let packed = BoardKey::pack(board);
    match packed {
        Some(key) => {
            assert_eq!(decode(key), *board);
            // Canonical zero padding: only one digit in final word.
            assert!(key.0[7] <= 2);
            writeln!(out, "#guard packBoard ({term}) == some {:?}", key.0).unwrap();
            writeln!(out, "#guard unpackBoard {:?} == ({term})", key.0).unwrap();
        }
        None => {
            assert!(board.iter().any(|&v| v > 2));
            writeln!(out, "#guard (packBoard ({term})).isNone").unwrap();
        }
    }
}

fn pack_cases(out: &mut String) {
    assert_eq!(size_of::<BoardKey>(), 64);
    pack_case(out, &[0; N * N], "List.replicate 225 0");
    for p in 0..N * N {
        for colour in 1..=3 {
            let mut board = [0; N * N];
            board[p] = colour;
            pack_case(out, &board, &format!("singletonBoard {p} {colour}"));
        }
    }
    for seed in SEEDS {
        let board = std::array::from_fn(|i| (mix(seed ^ i as u64) % 3) as u8);
        pack_case(out, &board, &format!("{board:?}"));
    }
}

fn bound_name(b: Bound) -> &'static str {
    match b {
        Bound::Exact => ".exact",
        Bound::Lower => ".lower",
        Bound::Upper => ".upper",
    }
}

fn payload(e: &Entry) -> String {
    format!(
        "⟨{:?}, {}, {}, ({}), {}, {}⟩",
        e.board.0, e.side, e.depth, e.value, bound_name(e.bound), e.best
    )
}

fn option_payload(e: Option<&Entry>) -> String {
    e.map_or("none".to_owned(), |e| format!("some ({})", payload(e)))
}

fn option_index(i: Option<usize>) -> String {
    i.map_or("none".to_owned(), |i| format!("some {i}"))
}

fn snapshot(t: &Table) -> String {
    let slots: Vec<_> = t.slots.iter().map(|s| {
        s.entry.as_ref().map_or("none".to_owned(), |e| {
            format!("some ({}, {})", s.key, payload(e))
        })
    }).collect();
    format!("[{}]", slots.join(", "))
}

fn trace_cases(out: &mut String) {
    // All keys collide at the last initial slot for each nonempty
    // capacity below. Distinct full hashes force wrap-around probing.
    let keys = [15_u64, 31, 47, 63, 79, 95, 111, 127];
    for requested in [0_usize, 1, 4, 8] {
        let mut table = Table::try_new(requested).unwrap();
        let bytes = table.allocated_bytes();
        let mut reference: HashMap<u64, (Board, Entry)> = HashMap::new();
        writeln!(out, "def trace{requested}_0 : PackedTable := emptyTable {requested}").unwrap();
        for i in 0..24_usize {
            // Replace same keys before saturation, then test frozen
            // same-key replacement and insertion after saturation.
            let key = keys[(i / 2) % keys.len()];
            let mut board = [0; N * N];
            board[i] = 1;
            board[224] = 2;
            let side = 1 + (i % 2) as u8;
            let bound = [Bound::Exact, Bound::Lower, Bound::Upper][i % 3];
            let value = i as i64 - 12;
            let entry = if i % 11 == 10 {
                let mut invalid = board;
                invalid[32] = 3;
                Entry::new(&invalid, side, 3, value, bound, i)
            } else {
                Entry::new(&board, side, 3 + (i % 4) as u8, value, bound, i)
            };
            if reference.len() < requested {
                if let Some(e) = entry {
                    reference.insert(key, (board,e));
                }
            }
            table.insert(key, entry);
            assert_eq!(table.len(), reference.len());
            assert_eq!(table.allocated_bytes(), bytes);
            let prev = format!("trace{requested}_{i}");
            let curr = format!("trace{requested}_{}", i + 1);
            let term = option_payload(entry.as_ref());
            writeln!(out, "def {curr} : PackedTable := tableInsert {prev} {key} ({term})").unwrap();
            writeln!(out, "#guard {curr}.len == {}", table.len()).unwrap();
            writeln!(out, "#guard decide ({curr}.slots = {})", snapshot(&table)).unwrap();
            for q in keys {
                let (query, expected, query_side) = reference.get(&q)
                    .map_or(([0; N * N], None, 1), |(b,e)| (*b, Some(e), e.side));
                let got = table.get(q, &query, query_side);
                assert_eq!(got, expected);
                let packed = BoardKey::pack(&query).unwrap().0;
                let index = option_index(table.locate(q));
                writeln!(out, "#guard locateIndex {curr}.slots {q} == {index}").unwrap();
                writeln!(
                    out, "#guard decide (getEntry {curr} {q} {:?} {query_side} = {})",
                    packed, option_payload(got)
                ).unwrap();
                let mut wrong = query;
                wrong[223] = if wrong[223] == 0 { 1 } else { 0 };
                assert!(table.get(q, &wrong, query_side).is_none());
                assert!(table.get(q, &query, 3-query_side).is_none());
                writeln!(
                    out, "#guard (getEntry {curr} {q} {:?} {query_side}).isNone",
                    BoardKey::pack(&wrong).unwrap().0
                ).unwrap();
                writeln!(
                    out, "#guard (getEntry {curr} {q} {:?} {}).isNone",
                    packed, 3-query_side
                ).unwrap();
            }
        }
    }
}

fn memory_cases(out: &mut String) {
    // Request boundaries, including disabled and clamped oversized requests.
    for requested in [
        0_usize, 1, 2, 3, 4, 7, 8, 15, 16, 31, 32, 127, 128, 1_023, 2_000,
        32_767, 32_768, 32_769, usize::MAX,
    ] {
        let mut table = Table::try_new(requested).expect("bounded table allocation");
        let limit = requested.min(MAX_ENTRIES);
        let expected = if limit == 0 { 0 } else { (limit * 2).next_power_of_two() };
        let bytes = table.allocated_bytes();
        assert_eq!(table.limit, limit);
        assert_eq!(table.slots.len(), expected);
        assert!(bytes <= MAX_BYTES);
        assert_eq!(bytes, table.slots.capacity() * size_of::<Slot>());
        let capacity = table.slots.capacity();
        let slot_bytes = size_of::<Slot>();
        writeln!(out, "#guard slotCount {requested} == {expected}").unwrap();
        writeln!(out, "#guard min {requested} 32768 == {limit}").unwrap();
        writeln!(out, "#guard memoryAdmitted {capacity} {slot_bytes}").unwrap();
        let board = [0; N * N];
        let entry = Entry::new(&board, 1, 3, 7, Bound::Exact, 112);
        for key in 0..limit as u64 {
            table.insert(key, entry);
        }
        assert_eq!(table.len(), limit);
        assert_eq!(table.allocated_bytes(), bytes);
        table.insert(limit as u64, entry);
        assert_eq!(table.len(), limit);
        assert_eq!(table.allocated_bytes(), bytes);
        assert!(table.get(limit as u64, &board, 1).is_none());
    }
}

#[test]
fn packed_words_and_roundtrip() {
    pack_cases(&mut String::new());
}

#[test]
fn actual_slots_match_reference_and_reject_wrong_identity() {
    trace_cases(&mut String::new());
}

#[test]
fn allocation_boundaries_and_saturation() {
    memory_cases(&mut String::new());
}

#[test]
fn export_fixtures() {
    let Some(path) = std::env::var_os("CARO_LEAN_PACKED_FIXTURES") else {
        return;
    };
    let mut out = String::from(
        "import CaroVerify\nopen CaroVerify.PackedTable\nset_option maxRecDepth 4096\nset_option maxHeartbeats 50000000\n",
    );
    pack_cases(&mut out);
    trace_cases(&mut out);
    memory_cases(&mut out);
    assert_eq!(out.lines().filter(|l| l.starts_with("#guard ")).count(), GUARDS);
    std::fs::write(path, out).expect("write explicit CI fixture");
}
