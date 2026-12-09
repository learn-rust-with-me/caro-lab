//! Finite-tree reference differential checks, not the production Caro search.
//! The Rust oracle uses standard integer min/max; Lean proves its own
//! recursive strategy semantics. No dependency or runtime engine changes.

const CASES_PER_SEED: usize = 128;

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

    fn choice(&self) -> Option<bool> {
        match self {
            Self::Leaf(_) => None,
            Self::Max(l, r) => Some(r.value() > l.value()),
            Self::Min(l, r) => Some(r.value() < l.value()),
        }
    }

    fn selected(&self) -> Option<i64> {
        match self {
            Self::Leaf(_) => None,
            Self::Max(l, r) | Self::Min(l, r) => {
                Some(if self.choice()? { r.value() } else { l.value() })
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
        // Repeated scores deliberately create tied best moves.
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
        2 => Max(Box::new(Leaf(3)), Box::new(Leaf(3))),
        3 => Min(Box::new(Leaf(-7)), Box::new(Leaf(-7))),
        4 => Max(
            Box::new(Leaf(i64::MIN)),
            Box::new(Min(Box::new(Leaf(i64::MAX)), Box::new(Leaf(2)))),
        ),
        5 => Min(
            Box::new(Leaf(i64::MAX)),
            Box::new(Max(Box::new(Leaf(-3)), Box::new(Leaf(-8)))),
        ),
        _ => generated(rng, 1 + case % 6),
    }
}

fn emit(seed: u64, case: usize, tree: &Tree) {
    let value = tree.value();
    let action = tree.choice();
    let selected = tree.selected();
    assert_eq!(tree.mirror().value(), value, "seed={seed} case={case}");
    assert_eq!(selected, action.map(|_| value), "seed={seed} case={case}");
    let expr = tree.lean();
    let choice = action.map_or_else(|| "none".to_owned(), |v| format!("some {v}"));
    let chosen = selected.map_or_else(|| "none".to_owned(), |v| format!("some ({v})"));
    println!("-- minimax seed={seed} case={case}");
    println!("#guard treeValue {expr} == ({value})");
    println!("#guard rootChoice {expr} == {choice}");
    println!("#guard selectedValue {expr} == {chosen}");
    println!("#guard treeValue (mirror {expr}) == ({value})");
}

fn main() {
    let seed = std::env::args()
        .nth(1)
        .map(|s| s.parse::<u64>().expect("seed must be u64"))
        .unwrap_or(17);
    println!("import CaroVerify\nopen CaroVerify.Minimax");
    let mut rng = Rng(seed);
    for case in 0..CASES_PER_SEED {
        emit(seed, case, &sample(case, &mut rng));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_have_no_action_and_extreme_values_are_exact() {
        let mut rng = Rng(17);
        for (case, value) in [(0, i64::MIN), (1, i64::MAX)] {
            let tree = sample(case, &mut rng);
            assert_eq!(tree.value(), value);
            assert_eq!(tree.choice(), None);
            assert_eq!(tree.selected(), None);
        }
    }

    #[test]
    fn ties_select_left_for_both_players() {
        let mut rng = Rng(17);
        for case in [2, 3] {
            let tree = sample(case, &mut rng);
            assert_eq!(tree.choice(), Some(false));
            assert_eq!(tree.selected(), Some(tree.value()));
        }
    }

    #[test]
    fn nested_turns_and_right_choice() {
        let mut rng = Rng(17);
        let max = sample(4, &mut rng);
        let min = sample(5, &mut rng);
        assert_eq!(max.value(), 2);
        assert_eq!(min.value(), -3);
        assert_eq!(max.choice(), Some(true));
        assert_eq!(min.choice(), Some(true));
    }

    #[test]
    fn seeded_tree_metamorphic_checks() {
        for seed in [17, 101, 991, 65537] {
            let mut rng = Rng(seed);
            for case in 0..CASES_PER_SEED {
                let t = sample(case, &mut rng);
                assert_eq!(t.mirror().value(), t.value());
                assert_eq!(t.selected(), t.choice().map(|_| t.value()));
            }
        }
    }
}
