//! Fail-hard finite-tree reference search, not the production Caro engine.
//! The full-tree oracle uses Rust min/max independently of search windows.

const CASES_PER_SEED: usize = 128;
const WINDOWS: [(i64, i64); 8] = [
    (i64::MIN, i64::MAX),
    (-4, 4),
    (-9, -3),
    (3, 9),
    (0, 0),
    (i64::MIN, i64::MIN),
    (i64::MAX, i64::MAX),
    (-1, 0),
];

enum Tree {
    Leaf(i64),
    Max(Box<Tree>, Box<Tree>),
    Min(Box<Tree>, Box<Tree>),
}

impl Tree {
    fn value(&self) -> i64 {
        match self {
            Self::Leaf(v) => *v,
            Self::Max(l, r) => l.value().max(r.value()),
            Self::Min(l, r) => l.value().min(r.value()),
        }
    }

    fn leaves(&self) -> usize {
        match self {
            Self::Leaf(_) => 1,
            Self::Max(l, r) | Self::Min(l, r) => l.leaves() + r.leaves(),
        }
    }

    fn search(&self, alpha: i64, beta: i64) -> (i64, usize) {
        assert!(alpha <= beta);
        match self {
            Self::Leaf(v) => ((*v).clamp(alpha, beta), 1),
            Self::Max(l, r) => {
                let (left, visits) = l.search(alpha, beta);
                if left >= beta {
                    return (beta, visits);
                }
                let (right, more) = r.search(left, beta);
                (right, visits + more)
            }
            Self::Min(l, r) => {
                let (left, visits) = l.search(alpha, beta);
                if left <= alpha {
                    return (alpha, visits);
                }
                let (right, more) = r.search(alpha, left);
                (right, visits + more)
            }
        }
    }

    fn mirror(&self) -> Self {
        match self {
            Self::Leaf(v) => Self::Leaf(*v),
            Self::Max(l, r) => Self::Max(Box::new(r.mirror()), Box::new(l.mirror())),
            Self::Min(l, r) => Self::Min(Box::new(r.mirror()), Box::new(l.mirror())),
        }
    }

    fn lean(&self) -> String {
        match self {
            Self::Leaf(v) => format!("(.leaf ({v}))"),
            Self::Max(l, r) => format!("(.maximize {} {})", l.lean(), r.lean()),
            Self::Min(l, r) => format!("(.minimize {} {})", l.lean(), r.lean()),
        }
    }
}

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

fn generated(rng: &mut Rng, depth: usize) -> Tree {
    if depth == 0 || rng.pick(5) == 0 {
        return Tree::Leaf(rng.pick(19) as i64 - 9);
    }
    let l = Box::new(generated(rng, depth - 1));
    let r = Box::new(generated(rng, depth - 1));
    if rng.pick(2) == 0 {
        Tree::Max(l, r)
    } else {
        Tree::Min(l, r)
    }
}

fn sample(case: usize, rng: &mut Rng) -> Tree {
    use Tree::{Leaf, Max, Min};
    match case {
        0 => Leaf(i64::MIN),
        1 => Leaf(i64::MAX),
        2 => Max(Box::new(Leaf(9)), Box::new(Leaf(100))),
        3 => Min(Box::new(Leaf(-9)), Box::new(Leaf(-100))),
        4 => Max(
            Box::new(Leaf(5)),
            Box::new(Min(Box::new(Leaf(3)), Box::new(Leaf(100)))),
        ),
        5 => Min(Box::new(Leaf(-7)), Box::new(Leaf(-7))),
        6 => Max(Box::new(Leaf(i64::MIN)), Box::new(Leaf(i64::MAX))),
        _ => generated(rng, 1 + case % 6),
    }
}

fn checked(tree: &Tree, alpha: i64, beta: i64) -> (i64, usize) {
    let exact = tree.value();
    let result = tree.search(alpha, beta);
    assert_eq!(result.0, exact.clamp(alpha, beta));
    assert!((1..=tree.leaves()).contains(&result.1));
    assert_eq!(tree.mirror().search(alpha, beta).0, result.0);
    if alpha < beta {
        assert_eq!(result.0 == alpha, exact <= alpha);
        assert_eq!(result.0 == beta, exact >= beta);
    }
    result
}

fn emit(seed: u64, case: usize, tree: &Tree) {
    let expr = tree.lean();
    println!("-- alphabeta seed={seed} case={case}");
    for (alpha, beta) in WINDOWS {
        let (value, visits) = checked(tree, alpha, beta);
        println!("#guard (alphaBeta {expr} ({alpha}) ({beta})).1 == ({value})");
        println!("#guard (alphaBeta {expr} ({alpha}) ({beta})).2 == {visits}");
    }
}

fn main() {
    let seed = std::env::args()
        .nth(1)
        .map(|s| s.parse::<u64>().expect("seed must be u64"))
        .unwrap_or(17);
    println!("import CaroVerify\nopen CaroVerify.AlphaBeta");
    let mut rng = Rng(seed);
    for case in 0..CASES_PER_SEED {
        emit(seed, case, &sample(case, &mut rng));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extreme_and_equal_windows() {
        let mut rng = Rng(17);
        for case in [0, 1, 6] {
            let tree = sample(case, &mut rng);
            for (alpha, beta) in WINDOWS {
                checked(&tree, alpha, beta);
            }
            assert_eq!(tree.search(i64::MIN, i64::MAX).0, tree.value());
        }
    }

    #[test]
    fn fail_high_and_fail_low_skip_right() {
        let mut rng = Rng(17);
        assert_eq!(sample(2, &mut rng).search(-5, 5), (5, 1));
        assert_eq!(sample(3, &mut rng).search(-5, 5), (-5, 1));
    }

    #[test]
    fn internal_cutoff_with_full_window() {
        let mut rng = Rng(17);
        let tree = sample(4, &mut rng);
        assert_eq!(tree.search(-100, 100), (5, 2));
        assert_eq!(tree.leaves(), 3);
        assert_eq!(tree.mirror().search(-100, 100).0, 5);
    }

    #[test]
    fn generated_differential_and_metamorphic_checks() {
        for seed in [17, 101, 991, 65537] {
            let mut rng = Rng(seed);
            for case in 0..CASES_PER_SEED {
                let tree = sample(case, &mut rng);
                for (alpha, beta) in WINDOWS {
                    checked(&tree, alpha, beta);
                }
            }
        }
    }

    #[test]
    #[should_panic]
    fn rejects_reversed_window() {
        Tree::Leaf(0).search(1, 0);
    }
}
