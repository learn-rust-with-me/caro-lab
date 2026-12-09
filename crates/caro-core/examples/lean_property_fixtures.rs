//! Reproducible generated differential and metamorphic checks, with no new
//! Cargo dependencies. Every fixture retains its seed and board index.
use caro_core::{legal, legal_for, win, winning_line, Board, Rule, DIR, N};

const CASES_PER_SEED: usize = 64;

struct Rng(u64);

impl Rng {
    fn pick(&mut self, limit: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 32) as usize) % limit
    }
}

fn transform(p: usize, t: usize) -> usize {
    let (x, y) = (p % N, p / N);
    let (x, y) = if t & 1 != 0 { (y, x) } else { (x, y) };
    let x = if t & 2 != 0 { N - 1 - x } else { x };
    let y = if t & 4 != 0 { N - 1 - y } else { y };
    y * N + x
}

fn transformed(board: &Board, t: usize) -> Board {
    let mut out = [0; N * N];
    for (p, &stone) in board.iter().enumerate() {
        out[transform(p, t)] = stone;
    }
    out
}

fn sparse(board: &Board) -> String {
    board
        .iter()
        .enumerate()
        .filter(|(_, v)| **v != 0)
        .map(|(p, v)| format!("({p},{v})"))
        .collect::<Vec<_>>()
        .join(",")
}

fn rule_name(rule: Rule) -> &'static str {
    match rule {
        Rule::Free => ".free",
        Rule::Blocked => ".blocked",
        Rule::Exact => ".exact",
        Rule::Renju => ".renju",
    }
}

fn sample(rng: &mut Rng, case: usize) -> (Board, usize) {
    let mut board: Board = [0; N * N];
    let density = case % 4 * 8 + rng.pick(8);
    for _ in 0..density {
        let p = rng.pick(N * N);
        board[p] = (1 + rng.pick(2)) as u8;
    }
    let p = if case.is_multiple_of(4) {
        // Deliberately include exact-five and overline positions rather than
        // relying solely on uniformly scattered stones.
        let x = 4 + rng.pick(7);
        let y = 4 + rng.pick(7);
        let (dx, dy) = DIR[rng.pick(DIR.len())];
        let pos = |k: i32| {
            ((y as i32 + k * dy) * N as i32 + x as i32 + k * dx) as usize
        };
        let side = (1 + rng.pick(2)) as u8;
        let left = if case.is_multiple_of(8) { 3 } else { 2 };
        for k in -left..=2 {
            if k != 0 {
                board[pos(k)] = side;
            }
        }
        board[pos(-left - 1)] = if rng.pick(2) == 0 { 0 } else { 3 - side };
        board[pos(3)] = if rng.pick(2) == 0 { 0 } else { 3 - side };
        y * N + x
    } else if case % 4 == 1 {
        [0, N - 1, N * (N - 1), N * N - 1][rng.pick(4)]
    } else {
        rng.pick(N * N)
    };
    board[p] = 0;
    (board, p)
}

fn run_case(seed: u64, case: usize, rng: &mut Rng) {
    let (board, p) = sample(rng, case);
    let t = 1 + rng.pick(7);
    let reflected = transformed(&board, t);
    let q = transform(p, t);
    let context = format!("seed={seed} case={case} transform={t} p={p}");
    println!("-- {context}");
    let base = sparse(&board);

    for nc in [false, true] {
        let allowed = legal(&board, p, nc);
        assert_eq!(allowed, legal(&reflected, q, nc), "{context}");
        println!("#guard basicLegal (boardOf [{base}]) {p} {nc} == {allowed}");
        for side in [1u8, 2] {
            let actual = legal_for(&board, p, side, Rule::Renju, nc);
            assert_eq!(
                actual,
                legal_for(&reflected, q, side, Rule::Renju, nc),
                "{context} side={side}"
            );
            assert!(!actual || allowed, "{context}");
            if side == 2 {
                assert_eq!(actual, allowed, "{context}");
            }
            // blackBoard is not used: preserve the mixed generated colors.
            println!(
                "#guard renjuLegal (boardOf [{base}]) {p} {side} {nc} == {actual}"
            );
        }
    }

    for side in [1u8, 2] {
        let mut placed = board;
        placed[p] = side;
        let other = transformed(&placed, t);
        let swapped = placed.map(|v| if v == 0 { 0 } else { 3 - v });
        let a = sparse(&placed);
        let b = sparse(&other);
        let color = if side == 1 { ".x" } else { ".o" };
        for rule in [Rule::Free, Rule::Blocked, Rule::Exact, Rule::Renju] {
            let actual = win(&placed, p, side, rule);
            let symmetric = win(&other, q, side, rule);
            assert_eq!(actual, symmetric, "{context} side={side} rule={rule:?}");
            if rule != Rule::Renju {
                assert_eq!(
                    actual,
                    win(&swapped, p, 3 - side, rule),
                    "{context} color reversal"
                );
            }
            let line = winning_line(&placed, p, side, rule);
            if actual {
                assert!(line.contains(&p), "{context}");
                assert!(
                    line.iter().all(|&i| i < N * N && placed[i] == side),
                    "{context}"
                );
                if rule == Rule::Exact || rule == Rule::Blocked
                    || (rule == Rule::Renju && side == 1)
                {
                    assert_eq!(line.len(), 5, "{context}");
                } else {
                    assert!(line.len() >= 5, "{context}");
                }
            }
            let name = rule_name(rule);
            println!("#guard winsAt (boardOf [{a}]) {p} {color} {name} == {actual}");
            println!("#guard winsAt (boardOf [{b}]) {q} {color} {name} == {symmetric}");
        }
    }
}

fn main() {
    assert_eq!(N, 15);
    let seed = std::env::args()
        .nth(1)
        .map(|s| s.parse::<u64>().expect("seed must be u64"))
        .unwrap_or(17);
    println!("import CaroVerify\nopen CaroVerify");
    let mut rng = Rng(seed);
    for case in 0..CASES_PER_SEED {
        run_case(seed, case, &mut rng);
    }
}
