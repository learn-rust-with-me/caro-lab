pub const N: usize = 15;
pub type Board = [u8; N * N];
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Free,
    Blocked,
    Exact,
    Renju,
}
pub const DIR: [(i32, i32); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];
pub fn at(b: &Board, x: i32, y: i32) -> Option<u8> {
    if x >= 0 && y >= 0 && x < N as i32 && y < N as i32 {
        Some(b[y as usize * N + x as usize])
    } else {
        None
    }
}
pub fn legal(b: &Board, p: usize, no_center: bool) -> bool {
    p < N * N && b[p] == 0 && !(no_center && p == N * N / 2 && b.iter().all(|&v| v == 0))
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
        let n = hi - lo + 1;
        let blocked = at(b, x + (lo - 1) * dx, y + (lo - 1) * dy) == Some(3 - s)
            && at(b, x + (hi + 1) * dx, y + (hi + 1) * dy) == Some(3 - s);
        if match rule {
            Rule::Free => n >= 5,
            Rule::Blocked => n == 5 && !blocked,
            Rule::Exact => n == 5,
            Rule::Renju => {
                if s == 1 {
                    n == 5
                } else {
                    n >= 5
                }
            }
        } {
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
/// Black forbidden-move detection. Recursive extensions always add a stone,
/// so recursion terminates. Memoization is local to one legality query.
pub fn legal_for(b: &Board, p: usize, s: u8, r: Rule, nc: bool) -> bool {
    if !(1..=2).contains(&s) || !legal(b, p, nc) {
        return false;
    }
    if r != Rule::Renju || s != 1 {
        return true;
    }
    black_legal(b, p, &mut std::collections::HashMap::new())
}
fn black_legal(
    b: &Board,
    p: usize,
    memo: &mut std::collections::HashMap<(Board, usize), bool>,
) -> bool {
    if let Some(&v) = memo.get(&(*b, p)) {
        return v;
    }
    let result = black_legal_inner(b, p, memo);
    if memo.len() < 4096 {
        memo.insert((*b, p), result);
    }
    result
}
fn black_legal_inner(
    b: &Board,
    p: usize,
    memo: &mut std::collections::HashMap<(Board, usize), bool>,
) -> bool {
    let mut c = *b;
    c[p] = 1;
    if win(&c, p, 1, Rule::Renju) {
        return true;
    }
    if DIR.iter().any(|&(dx, dy)| run(&c, p, dx, dy) > 5) {
        return false;
    }
    if four_sets(&c, p).len() >= 2 {
        return false;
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
            if black_legal(&c, q, memo) {
                threes.insert(stones);
                if threes.len() >= 2 {
                    return false;
                }
            }
        }
    }
    true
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
