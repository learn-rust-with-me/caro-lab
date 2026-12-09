//! Opt-in tactical witness construction for an externally selected engine move.
//! This is not a proof verdict: export the witness to the independent Lean
//! checker. Failure, cancellation and exhausted budgets do not prove loss.
use super::{legal_for, ranked, win, Board, Rule, Scores, SearchControl, SearchStyle, N, PROFILES};

const MAX_PLIES: u8 = 9;
const MAX_NODES: u64 = 250_000;
const MAX_WIDTH: usize = 24;

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub rule: Rule,
    pub attacker: u8,
    pub no_center: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_plies: u8,
    pub max_nodes: u64,
    pub attack_width: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_plies: 5,
            max_nodes: MAX_NODES,
            attack_width: 16,
        }
    }
}

/// Layered existential attack menus. Universal defender moves are implicit,
/// and must be derived from the game afresh by the independent checker.
/// Menus from different successful branches may be unioned: extra attacker
/// choices do not remove any winning strategy. No defender pruning is used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Witness {
    pub candidate: usize,
    pub plies: u8,
    pub attack_menus: Vec<Vec<usize>>,
    pub visited_nodes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Report {
    InvalidHistory,
    InvalidCandidate,
    Unknown { visited_nodes: u64 },
    Witness(Witness),
}

type Menus = Vec<Vec<usize>>;

/// Replay only nonterminal prefixes; a claim must begin before a move.
pub(crate) fn replay(cfg: Config, history: &[usize]) -> Option<Board> {
    if !(1..=2).contains(&cfg.attacker) || history.len() >= N * N {
        return None;
    }
    let mut board = [0; N * N];
    let mut side = 1;
    for &p in history {
        if !legal_for(&board, p, side, cfg.rule, cfg.no_center) {
            return None;
        }
        board[p] = side;
        if win(&board, p, side, cfg.rule) {
            return None;
        }
        side = 3 - side;
    }
    (side == cfg.attacker).then_some(board)
}

struct Builder<'a> {
    cfg: Config,
    limit: u64,
    width: usize,
    nodes: u64,
    control: Option<&'a SearchControl<'a>>,
    // Previously observed winning squares are ordering hints only.
    hints: [bool; N * N],
}

impl Builder<'_> {
    fn stopped(&self) -> bool {
        self.nodes >= self.limit || self.control.is_some_and(|c| c.stopped())
    }

    fn enter(&mut self) -> bool {
        if self.stopped() {
            return false;
        }
        self.nodes += 1;
        true
    }

    fn attack(&mut self, b: &Board, plies: u8, forced: Option<usize>) -> Option<Menus> {
        if plies == 0 || !self.enter() {
            return None;
        }
        let side = self.cfg.attacker;
        let moves = if let Some(p) = forced {
            vec![p]
        } else if plies == 1 {
            // At the terminal layer, try known finishing squares first, then
            // every other square. Geometry and legality are always rechecked.
            let mut moves = Vec::with_capacity(N * N);
            moves.extend((0..N * N).filter(|&p| self.hints[p]));
            moves.extend((0..N * N).filter(|&p| !self.hints[p]));
            moves
        } else {
            ranked(
                b,
                &Scores::new(b, self.cfg.rule),
                side,
                self.width,
                self.cfg.rule,
                self.cfg.no_center,
                SearchStyle {
                    profile: PROFILES[0],
                    seed: 0,
                },
            )
        };
        for p in moves {
            if self.stopped() {
                return None;
            }
            if !legal_for(b, p, side, self.cfg.rule, self.cfg.no_center) {
                continue;
            }
            let mut child = *b;
            child[p] = side;
            let won = win(&child, p, side, self.cfg.rule);
            if plies == 1 && won {
                self.hints[p] = true;
                return Some(vec![vec![p]]);
            }
            // The layered witness is intentionally exact-length. An early
            // terminal cannot be represented by padding illegal moves.
            if plies > 1 && !won {
                if let Some(mut menus) = self.defend(&child, plies - 1) {
                    menus.insert(0, vec![p]);
                    return Some(menus);
                }
            }
        }
        None
    }

    fn defend(&mut self, b: &Board, plies: u8) -> Option<Menus> {
        if plies < 2 || !self.enter() {
            return None;
        }
        let side = 3 - self.cfg.attacker;
        let mut any = false;
        let mut merged: Menus = vec![Vec::new(); usize::from(plies / 2)];
        for p in 0..N * N {
            if self.stopped() {
                return None;
            }
            if !legal_for(b, p, side, self.cfg.rule, self.cfg.no_center) {
                continue;
            }
            any = true;
            let mut child = *b;
            child[p] = side;
            if win(&child, p, side, self.cfg.rule) {
                return None;
            }
            let menus = self.attack(&child, plies - 1, None)?;
            for (all, one) in merged.iter_mut().zip(menus) {
                for m in one {
                    if !all.contains(&m) {
                        all.push(m);
                    }
                }
            }
        }
        if !any {
            return None;
        }
        for menu in &mut merged {
            menu.sort_unstable();
        }
        Some(merged)
    }
}

/// Construct an untrusted bounded witness for a specific candidate from
/// choose/choose_controlled or any future expert solver. The caller must
/// pass the witness through Lean before treating it as a verified win.
/// Attack search is selective and exact-length; Unknown is not a loss.
/// Node budget counts recursive state entries; each entry performs bounded
/// board scans (Renju legality retains the existing recursive contract).
pub fn certify_move<'a>(
    cfg: Config,
    history: &[usize],
    candidate: usize,
    limits: Limits,
    control: Option<&'a SearchControl<'a>>,
) -> Report {
    let Some(board) = replay(cfg, history) else {
        return Report::InvalidHistory;
    };
    if !legal_for(&board, candidate, cfg.attacker, cfg.rule, cfg.no_center) {
        return Report::InvalidCandidate;
    }
    let mut builder = Builder {
        cfg,
        limit: limits.max_nodes.min(MAX_NODES),
        width: limits.attack_width.min(MAX_WIDTH),
        nodes: 0,
        control,
        hints: [false; N * N],
    };
    if builder.width > 0 {
        for plies in (1..=limits.max_plies.min(MAX_PLIES)).step_by(2) {
            if builder.stopped() {
                break;
            }
            if let Some(attack_menus) = builder.attack(&board, plies, Some(candidate)) {
                if control.is_some_and(|c| c.stopped()) {
                    break;
                }
                return Report::Witness(Witness {
                    candidate,
                    plies,
                    attack_menus,
                    visited_nodes: builder.nodes,
                });
            }
        }
    }
    Report::Unknown {
        visited_nodes: builder.nodes,
    }
}
