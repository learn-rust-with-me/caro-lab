//! Independent strategy replay. Uses only caro-core, never the PNS tree,
//! pattern cache, candidate ranking or proof-number arithmetic.
use crate::SearchControl;
use caro_core::{legal_for, win, Board, Rule, N};

const CHECK_CAP: usize = 2_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attack {
    pub position: usize,
    /// None means this move itself wins. Some contains explicit replies;
    /// every omitted legal defense must allow an actual immediate win.
    pub defenses: Option<Vec<Reply>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub position: usize,
    pub attack: Attack,
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_depth: u8,
    pub max_checks: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_depth: 15,
            max_checks: 1_000_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Verification {
    pub proven_depth: u8,
    pub checks: usize,
}

struct Verifier<'a> {
    attacker: u8,
    rule: Rule,
    cap: usize,
    checks: usize,
    control: Option<&'a SearchControl<'a>>,
}

impl Verifier<'_> {
    fn tick(&mut self) -> Option<()> {
        if self.checks >= self.cap || self.control.is_some_and(|c| c.stopped()) {
            return None;
        }
        self.checks += 1;
        Some(())
    }

    fn winning_move(&mut self, b: &Board, p: usize) -> Option<bool> {
        self.tick()?;
        if !legal_for(b, p, self.attacker, self.rule, false) {
            return Some(false);
        }
        let mut child = *b;
        child[p] = self.attacker;
        Some(win(&child, p, self.attacker, self.rule))
    }

    fn attack(
        &mut self,
        board: &Board,
        cert: &Attack,
        remaining: u8,
        no_center: bool,
    ) -> Option<u8> {
        self.tick()?;
        if remaining == 0
            || !legal_for(
                board,
                cert.position,
                self.attacker,
                self.rule,
                no_center,
            )
        {
            return None;
        }
        let mut b = *board;
        b[cert.position] = self.attacker;
        if win(&b, cert.position, self.attacker, self.rule) {
            return cert.defenses.is_none().then_some(1);
        }
        let replies = cert.defenses.as_ref()?;
        if remaining < 3 || replies.len() > N * N {
            return None;
        }
        let defender = 3 - self.attacker;
        let mut explicit = [None; N * N];
        for reply in replies {
            self.tick()?;
            if !legal_for(&b, reply.position, defender, self.rule, false)
                || explicit[reply.position].replace(&reply.attack).is_some()
            {
                return None;
            }
        }

        // Compute actual immediate wins independently, once per attack.
        // Free/Exact: occupying a different cell with the opposing color
        // cannot create an attacker winning line. Each omitted reply must
        // still pass a direct win check on the resulting board.
        let mut immediate = Vec::new();
        for p in 0..N * N {
            if self.winning_move(&b, p)? {
                immediate.push(p);
            }
        }
        let mut worst = 0;
        for (q, branch) in explicit.into_iter().enumerate() {
            self.tick()?;
            if !legal_for(&b, q, defender, self.rule, false) {
                continue;
            }
            let mut child = b;
            child[q] = defender;
            if win(&child, q, defender, self.rule) {
                return None;
            }
            let length = if let Some(next) = branch {
                2 + self.attack(&child, next, remaining - 2, false)?
            } else {
                let mut found = false;
                for &p in &immediate {
                    if self.winning_move(&child, p)? {
                        found = true;
                        break;
                    }
                }
                if !found {
                    return None;
                }
                3
            };
            worst = worst.max(length);
        }
        // No legal defender move is a draw, not a proved win.
        (worst != 0 && worst <= remaining).then_some(worst)
    }
}

/// Replay a strategy against every legal defender move. Returns None for
/// invalid/unsupported positions, missing replies, defender wins, malformed
/// certificates, excessive work/depth, or cancellation. No search fallback.
pub fn verify(
    board: Board,
    attacker: u8,
    rule: Rule,
    no_center: bool,
    cert: &Attack,
    limits: Limits,
    control: Option<&SearchControl<'_>>,
) -> Option<Verification> {
    if !(1..=2).contains(&attacker)
        || !matches!(rule, Rule::Free | Rule::Exact)
        || limits.max_depth == 0
        || limits.max_checks == 0
        || control.is_some_and(|c| c.stopped())
        || board
            .iter()
            .enumerate()
            .any(|(p, &s)| s > 2 || (s != 0 && win(&board, p, s, rule)))
    {
        return None;
    }
    let mut verifier = Verifier {
        attacker,
        rule,
        cap: limits.max_checks.min(CHECK_CAP),
        checks: 0,
        control,
    };
    let proven_depth = verifier.attack(&board, cert, limits.max_depth.min(15), no_center)?;
    if control.is_some_and(|c| c.stopped()) {
        return None;
    }
    Some(Verification {
        proven_depth,
        checks: verifier.checks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::time::Instant;

    fn open_three() -> Board {
        let mut b = [0; N * N];
        b[110..113].fill(1);
        b[0] = 2;
        b[14] = 2;
        b[224] = 2;
        b
    }

    fn three_ply() -> Attack {
        Attack {
            position: 113,
            defenses: Some(vec![]),
        }
    }

    #[test]
    fn validates_manual_certificate_and_rejects_short_depth() {
        let b = open_three();
        for rule in [Rule::Free, Rule::Exact] {
            let cert = three_ply();
            let result = verify(b, 1, rule, false, &cert, Limits::default(), None);
            assert_eq!(result.unwrap().proven_depth, 3);
            assert!(verify(
                b,
                1,
                rule,
                false,
                &cert,
                Limits {
                    max_depth: 2,
                    ..Limits::default()
                },
                None,
            )
            .is_none());
        }
    }

    #[test]
    fn rejects_wrong_claim_illegal_move_and_missing_defense() {
        let b = open_three();
        for cert in [
            Attack {
                position: 113,
                defenses: None,
            },
            Attack {
                position: N * N,
                defenses: None,
            },
            Attack {
                position: 110,
                defenses: None,
            },
            Attack {
                position: 100,
                defenses: Some(vec![]),
            },
        ] {
            assert!(verify(b, 1, Rule::Free, false, &cert, Limits::default(), None).is_none());
        }
    }

    #[test]
    fn rejects_counter_win_and_duplicate_replies() {
        let mut b = open_three();
        b[0..4].fill(2);
        assert!(verify(
            b,
            1,
            Rule::Free,
            false,
            &three_ply(),
            Limits::default(),
            None,
        )
        .is_none());
        let duplicate = Reply {
            position: 100,
            attack: Attack {
                position: 109,
                defenses: None,
            },
        };
        let cert = Attack {
            position: 113,
            defenses: Some(vec![duplicate.clone(), duplicate]),
        };
        assert!(verify(
            open_three(),
            1,
            Rule::Free,
            false,
            &cert,
            Limits::default(),
            None,
        )
        .is_none());
    }

    #[test]
    fn resource_exhaustion_cancellation_and_unsupported_rules_fail_closed() {
        let b = open_three();
        let cert = three_ply();
        assert!(verify(
            b,
            1,
            Rule::Free,
            false,
            &cert,
            Limits {
                max_checks: 2,
                ..Limits::default()
            },
            None,
        )
        .is_none());
        let cancel = AtomicBool::new(false);
        let control = SearchControl {
            cancel: &cancel,
            deadline: Some(Instant::now()),
        };
        assert!(verify(
            b,
            1,
            Rule::Free,
            false,
            &cert,
            Limits::default(),
            Some(&control),
        )
        .is_none());
        for rule in [Rule::Blocked, Rule::Renju] {
            assert!(verify(b, 1, rule, false, &cert, Limits::default(), None).is_none());
        }
    }
}
