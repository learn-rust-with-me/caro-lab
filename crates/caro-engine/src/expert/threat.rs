//! Conservative VCT subset: a five-ply double-three-to-fork proof.
//! Only Free and Exact are enabled. Under those rules an opponent placement
//! cannot create/remove a winning line for the attacker except by occupying
//! its planned move or winning cell. Blocked and Renju require a different
//! proof of that monotonicity and intentionally fall back to existing search.
use super::{legal_for, ranked, win, wins, Board, Cache, Expert, Rule, N};
use std::time::{Duration, Instant};

struct Budget {
    left: u64,
    until: Instant,
}

impl Budget {
    fn enter(&mut self, search: &mut Expert<'_>) -> bool {
        if self.left == 0 || Instant::now() >= self.until || !search.enter() {
            return false;
        }
        self.left -= 1;
        true
    }

    fn stopped(&self, search: &Expert<'_>) -> bool {
        self.left == 0 || Instant::now() >= self.until || search.stopped()
    }
}

pub(super) fn find(
    search: &mut Expert<'_>,
    b: &Board,
    cache: &Cache,
    nc: bool,
    depth: u8,
) -> Option<usize> {
    if depth < 5 || !matches!(search.rule, Rule::Free | Rule::Exact) {
        return None;
    }
    let now = Instant::now();
    let allowance = search
        .control
        .and_then(|c| c.deadline)
        .map_or(Duration::from_millis(100), |d| {
            (d.saturating_duration_since(now) / 8).min(Duration::from_millis(100))
        });
    let mut budget = Budget {
        left: (search.max_nodes / 20).min(2_500),
        until: now + allowance,
    };
    find_with_budget(search, b, cache, nc, &mut budget)
}

fn find_with_budget(
    search: &mut Expert<'_>,
    b: &Board,
    cache: &Cache,
    nc: bool,
    budget: &mut Budget,
) -> Option<usize> {
    let s = search.root;
    let r = search.rule;
    // Heuristic candidate filtering is incomplete by design; a failure to find
    // a proof means unknown. Every accepted proof covers all defender replies.
    let candidates = ranked(b, cache, s, r, nc, N * N, false);
    for p in candidates
        .into_iter()
        .filter(|&p| cache.get(p, s).threes >= 2)
        .take(4)
    {
        if !budget.enter(search) {
            return None;
        }
        if prove_candidate(search, b, cache, p, nc, budget) {
            return Some(p);
        }
        if budget.stopped(search) {
            return None;
        }
    }
    None
}

fn prove_candidate(
    search: &mut Expert<'_>,
    b: &Board,
    cache: &Cache,
    p: usize,
    nc: bool,
    budget: &mut Budget,
) -> bool {
    let s = search.root;
    let enemy = 3 - s;
    let r = search.rule;
    if !matches!(r, Rule::Free | Rule::Exact) || !legal_for(b, p, s, r, nc) {
        return false;
    }
    let mut next = *b;
    next[p] = s;
    let after = cache.after(&next, p, r);
    // A real VCT proof starts with a non-four threat; VCF covers immediate wins.
    if win(&next, p, s, r)
        || !wins(&next, &after, s, r, false).is_empty()
        || !wins(&next, &after, enemy, r, false).is_empty()
    {
        return false;
    }
    // An attack witness is a future placement f with two distinct legal
    // winning cells a,b. Store all such finishing cells, not a heuristic count.
    let mut witnesses = Vec::new();
    for f in ranked(&next, &after, s, r, false, N * N, true)
        .into_iter()
        .filter(|&f| after.get(f, s).fours >= 2)
    {
        if !budget.enter(search) {
            return false;
        }
        let mut fork = next;
        fork[f] = s;
        let fc = after.after(&fork, f, r);
        let finishes = wins(&fork, &fc, s, r, false);
        if finishes.len() >= 2 {
            witnesses.push((f, finishes));
        }
    }
    if witnesses.len() < 2 {
        return false;
    }

    let mut checked = 0;
    for q in 0..N * N {
        if !legal_for(&next, q, enemy, r, false) {
            continue;
        }
        if !budget.enter(search) {
            return false;
        }
        checked += 1;
        let mut reply = next;
        reply[q] = enemy;
        if win(&reply, q, enemy, r) {
            return false;
        }
        // A counter-four can force an immediate defense. Verify actual
        // winning cells, rather than accepting the fork through counterplay.
        let rc = after.after(&reply, q, r);
        let counters = wins(&reply, &rc, enemy, r, false);
        let covered = witnesses.iter().any(|(f, finishes)| {
            *f != q
                && finishes.iter().filter(|&&a| a != q).count() >= 2
                && counters.iter().all(|&c| c == *f)
        });
        if !covered {
            return false;
        }
    }
    // In Free/Exact, any defender response after f can occupy at most one
    // of the two remaining winning cells. It has no immediate win of its
    // own: the counter-cell set was empty or entirely blocked by f.
    checked > 0 && !search.stopped() && Instant::now() < budget.until
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expert::{choose, choose_vcf_only, Limits};
    use std::collections::HashMap;

    fn cross() -> Board {
        let mut b = [0; N * N];
        for p in [111, 113, 97, 127] {
            b[p] = 1;
        }
        for p in [0, 14, 210, 224] {
            b[p] = 2;
        }
        b
    }

    fn proof(b: &Board, rule: Rule, p: usize, left: u64) -> bool {
        let cache = Cache::new(b, rule);
        let mut search = Expert {
            root: 1,
            rule,
            control: None,
            max_nodes: 10_000,
            nodes: 0,
            proof_left: 0,
            table: HashMap::new(),
        };
        let mut budget = Budget {
            left,
            until: Instant::now() + Duration::from_secs(10),
        };
        prove_candidate(&mut search, b, &cache, p, false, &mut budget)
    }

    #[test]
    fn proves_double_three_for_free_and_exact() {
        let b = cross();
        for rule in [Rule::Free, Rule::Exact] {
            assert!(proof(&b, rule, 112, 2_500));
        }
    }

    #[test]
    fn rejects_counter_four_and_unsupported_rules() {
        let mut b = cross();
        for p in [1, 2] {
            b[p] = 2;
        }
        // Defender can play 3, threatening to win at 4. The planned
        // fork witnesses cannot simultaneously block that threat.
        assert!(!proof(&b, Rule::Free, 112, 2_500));
        assert!(!proof(&cross(), Rule::Blocked, 112, 2_500));
        assert!(!proof(&cross(), Rule::Renju, 112, 2_500));
    }

    #[test]
    fn exhaustion_never_certifies_a_partial_proof() {
        assert!(!proof(&cross(), Rule::Free, 112, 2));
    }

    #[test]
    fn depth_limit_and_ablation_disable_vct() {
        let b = cross();
        let limits = Limits {
            max_depth: 4,
            max_nodes: 2_000,
        };
        assert_eq!(
            choose(b, 1, Rule::Free, false, limits, None).threat_depth,
            None
        );
        assert_eq!(
            choose_vcf_only(
                b,
                1,
                Rule::Free,
                false,
                Limits {
                    max_depth: 5,
                    ..limits
                },
                None
            )
            .threat_depth,
            None
        );
    }
}
