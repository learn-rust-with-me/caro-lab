//! Rule-aware replay and compressed policy differential checks.
//! All legal actions use caro-core::legal_for, including black Renju defenses.
use caro_core::{legal_for, win, Board, Rule, N};

const CROSS: &[usize] = &[111, 0, 113, 14, 97, 210, 127, 224];
const WHITE_CROSS: &[usize] = &[0, 111, 14, 113, 210, 97, 224, 127, 7];
const COUNTER: &[usize] = &[111, 0, 113, 1, 97, 2, 127, 3];
const WHITE_COUNTER: &[usize] = &[0, 111, 1, 113, 2, 97, 3, 127, 14];
const BLOCKED_FIVE: &[usize] = &[108, 107, 109, 113, 111, 0, 112, 224];
// Gap at 110 connects three and two stones, never previously five.
const GAP_SIX: &[usize] = &[107, 0, 108, 14, 109, 210, 111, 224, 112, 7];
const EXACT_FIVE: &[usize] = &[108, 0, 109, 14, 110, 210, 111, 224];
const DOUBLE_FOUR: &[usize] = &[109, 0, 110, 14, 111, 210, 67, 224, 82, 7, 97, 217];
const EXTENSIONS: &[usize] = &[110, 114, 82, 142];
const FINISHES: &[usize] = &[109, 110, 114, 115, 67, 82, 142, 157];

#[derive(Clone, Copy)]
struct Config {
    rule: Rule,
    attacker: u8,
    no_center: bool,
}

impl Config {
    fn lean(self) -> String {
        let rule = match self.rule {
            Rule::Free => "free",
            Rule::Blocked => "blocked",
            Rule::Exact => "exact",
            Rule::Renju => "renju",
        };
        let side = if self.attacker == 1 { "x" } else { "o" };
        format!("⟨.{rule}, .{side}, {}⟩", self.no_center)
    }
}

#[derive(Clone)]
enum Policy {
    Terminal,
    Attack(Vec<usize>, Box<Policy>),
    Defend(Box<Policy>),
}

impl Policy {
    fn attack(moves: &[usize], next: Self) -> Self {
        Self::Attack(moves.to_vec(), Box::new(next))
    }

    fn defend(next: Self) -> Self {
        Self::Defend(Box::new(next))
    }

    fn lean(&self) -> String {
        match self {
            Self::Terminal => ".terminal".into(),
            Self::Attack(moves, next) => format!("(.attack {moves:?} {})", next.lean()),
            Self::Defend(next) => format!("(.defend {})", next.lean()),
        }
    }
}

type Position = (Board, u8, Option<bool>);

fn initial() -> Position {
    ([0; N * N], 1, None)
}

fn step(cfg: Config, s: &Position, m: usize) -> Option<Position> {
    if s.2.is_some() || !legal_for(&s.0, m, s.1, cfg.rule, cfg.no_center) {
        return None;
    }
    let mut b = s.0;
    b[m] = s.1;
    let result = if win(&b, m, s.1, cfg.rule) {
        Some(s.1 == cfg.attacker)
    } else if b.iter().all(|&v| v != 0) {
        Some(false)
    } else {
        None
    };
    Some((b, 3 - s.1, result))
}

fn replay(cfg: Config, moves: &[usize]) -> Option<Position> {
    moves.iter().try_fold(initial(), |s, &m| step(cfg, &s, m))
}

fn legal_moves(cfg: Config, s: &Position) -> impl Iterator<Item = usize> + '_ {
    (0..N * N).filter(move |&m| {
        s.2.is_none() && legal_for(&s.0, m, s.1, cfg.rule, cfg.no_center)
    })
}

fn verify(cfg: Config, s: &Position, fuel: usize, p: &Policy) -> bool {
    match p {
        Policy::Terminal => s.2 == Some(true),
        _ if fuel == 0 || s.2.is_some() => false,
        Policy::Attack(moves, next) => {
            s.1 == cfg.attacker
                && moves.iter().any(|&m| {
                    step(cfg, s, m).is_some_and(|child| verify(cfg, &child, fuel - 1, next))
                })
        }
        Policy::Defend(next) => {
            if s.1 == cfg.attacker {
                return false;
            }
            let mut moves = legal_moves(cfg, s).peekable();
            moves.peek().is_some()
                && moves.all(|m| {
                    step(cfg, s, m).is_some_and(|child| verify(cfg, &child, fuel - 1, next))
                })
        }
    }
}

fn vct() -> Policy {
    Policy::attack(
        &[112],
        Policy::defend(Policy::attack(
            EXTENSIONS,
            Policy::defend(Policy::attack(FINISHES, Policy::Terminal)),
        )),
    )
}

fn cfg(rule: Rule, attacker: u8) -> Config {
    Config {
        rule,
        attacker,
        no_center: false,
    }
}

struct Case {
    name: &'static str,
    cfg: Config,
    moves: &'static [usize],
    first: usize,
    fuel: usize,
    policy: Policy,
    expected: bool,
}

fn cases() -> Vec<Case> {
    use Rule::{Blocked, Exact, Free, Renju};
    let mut cases = Vec::new();
    for (name, rule, moves, attacker, expected) in [
        ("free_cross", Free, CROSS, 1, true),
        ("blocked_cross", Blocked, CROSS, 1, true),
        ("exact_cross", Exact, CROSS, 1, true),
        ("renju_white_cross", Renju, WHITE_CROSS, 2, true),
        ("renju_black_double_three", Renju, CROSS, 1, false),
        ("blocked_counterwin", Blocked, COUNTER, 1, false),
        ("exact_counterwin", Exact, COUNTER, 1, false),
        ("renju_white_counterwin", Renju, WHITE_COUNTER, 2, false),
    ] {
        cases.push(Case {
            name,
            cfg: cfg(rule, attacker),
            moves,
            first: 112,
            fuel: 5,
            policy: vct(),
            expected,
        });
    }
    for (name, rule, moves, first, expected) in [
        ("blocked_closed_five", Blocked, BLOCKED_FIVE, 110, false),
        ("exact_closed_five", Exact, BLOCKED_FIVE, 110, true),
        ("free_gap_six", Free, GAP_SIX, 110, true),
        ("blocked_gap_six", Blocked, GAP_SIX, 110, false),
        ("exact_gap_six", Exact, GAP_SIX, 110, false),
        ("renju_black_overline", Renju, GAP_SIX, 110, false),
        ("renju_black_exact", Renju, EXACT_FIVE, 112, true),
        ("renju_black_double_four", Renju, DOUBLE_FOUR, 112, false),
    ] {
        cases.push(Case {
            name,
            cfg: cfg(rule, 1),
            moves,
            first,
            fuel: 1,
            policy: Policy::attack(&[first], Policy::Terminal),
            expected,
        });
    }
    cases
}

fn outcome_lean(result: Option<bool>) -> &'static str {
    match result {
        Some(true) => ".win",
        Some(false) => ".nonwin",
        None => ".ongoing",
    }
}

fn check_case(c: &Case) -> Position {
    let root = replay(c.cfg, c.moves).unwrap_or_else(|| panic!("invalid prefix: {}", c.name));
    assert!(root.2.is_none(), "terminal root: {}", c.name);
    assert_eq!(root.1, c.cfg.attacker, "wrong actor: {}", c.name);
    assert_eq!(
        verify(c.cfg, &root, c.fuel, &c.policy),
        c.expected,
        "{}",
        c.name
    );
    root
}

fn invalid_replays() -> Vec<(Config, Vec<usize>)> {
    let mut after_win = EXACT_FIVE.to_vec();
    after_win.extend([112, 1]);
    let mut forbidden = CROSS.to_vec();
    forbidden.push(112);
    vec![
        (cfg(Rule::Free, 1), vec![0, 0]),
        (cfg(Rule::Free, 1), vec![225]),
        (
            Config {
                no_center: true,
                ..cfg(Rule::Free, 1)
            },
            vec![112],
        ),
        (cfg(Rule::Exact, 1), after_win),
        (cfg(Rule::Renju, 1), forbidden),
    ]
}

fn main() {
    println!("import CaroVerify\nopen CaroVerify CaroVerify.Threat");
    println!("set_option maxRecDepth 4096");
    println!("set_option maxHeartbeats 50000000");
    for c in cases() {
        let root = check_case(&c);
        let legal: Vec<_> = legal_moves(c.cfg, &root).collect();
        let name = c.name;
        let first = c.first;
        let config = c.cfg.lean();
        let mut next_moves = c.moves.to_vec();
        next_moves.push(first);
        let next = step(c.cfg, &root, first);
        let next_outcome = next
            .as_ref()
            .map_or("none".to_owned(), |s| format!("some {}", outcome_lean(s.2)));
        println!("def {name}Cfg : RuleConfig := {config}");
        println!("def {name}Moves : List Nat := {:?}", c.moves);
        println!("def {name}Policy : Policy := {}", c.policy.lean());
        println!("#guard (replayRules {name}Cfg {name}Moves).isSome");
        println!(
            "#guard ((replayRules {name}Cfg {name}Moves).map (fun s => ruleMoves {name}Cfg s)) == some {legal:?}"
        );
        println!(
            "#guard decide ((replayRules {name}Cfg {name}Moves).map (fun s => s.result) = some .ongoing)"
        );
        println!(
            "#guard decide ((replayRules {name}Cfg {next_moves:?}).map (fun s => s.result) = {next_outcome})"
        );
        println!(
            "#guard verifyRuleReplay {name}Cfg {name}Moves {} {name}Policy == {}",
            c.fuel, c.expected
        );
    }
    for (config, moves) in invalid_replays() {
        assert!(replay(config, &moves).is_none());
        let config = config.lean();
        println!("#guard !(replayRules ({config} : RuleConfig) {moves:?}).isSome");
        println!(
            "#guard !(verifyRuleReplay ({config} : RuleConfig) {moves:?} 5 (.attack [112] .terminal))"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_board_vct_and_counterwins() {
        for c in cases().iter().take(8) {
            check_case(c);
        }
    }

    #[test]
    fn exact_five_blocking_and_overline() {
        for c in cases().iter().skip(8) {
            check_case(c);
        }
    }

    #[test]
    fn renju_black_forbidden_moves_not_legal() {
        let config = cfg(Rule::Renju, 1);
        for (moves, m) in [(CROSS, 112), (GAP_SIX, 110), (DOUBLE_FOUR, 112)] {
            let root = replay(config, moves).unwrap();
            assert!(step(config, &root, m).is_none());
            assert!(!legal_moves(config, &root).any(|q| q == m));
        }
    }

    #[test]
    fn invalid_replay_never_becomes_initial_board() {
        for (config, moves) in invalid_replays() {
            assert!(replay(config, &moves).is_none());
        }
    }

    #[test]
    fn opening_restriction_and_terminal_stop() {
        let config = Config {
            no_center: true,
            ..cfg(Rule::Free, 1)
        };
        assert!(step(config, &initial(), 112).is_none());
        let root = replay(config, &[0, 14]).unwrap();
        assert!(step(config, &root, 112).is_some());
        let config = cfg(Rule::Exact, 1);
        let root = replay(config, EXACT_FIVE).unwrap();
        let won = step(config, &root, 112).unwrap();
        assert_eq!(won.2, Some(true));
        assert_eq!(legal_moves(config, &won).count(), 0);
        assert!(step(config, &won, 1).is_none());
    }
}
