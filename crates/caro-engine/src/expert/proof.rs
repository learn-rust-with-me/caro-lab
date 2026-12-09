//! Experimental bounded proof-number search, separate from the playing engine.
//! A positive result certifies a win within the depth limit. Missing proofs
//! are Unknown: attacker move selection is deliberately incomplete.
use super::{legal_for, ranked, win, wins, Board, Cache, Rule, SearchControl, N};

pub mod certificate;

const INF: u32 = 1_000_000_000;
const NODE_CAP: usize = 32_768;
const ATTACK_WIDTH: usize = 12;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_depth: u8,
    pub max_nodes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_depth: 15,
            max_nodes: 8_192,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Result {
    /// Only present when the root proposition has been proved.
    pub position: Option<usize>,
    /// Upper bound on plies to win under every legal defender response.
    pub proven_depth: Option<u8>,
    pub nodes: usize,
    pub expansions: usize,
    pub proof_number: u32,
    pub disproof_number: u32,
    pub certificate: Option<certificate::Attack>,
    pub verification_checks: usize,
}

struct Node {
    board: Board,
    side: u8,
    remaining: u8,
    played: Option<usize>,
    children: Vec<usize>,
    omitted: bool,
    implicit_depth: u8,
    open: bool,
    pn: u32,
    dn: u32,
    length: Option<u8>,
    best: Option<usize>,
}

impl Node {
    fn new(board: Board, side: u8, remaining: u8, played: Option<usize>) -> Self {
        Self {
            board,
            side,
            remaining,
            played,
            children: Vec::new(),
            omitted: false,
            implicit_depth: 0,
            open: true,
            pn: 1,
            dn: 1,
            length: None,
            best: None,
        }
    }

    fn prove(&mut self, length: u8, best: Option<usize>) {
        self.pn = 0;
        self.dn = INF;
        self.open = false;
        self.length = Some(length);
        self.best = best;
    }

    fn refute(&mut self) {
        self.pn = INF;
        self.dn = 0;
        self.open = false;
    }
}

fn add(a: u32, b: u32) -> u32 {
    a.saturating_add(b).min(INF)
}

struct Tree<'a> {
    nodes: Vec<Node>,
    attacker: u8,
    rule: Rule,
    no_center: bool,
    cap: usize,
    control: Option<&'a SearchControl<'a>>,
    expansions: usize,
}

impl Tree<'_> {
    fn stopped(&self) -> bool {
        self.control.is_some_and(|c| c.stopped())
    }

    // Expand one frontier node. Never partially install defender children.
    fn expand(&mut self, id: usize) {
        if self.stopped() {
            self.nodes[id].open = false;
            return;
        }
        self.expansions += 1;
        let b = self.nodes[id].board;
        let side = self.nodes[id].side;
        let remaining = self.nodes[id].remaining;
        let is_or = side == self.attacker;
        let nc = id == 0 && self.no_center;
        let legal: Vec<_> = (0..N * N)
            .filter(|&p| legal_for(&b, p, side, self.rule, nc))
            .collect();
        if remaining == 0 || legal.is_empty() {
            self.nodes[id].refute();
            return;
        }
        let cache = Cache::new(&b, self.rule);
        if let Some(&p) = wins(&b, &cache, side, self.rule, nc).first() {
            if is_or {
                self.nodes[id].prove(1, Some(p));
            } else {
                self.nodes[id].refute();
            }
            return;
        }
        if remaining == 1 {
            self.nodes[id].refute();
            return;
        }

        // In Free/Exact an opponent placement cannot invalidate an existing
        // winning cell except by occupying it. Non-blocking replies therefore
        // lose immediately. Renju and Blocked are excluded from this solver.
        let threats = wins(&b, &cache, 3 - side, self.rule, false);
        let (moves, omitted, implicit_depth) = if threats.is_empty() {
            let ordered = ranked(&b, &cache, side, self.rule, nc, N * N, false);
            if is_or {
                let moves: Vec<_> = ordered.into_iter().take(ATTACK_WIDTH).collect();
                let omitted = moves.len() < legal.len();
                (moves, omitted, 0)
            } else {
                (ordered, false, 0)
            }
        } else {
            let replies: Vec<_> = legal
                .iter()
                .copied()
                .filter(|&p| threats.len() == 1 && p == threats[0])
                .collect();
            if replies.is_empty() {
                if is_or {
                    self.nodes[id].refute();
                } else {
                    self.nodes[id].prove(2, None);
                }
                return;
            }
            let implicit = if !is_or && replies.len() < legal.len() {
                2
            } else {
                0
            };
            (replies, false, implicit)
        };

        if self.stopped() || self.nodes.len() + moves.len() > self.cap {
            // Resource exhaustion is an unresolved, closed frontier. It is
            // neither a proof nor a disproof, and cannot be chosen repeatedly.
            self.nodes[id].open = false;
            return;
        }
        let first = self.nodes.len();
        for p in moves {
            let mut child = b;
            child[p] = side;
            self.nodes
                .push(Node::new(child, 3 - side, remaining - 1, Some(p)));
        }
        let end = self.nodes.len();
        self.nodes[id].children = (first..end).collect();
        self.nodes[id].omitted = omitted;
        self.nodes[id].implicit_depth = implicit_depth;
        self.update(id);
    }

    fn update(&mut self, id: usize) {
        let n = &self.nodes[id];
        if n.children.is_empty() {
            return;
        }
        let is_or = n.side == self.attacker;
        let mut pn = if is_or { INF } else { 0 };
        let mut dn = if is_or { u32::from(n.omitted) } else { INF };
        let mut open = false;
        let mut length = n.implicit_depth;
        let mut best = None;
        let mut shortest = u8::MAX;
        for &child in &n.children {
            let c = &self.nodes[child];
            open |= c.open;
            if is_or {
                pn = pn.min(c.pn);
                dn = add(dn, c.dn);
                if let Some(d) = c.length {
                    if c.pn == 0 && d + 1 < shortest {
                        shortest = d + 1;
                        best = c.played;
                    }
                }
            } else {
                pn = add(pn, c.pn);
                dn = dn.min(c.dn);
                if let Some(d) = c.length {
                    length = length.max(d + 1);
                }
            }
        }
        let n = &mut self.nodes[id];
        n.pn = pn;
        n.dn = dn;
        n.open = open && pn != 0 && dn != 0;
        if pn == 0 {
            n.prove(if is_or { shortest } else { length }, best);
        }
    }

    // Export only the proved strategy, not the search tree. An omitted
    // defender reply must independently be verified as an immediate loss.
    fn attack_certificate(&self, id: usize) -> Option<certificate::Attack> {
        let n = &self.nodes[id];
        if self.stopped() || n.side != self.attacker || n.pn != 0 {
            return None;
        }
        let position = n.best?;
        let defenses = if n.children.is_empty() {
            None
        } else {
            let defender = n.children.iter().find_map(|&i| {
                let child = &self.nodes[i];
                (child.played == Some(position) && child.pn == 0).then_some(child)
            })?;
            let replies = defender
                .children
                .iter()
                .map(|&i| {
                    Some(certificate::Reply {
                        position: self.nodes[i].played?,
                        attack: self.attack_certificate(i)?,
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            Some(replies)
        };
        Some(certificate::Attack { position, defenses })
    }

    fn most_proving_path(&self) -> Vec<usize> {
        let mut path = vec![0];
        loop {
            let id = *path.last().expect("nonempty path");
            let n = &self.nodes[id];
            let is_or = n.side == self.attacker;
            let next = n
                .children
                .iter()
                .copied()
                .filter(|&i| self.nodes[i].open)
                .min_by_key(|&i| {
                    let c = &self.nodes[i];
                    (if is_or { c.pn } else { c.dn }, i)
                });
            match next {
                Some(i) => path.push(i),
                None => return path,
            }
        }
    }
}

/// Prove a win for the side to move (Free/Exact only). All defender replies
/// are covered, except those soundly reduced to an immediate loss.
/// A node/depth/time limit or an omitted attacker move means Unknown, not
/// evidence of a forced loss. Not connected to interactive move selection.
pub fn solve(
    board: Board,
    attacker: u8,
    rule: Rule,
    no_center: bool,
    limits: Limits,
    control: Option<&SearchControl<'_>>,
) -> Result {
    let unknown = Result {
        proof_number: 1,
        disproof_number: 1,
        ..Result::default()
    };
    if !(1..=2).contains(&attacker)
        || !matches!(rule, Rule::Free | Rule::Exact)
        || limits.max_depth == 0
        || limits.max_nodes == 0
        || control.is_some_and(|c| c.stopped())
        || board.iter().enumerate().any(|(p, &s)| {
            s > 2 || (s != 0 && win(&board, p, s, rule))
        })
    {
        return unknown;
    }
    let cap = limits.max_nodes.min(NODE_CAP);
    let mut tree = Tree {
        nodes: vec![Node::new(board, attacker, limits.max_depth.min(15), None)],
        attacker,
        rule,
        no_center,
        cap,
        control,
        expansions: 0,
    };
    while tree.nodes[0].open && !tree.stopped() {
        let path = tree.most_proving_path();
        let id = *path.last().expect("nonempty path");
        tree.expand(id);
        for &parent in path.iter().rev().skip(1) {
            tree.update(parent);
        }
    }
    let root = &tree.nodes[0];
    let certified = if root.pn == 0 && !tree.stopped() {
        tree.attack_certificate(0).and_then(|cert| {
            let checked = certificate::verify(
                board,
                attacker,
                rule,
                no_center,
                &cert,
                certificate::Limits {
                    max_depth: limits.max_depth,
                    ..certificate::Limits::default()
                },
                control,
            )?;
            (Some(checked.proven_depth) == root.length && Some(cert.position) == root.best)
                .then_some((cert, checked))
        })
    } else {
        None
    };
    let (cert, checked) = match certified {
        Some((cert, checked)) => (Some(cert), Some(checked)),
        None => (None, None),
    };
    let proved = cert.is_some();
    // A search proof rejected or interrupted by the independent verifier is
    // Unknown. Never expose pn=0 as a certified result in that case.
    Result {
        position: if proved { root.best } else { None },
        proven_depth: checked.map(|v| v.proven_depth),
        nodes: tree.nodes.len(),
        expansions: tree.expansions,
        proof_number: if root.pn == 0 && !proved { 1 } else { root.pn },
        disproof_number: if root.pn == 0 && !proved { 1 } else { root.dn },
        certificate: cert,
        verification_checks: checked.map_or(0, |v| v.checks),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn open_three() -> Board {
        let mut b = [0; N * N];
        b[110..113].fill(1);
        for p in [0, 14, 224] {
            b[p] = 2;
        }
        b
    }

    #[test]
    fn immediate_win_is_a_one_ply_proof() {
        let mut b = [0; N * N];
        b[0..4].fill(1);
        let r = solve(b, 1, Rule::Free, false, Limits::default(), None);
        assert_eq!(r.position, Some(4));
        assert_eq!(r.proven_depth, Some(1));
        assert_eq!(r.proof_number, 0);
    }

    #[test]
    fn three_ply_proof_covers_every_defender_move() {
        let b = open_three();
        for rule in [Rule::Free, Rule::Exact] {
            let r = solve(b, 1, rule, false, Limits::default(), None);
            assert_eq!(r.proven_depth, Some(3));
            let p = r.position.expect("proved move");
            assert!(legal_for(&b, p, 1, rule, false));
            let mut after = b;
            after[p] = 1;
            for q in 0..N * N {
                if !legal_for(&after, q, 2, rule, false) {
                    continue;
                }
                let mut reply = after;
                reply[q] = 2;
                assert!(!win(&reply, q, 2, rule));
                assert!((0..N * N).any(|f| super::super::wins_after(
                    &reply, f, 1, rule, false
                )));
            }
        }
    }

    #[test]
    fn five_ply_certificate_replays_independently() {
        let mut b = [0; N * N];
        for p in [111, 113, 97, 127] {
            b[p] = 1;
        }
        for p in [0, 14, 210, 224] {
            b[p] = 2;
        }
        for rule in [Rule::Free, Rule::Exact] {
            let r = solve(b, 1, rule, false, Limits::default(), None);
            assert_eq!(r.proven_depth, Some(5));
            let cert = r.certificate.expect("certified five-ply proof");
            let checked = certificate::verify(
                b,
                1,
                rule,
                false,
                &cert,
                certificate::Limits::default(),
                None,
            )
            .expect("valid proof");
            assert_eq!(checked.proven_depth, 5);
            assert_eq!(r.verification_checks, checked.checks);

            // The root is a non-four threat. Omitting a legal reply must
            // invalidate this certificate rather than infer a forced win.
            let mut corrupt = cert.clone();
            corrupt.defenses.as_mut().expect("defense branches").pop();
            assert!(certificate::verify(
                b,
                1,
                rule,
                false,
                &corrupt,
                certificate::Limits::default(),
                None,
            )
            .is_none());
        }
    }

    #[test]
    fn node_and_depth_exhaustion_never_prove() {
        let b = open_three();
        for limits in [
            Limits {
                max_depth: 15,
                max_nodes: 1,
            },
            Limits {
                max_depth: 2,
                max_nodes: 512,
            },
        ] {
            let r = solve(b, 1, Rule::Free, false, limits, None);
            assert_eq!(r.position, None);
            assert_eq!(r.proven_depth, None);
            assert!(r.nodes <= limits.max_nodes);
        }
    }

    #[test]
    fn opponent_double_four_is_not_a_win_proof() {
        let mut b = [0; N * N];
        b[110..114].fill(2);
        let r = solve(b, 1, Rule::Free, false, Limits::default(), None);
        assert_eq!(r.position, None);
        assert_ne!(r.proof_number, 0);
    }

    #[test]
    fn unsupported_and_cancelled_positions_are_unknown() {
        let b = open_three();
        for rule in [Rule::Blocked, Rule::Renju] {
            let r = solve(b, 1, rule, false, Limits::default(), None);
            assert_eq!(r.position, None);
            assert_eq!(r.nodes, 0);
        }
        let cancel = AtomicBool::new(true);
        let control = SearchControl {
            cancel: &cancel,
            deadline: None,
        };
        let r = solve(b, 1, Rule::Free, false, Limits::default(), Some(&control));
        assert_eq!(r.position, None);
        assert_eq!(r.nodes, 0);
    }

    #[test]
    fn omitted_attack_branch_prevents_complete_disproof() {
        let b = [0; N * N];
        let mut root = Node::new(b, 1, 3, None);
        root.children.push(1);
        root.omitted = true;
        let mut child = Node::new(b, 2, 2, Some(112));
        child.refute();
        let mut tree = Tree {
            nodes: vec![root, child],
            attacker: 1,
            rule: Rule::Free,
            no_center: false,
            cap: 2,
            control: None,
            expansions: 0,
        };
        tree.update(0);
        assert_ne!(tree.nodes[0].dn, 0);
        assert_ne!(tree.nodes[0].pn, 0);
        assert!(!tree.nodes[0].open);
    }
}
