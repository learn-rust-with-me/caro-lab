//! Root-local bounded transposition table with exact board verification.
use super::{Board, Bound, N};
use caro_core::verified_primitives::{boardkey_cell_valid, boardkey_shift, boardkey_word_index};
use std::mem::size_of;

pub(super) const MAX_ENTRIES: usize = 32_768;
const MAX_BYTES: usize = 8 * 1024 * 1024;
const WORDS: usize = (N * N).div_ceil(32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BoardKey([u64; WORDS]);

impl BoardKey {
    fn pack(board: &Board) -> Option<Self> {
        let mut words = [0; WORDS];
        for (i, &cell) in board.iter().enumerate() {
            if !boardkey_cell_valid(cell) {
                return None;
            }
            words[boardkey_word_index(i)] |= u64::from(cell) << boardkey_shift(i);
        }
        Some(Self(words))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    board: BoardKey,
    side: u8,
    pub(super) depth: u8,
    pub(super) value: i64,
    pub(super) bound: Bound,
    pub(super) best: usize,
}

impl Entry {
    pub(super) fn new(
        board: &Board,
        side: u8,
        depth: u8,
        value: i64,
        bound: Bound,
        best: usize,
    ) -> Option<Self> {
        Some(Self {
            board: BoardKey::pack(board)?,
            side,
            depth,
            value,
            bound,
            best,
        })
    }
}

#[derive(Default)]
struct Slot {
    key: u64,
    entry: Option<Entry>,
}

/// The legacy map never inserts or replaces after its entry limit is reached.
/// Preserve that behavior, including same-key replacement before saturation.
/// No resize, eviction or traversal order is exposed to either search.
#[derive(Default)]
pub(super) struct Table {
    slots: Vec<Slot>,
    limit: usize,
    len: usize,
}

impl Table {
    pub(super) fn try_new(max_entries: usize) -> Option<Self> {
        let limit = max_entries.min(MAX_ENTRIES);
        if limit == 0 {
            return Some(Self::default());
        }
        let count = (limit * 2).next_power_of_two();
        if count.checked_mul(size_of::<Slot>())? > MAX_BYTES {
            return None;
        }
        let mut slots = Vec::new();
        slots.try_reserve_exact(count).ok()?;
        if slots.capacity().checked_mul(size_of::<Slot>())? > MAX_BYTES {
            return None;
        }
        slots.resize_with(count, Slot::default);
        Some(Self {
            slots,
            limit,
            len: 0,
        })
    }

    pub(super) fn len(&self) -> usize {
        self.len
    }

    /// Actual reserved slot payload; excludes allocator overhead.
    pub(super) fn allocated_bytes(&self) -> usize {
        self.slots.capacity() * size_of::<Slot>()
    }

    fn locate(&self, key: u64) -> Option<usize> {
        if self.slots.is_empty() {
            return None;
        }
        let mask = self.slots.len() - 1;
        let mut i = key as usize & mask;
        for _ in 0..self.slots.len() {
            let slot = &self.slots[i];
            if slot.entry.is_none() || slot.key == key {
                return Some(i);
            }
            i = (i + 1) & mask;
        }
        None
    }

    pub(super) fn get(&self, key: u64, board: &Board, side: u8) -> Option<&Entry> {
        let slot = &self.slots[self.locate(key)?];
        let entry = slot.entry.as_ref()?;
        if entry.side != side || entry.board != BoardKey::pack(board)? {
            return None;
        }
        Some(entry)
    }

    pub(super) fn insert(&mut self, key: u64, entry: Option<Entry>) {
        if self.len >= self.limit {
            return;
        }
        let Some(entry) = entry else {
            return;
        };
        let Some(i) = self.locate(key) else {
            return;
        };
        let slot = &mut self.slots[i];
        if slot.entry.is_none() {
            self.len += 1;
        }
        slot.key = key;
        slot.entry = Some(entry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn entry(board: &Board, value: i64) -> Option<Entry> {
        Entry::new(board, 1, 3, value, Bound::Exact, 112)
    }

    #[test]
    fn packed_board_preserves_every_cell_and_color() {
        let empty = [0; N * N];
        let zero = BoardKey::pack(&empty).unwrap();
        for p in 0..N * N {
            let mut a = empty;
            a[p] = 1;
            let black = BoardKey::pack(&a).unwrap();
            assert_ne!(black, zero);
            assert_eq!(black.0[p / 32], 1_u64 << (2 * (p % 32)));
            a[p] = 2;
            let white = BoardKey::pack(&a).unwrap();
            assert_ne!(white, black);
            assert_eq!(white.0[p / 32], 2_u64 << (2 * (p % 32)));
            a[p] = 3;
            assert!(BoardKey::pack(&a).is_none());
        }
        let mut board = empty;
        for (i, cell) in board.iter_mut().enumerate() {
            *cell = (i % 3) as u8;
        }
        let packed = BoardKey::pack(&board).unwrap();
        for (i, &cell) in board.iter().enumerate() {
            assert_eq!((packed.0[i / 32] >> (2 * (i % 32))) & 3, u64::from(cell));
        }
    }

    #[test]
    fn slot_and_hash_collisions_are_verified() {
        let mut table = Table::try_new(4).unwrap();
        let a = [0; N * N];
        let mut b = a;
        b[224] = 2;
        table.insert(1, entry(&a, 10));
        table.insert(9, entry(&b, 20)); // same initial slot
        assert_eq!(table.get(1, &a, 1).unwrap().value, 10);
        assert_eq!(table.get(9, &b, 1).unwrap().value, 20);
        assert!(table.get(1, &b, 1).is_none());
        assert!(table.get(9, &b, 2).is_none());
        assert!(table.get(17, &a, 1).is_none());
        table.insert(1, entry(&b, 30)); // same key, different board
        assert!(table.get(1, &a, 1).is_none());
        assert_eq!(table.get(1, &b, 1).unwrap().value, 30);
        assert_eq!(table.len(), 2);
    }

    #[test]
    fn saturation_freezes_replacements_like_legacy_map() {
        let mut table = Table::try_new(2).unwrap();
        let board = [0; N * N];
        table.insert(0, entry(&board, 1));
        table.insert(0, entry(&board, 2));
        assert_eq!(table.get(0, &board, 1).unwrap().value, 2);
        table.insert(4, entry(&board, 3));
        table.insert(0, entry(&board, 4));
        table.insert(8, entry(&board, 5));
        assert_eq!(table.get(0, &board, 1).unwrap().value, 2);
        assert_eq!(table.get(4, &board, 1).unwrap().value, 3);
        assert!(table.get(8, &board, 1).is_none());
        assert_eq!(table.len(), 2);
    }

    #[test]
    fn bounded_reference_map_equivalence() {
        let mut table = Table::try_new(16).unwrap();
        let mut reference: HashMap<u64, (Board, Entry)> = HashMap::new();
        let bytes = table.allocated_bytes();
        for i in 0..128_u64 {
            let key = ((i * 7) % 23) * 32;
            let mut board = [0; N * N];
            board[i as usize] = 1 + (i % 2) as u8;
            let e = entry(&board, i as i64).unwrap();
            if reference.len() < 16 {
                reference.insert(key, (board, e));
            }
            table.insert(key, Some(e));
            for k in (0..23).map(|n| n * 32) {
                if let Some((b, e)) = reference.get(&k) {
                    assert_eq!(table.get(k, b, e.side), Some(e));
                } else {
                    assert!(table.get(k, &[0; N * N], 1).is_none());
                }
            }
            assert_eq!(table.len(), reference.len());
            assert_eq!(table.allocated_bytes(), bytes);
        }
    }

    #[test]
    fn maximum_budget_is_fixed_and_disabled_table_is_empty() {
        let mut table = Table::try_new(MAX_ENTRIES).unwrap();
        let bytes = table.allocated_bytes();
        assert!(bytes > 0 && bytes <= MAX_BYTES);
        let board = [0; N * N];
        let e = entry(&board, 7);
        for key in 0..MAX_ENTRIES as u64 {
            table.insert(key, e);
        }
        assert_eq!(table.len(), MAX_ENTRIES);
        assert_eq!(table.allocated_bytes(), bytes);
        assert_eq!(table.get(MAX_ENTRIES as u64 - 1, &board, 1), e.as_ref());
        let mut disabled = Table::default();
        disabled.insert(0, e);
        assert_eq!(disabled.len(), 0);
        assert_eq!(disabled.allocated_bytes(), 0);
        assert!(disabled.get(0, &board, 1).is_none());
        let smaller = Table::try_new(2_000).unwrap();
        assert!(smaller.allocated_bytes() < bytes);
    }
}

#[cfg(test)]
#[path = "packed_verification.rs"]
mod packed_verification;
