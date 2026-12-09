pub mod verified_primitives;
use verified_primitives::{
    blocked_run_wins, board_in_bounds, empty_cell, exact_run_wins, free_run_wins, opening_center,
    valid_index, valid_side,
};

pub const N: usize = 15;
pub type Board = [u8; N * N];
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Free,
    Blocked,
    Exact,
    Renju,
}
impl Rule {
    /// Stable identifier used by persisted game records. Legacy labels remain readable.
    pub fn stable_id(self) -> &'static str {
        match self {
            Self::Free => "Free",
            Self::Blocked => "Blocked",
            Self::Exact => "Exact",
            Self::Renju => "Renju",
        }
    }

    /// Geometric winning-run condition, not a complete legality check.
    /// A board edge is not an opposing stone under the existing Blocked rule.
    pub fn wins_with_run(self, stones: usize, blocked_both: bool, side: u8) -> bool {
        if !valid_side(side) {
            return false;
        }
        match self {
            Self::Blocked => blocked_run_wins(stones, blocked_both),
            Self::Exact => exact_run_wins(stones),
            Self::Free => free_run_wins(stones),
            Self::Renju => {
                if side == 1 {
                    exact_run_wins(stones)
                } else {
                    free_run_wins(stones)
                }
            }
        }
    }
}

/// Diagnostic result for a proposed placement on the current board.
/// Renju remains the project's experimental forbidden-move implementation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveLegality {
    Legal,
    InvalidSide,
    OutOfBounds,
    Occupied,
    OpeningCenterRestricted,
    RenjuOverline,
    RenjuDoubleFour,
    RenjuDoubleThree,
}

impl MoveLegality {
    pub fn is_legal(self) -> bool {
        self == Self::Legal
    }
}

pub const DIR: [(i32, i32); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];
pub fn at(b: &Board, x: i32, y: i32) -> Option<u8> {
    if board_in_bounds(x, y) {
        Some(b[y as usize * N + x as usize])
    } else {
        None
    }
}
fn placement_legality(b: &Board, p: usize, no_center: bool) -> MoveLegality {
    if !valid_index(p) {
        MoveLegality::OutOfBounds
    } else if !empty_cell(b[p]) {
        MoveLegality::Occupied
    } else if opening_center(no_center, p) && b.iter().all(|&v| v == 0) {
        MoveLegality::OpeningCenterRestricted
    } else {
        MoveLegality::Legal
    }
}

pub fn legal(b: &Board, p: usize, no_center: bool) -> bool {
    placement_legality(b, p, no_center).is_legal()
}
pub fn winning_line(b: &Board, p: usize, s: u8, rule: Rule) -> Vec<usize> {
    if p >= N * N || !(1..=2).contains(&s) || b[p] != s {
        return vec![];
    }
    let (x, y) = ((p % N) as i32, (p / N) as i32);
    for (dx, dy) in DIR {
        let (mut lo, mut hi) = (0, 0);
        while at(b, x + (lo - 1) * dx, y + (lo - 1) * dy) == Some(s) {
            lo -= 1
        }
        while at(b, x + (hi + 1) * dx, y + (hi + 1) * dy) == Some(s) {
            hi += 1
        }
        let n = (hi - lo + 1) as usize;
        let blocked = at(b, x + (lo - 1) * dx, y + (lo - 1) * dy) == Some(3 - s)
            && at(b, x + (hi + 1) * dx, y + (hi + 1) * dy) == Some(3 - s);
        if rule.wins_with_run(n, blocked, s) {
            return (lo..=hi)
                .map(|k| ((y + k * dy) as usize) * N + (x + k * dx) as usize)
                .collect();
        }
    }
    vec![]
}
pub fn win(b: &Board, p: usize, s: u8, r: Rule) -> bool {
    !winning_line(b, p, s, r).is_empty()
}
// Renju threat detection; tournament conformance still requires validation.
fn run(b: &Board, p: usize, dx: i32, dy: i32) -> i32 {
    let (x, y) = ((p % N) as i32, (p / N) as i32);
    let mut n = 1;
    for sign in [-1, 1] {
        let mut k = 1;
        while at(b, x + dx * k * sign, y + dy * k * sign) == Some(1) {
            n += 1;
            k += 1
        }
    }
    n
}
fn along(p: usize, dx: i32, dy: i32, k: i32) -> Option<usize> {
    let x = (p % N) as i32 + dx * k;
    let y = (p / N) as i32 + dy * k;
    if x >= 0 && y >= 0 && x < N as i32 && y < N as i32 {
        Some(y as usize * N + x as usize)
    } else {
        None
    }
}
fn four_ends(b: &Board, p: usize, dx: i32, dy: i32) -> usize {
    (-4..=4)
        .filter_map(|k| along(p, dx, dy, k))
        .filter(|&q| b[q] == 0)
        .filter(|&q| {
            let mut c = *b;
            c[q] = 1;
            run(&c, p, dx, dy) == 5 && run(&c, q, dx, dy) == 5 && connected(&c, p, q, dx, dy)
        })
        .count()
}
/// Returns distinct four-stone sets containing the newly played stone.
fn four_sets(b: &Board, p: usize) -> std::collections::BTreeSet<Vec<usize>> {
    let mut sets = std::collections::BTreeSet::new();
    for (dx, dy) in DIR {
        for k in -4..=0 {
            let cells: Vec<_> = (k..k + 5).filter_map(|j| along(p, dx, dy, j)).collect();
            if cells.len() != 5 || cells.iter().filter(|&&i| b[i] == 1).count() != 4 {
                continue;
            }
            let Some(q) = cells.iter().copied().find(|&i| b[i] == 0) else {
                continue;
            };
            let mut c = *b;
            c[q] = 1;
            if run(&c, p, dx, dy) == 5 {
                let mut stones: Vec<_> = cells.into_iter().filter(|&i| i != q).collect();
                stones.sort_unstable();
                sets.insert(stones);
            }
        }
    }
    sets
}
/// Classify a placement without changing the board or checking turn order.
/// Recursive Renju extensions add a stone; memoization is local to a query.
pub fn classify_move(b: &Board, p: usize, s: u8, r: Rule, nc: bool) -> MoveLegality {
    if !valid_side(s) {
        return MoveLegality::InvalidSide;
    }
    let placement = placement_legality(b, p, nc);
    if !placement.is_legal() || r != Rule::Renju || s != 1 {
        return placement;
    }
    black_move_legality(b, p, &mut std::collections::HashMap::new())
}

/// Compatibility API used by the engine, UI, replay and storage validation.
pub fn legal_for(b: &Board, p: usize, s: u8, r: Rule, nc: bool) -> bool {
    classify_move(b, p, s, r, nc).is_legal()
}

fn black_move_legality(
    b: &Board,
    p: usize,
    memo: &mut std::collections::HashMap<(Board, usize), MoveLegality>,
) -> MoveLegality {
    if let Some(&v) = memo.get(&(*b, p)) {
        return v;
    }
    let result = black_move_legality_inner(b, p, memo);
    if memo.len() < 4096 {
        memo.insert((*b, p), result);
    }
    result
}
fn black_move_legality_inner(
    b: &Board,
    p: usize,
    memo: &mut std::collections::HashMap<(Board, usize), MoveLegality>,
) -> MoveLegality {
    let mut c = *b;
    c[p] = 1;
    if win(&c, p, 1, Rule::Renju) {
        return MoveLegality::Legal;
    }
    if DIR.iter().any(|&(dx, dy)| run(&c, p, dx, dy) > 5) {
        return MoveLegality::RenjuOverline;
    }
    if four_sets(&c, p).len() >= 2 {
        return MoveLegality::RenjuDoubleFour;
    }
    let mut threes = std::collections::BTreeSet::new();
    for (dx, dy) in DIR {
        for k in -3..=0 {
            let cells: Vec<_> = (k..k + 4).filter_map(|j| along(p, dx, dy, j)).collect();
            if cells.len() != 4 || cells.iter().filter(|&&i| c[i] == 1).count() != 3 {
                continue;
            }
            let Some(q) = cells.iter().copied().find(|&i| c[i] == 0) else {
                continue;
            };
            let mut d = c;
            d[q] = 1;
            if win(&d, q, 1, Rule::Renju) || run(&d, p, dx, dy) != 4 || four_ends(&d, p, dx, dy) < 2
            {
                continue;
            }
            let mut stones: Vec<_> = cells.into_iter().filter(|&i| i != q).collect();
            stones.sort_unstable();
            if threes.contains(&stones) {
                continue;
            }
            if black_move_legality(&c, q, memo).is_legal() {
                threes.insert(stones);
                if threes.len() >= 2 {
                    return MoveLegality::RenjuDoubleThree;
                }
            }
        }
    }
    MoveLegality::Legal
}

fn connected(b: &Board, p: usize, q: usize, dx: i32, dy: i32) -> bool {
    for sign in [-1, 1] {
        for k in 1..=4 {
            match along(p, dx, dy, k * sign) {
                Some(i) if b[i] == 1 => {
                    if i == q {
                        return true;
                    }
                }
                _ => break,
            }
        }
    }
    false
}

pub mod swap2;

/// Decode both legacy display labels and stable rule identifiers.
pub fn parse_rule(value: &str) -> Option<Rule> {
    match value {
        "Free" | "Tự do (>=5)" => Some(Rule::Free),
        "Blocked" | "Chặn hai đầu (đúng 5)" => Some(Rule::Blocked),
        "Exact" | "Đúng 5" => Some(Rule::Exact),
        "Renju" | "Renju thử nghiệm" => Some(Rule::Renju),
        _ => None,
    }
}
#[cfg(test)]
mod rule_tests {
    use super::*;
    #[test]
    fn exact_five_takes_priority_over_crossing_overline() {
        let mut b = [0; N * N];
        for p in [108, 109, 110, 111, 37, 52, 67, 82, 97] {
            b[p] = 1;
        }
        assert!(legal_for(&b, 112, 1, Rule::Renju, false));
    }
    #[test]
    fn cross_double_four() {
        let mut b = [0; N * N];
        for p in [109, 110, 111, 67, 82, 97] {
            b[p] = 1;
        }
        assert!(!legal_for(&b, 112, 1, Rule::Renju, false));
        assert!(legal_for(&b, 112, 2, Rule::Renju, false));
    }
    #[test]
    fn cross_double_three() {
        let mut b = [0; N * N];
        for p in [111, 113, 97, 127] {
            b[p] = 1;
        }
        assert!(!legal_for(&b, 112, 1, Rule::Renju, false));
    }
    #[test]
    fn same_direction_double_four() {
        let mut b = [0; N * N];
        for p in [109, 111, 113, 115] {
            b[p] = 1;
        }
        assert!(!legal_for(&b, 112, 1, Rule::Renju, false));
    }
    #[test]
    fn single_open_four_is_legal() {
        let mut b = [0; N * N];
        for p in [109, 110, 111] {
            b[p] = 1;
        }
        assert!(legal_for(&b, 112, 1, Rule::Renju, false));
    }
}
