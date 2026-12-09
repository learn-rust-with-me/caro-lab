//! Conservative VCT subset: a five-ply double-three-to-fork proof.
//! Only Free and Exact are enabled. Under those rules an opponent placement
//! cannot create/remove a winning line for the attacker except by occupying
//! its planned move or winning cell. Blocked and Renju require a different
//! proof of that monotonicity and intentionally fall back to existing search.
use super::{legal_for, win, wins, wins_after, Board, Cache, Expert, Rule, N};
use caro_core::{at, DIR};
use std::time::{Duration, Instant};

struct Budget {
    left: u64,
    until: Option<Instant>,
}

impl Budget {
    fn expired(&self) -> bool {
        self.until
            .is_some_and(|deadline| Instant::now() >= deadline)
    }

    fn enter(&mut self, search: &mut Expert<'_>) -> bool {
        if self.left == 0 || self.expired() || !search.enter() {
            return false;
        }
        self.left -= 1;
        true
    }

    fn stopped(&self, search: &Expert<'_>) -> bool {
        self.left == 0 || self.expired() || search.stopped()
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
    // A supplied wall deadline still limits the local proof to one eighth
    // of remaining time (100 ms max). Node-only tests have no clock cutoff.
    let until = search
        .control
        .and_then(|c| c.deadline)
        .map(|d| now + (d.saturating_duration_since(now) / 8).min(Duration::from_millis(100)));
    let mut budget = Budget {
        left: (search.max_nodes / 20).min(2_500),
        until,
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
    let mut candidates: Vec<_> = (0..N * N)
        .filter(|&p| cache.get(p, s).threes >= 2 && legal_for(b, p, s, r, nc))
        .collect();
    candidates.sort_unstable_by_key(|&p| {
        let center = 14 - ((p % N).abs_diff(7) + (p / N).abs_diff(7)) as i64;
        let value = 12 * cache.get(p, s).rank + 11 * cache.get(p, 3 - s).rank + center * 100;
        (std::cmp::Reverse(value), p)
    });
    for p in candidates.into_iter().take(4) {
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
    for f in (0..N * N).filter(|&f| after.get(f, s).fours >= 2 && legal_for(&next, f, s, r, false))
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
        let counters = new_winning_cells(&reply, q, enemy, r);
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
    checked > 0 && !search.stopped() && !budget.expired()
}

// Precondition: before the placement at q, this side had no legal immediate
// win. Free/Exact only: any newly created winning cell shares a five-cell
// window with q. Other cells are unchanged; verify the actual rule at each
// candidate. This avoids rebuilding the entire pattern cache for every reply.
fn new_winning_cells(b: &Board, q: usize, side: u8, rule: Rule) -> Vec<usize> {
    debug_assert!(matches!(rule, Rule::Free | Rule::Exact));
    let (x, y) = ((q % N) as i32, (q / N) as i32);
    let mut cells = Vec::new();
    for (dx, dy) in DIR {
        for k in [-4, -3, -2, -1, 1, 2, 3, 4] {
            let (cx, cy) = (x + dx * k, y + dy * k);
            if at(b, cx, cy) != Some(0) {
                continue;
            }
            let p = cy as usize * N + cx as usize;
            if wins_after(b, p, side, rule, false) {
                cells.push(p);
            }
        }
    }
    cells.sort_unstable();
    cells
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
            until: Some(Instant::now() + Duration::from_secs(10)),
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
    fn local_counter_scan_matches_full_scan() {
        for rule in [Rule::Free, Rule::Exact] {
            for side in [1, 2] {
                let mut seed = 0x1234_5678_u64;
                for _ in 0..48 {
                    let mut b = [0; N * N];
                    for _ in 0..40 {
                        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                        let p = (seed >> 32) as usize % (N * N);
                        if b[p] == 0 {
                            b[p] = 1 + ((seed >> 24) & 1) as u8;
                        }
                    }
                    let cache = Cache::new(&b, rule);
                    if !wins(&b, &cache, side, rule, false).is_empty() {
                        continue;
                    }
                    for q in (0..N * N).filter(|&p| b[p] == 0).step_by(13) {
                        let mut next = b;
                        next[q] = side;
                        if win(&next, q, side, rule) {
                            continue;
                        }
                        let expected = wins(&next, &Cache::new(&next, rule), side, rule, false);
                        assert_eq!(new_winning_cells(&next, q, side, rule), expected);
                    }
                }
                // Gap and edge fixtures ensure this tests actual counters.
                for stones in [[0, 1, 3], [N + 1, N + 3, N + 4]] {
                    let mut b = [0; N * N];
                    for p in stones {
                        b[p] = side;
                    }
                    assert!(wins(&b, &Cache::new(&b, rule), side, rule, false).is_empty());
                    let q = if stones[0] == 0 { 4 } else { N + 2 };
                    b[q] = side;
                    let expected = wins(&b, &Cache::new(&b, rule), side, rule, false);
                    assert!(!expected.is_empty());
                    assert_eq!(new_winning_cells(&b, q, side, rule), expected);
                }
            }
        }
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
