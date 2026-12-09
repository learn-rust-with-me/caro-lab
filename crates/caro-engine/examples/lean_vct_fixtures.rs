//! Replay-derived 15x15 Free VCT and shared-policy differential fixture.
//! All defender moves are enumerated from caro-core, not from the policy.
use caro_core::{legal, win, Board, Rule, N};

const ROOT: &[usize] = &[111, 0, 113, 14, 97, 210, 127, 224];
const COUNTER: &[usize] = &[111, 0, 113, 1, 97, 2, 127, 3];
const EXTENSIONS: &[usize] = &[110, 114, 82, 142];
const FINISHES: &[usize] = &[109, 110, 114, 115, 67, 82, 142, 157];

#[derive(Clone)]
enum Policy {
    Terminal,
    Attack(&'static [usize], Box<Policy>),
    Defend(Box<Policy>),
}

type Position = (Board, u8, Option<bool>);

fn initial() -> Position {
    ([0; N * N], 1, None)
}

fn step(s: &Position, m: usize) -> Option<Position> {
    if s.2.is_some() || !legal(&s.0, m, false) {
        return None;
    }
    let mut b = s.0;
    b[m] = s.1;
    let result = if win(&b, m, s.1, Rule::Free) {
        Some(s.1 == 1)
    } else if b.iter().all(|&v| v != 0) {
        Some(false)
    } else {
        None
    };
    Some((b, 3 - s.1, result))
}

fn replay(moves: &[usize]) -> Option<Position> {
    moves.iter().try_fold(initial(), |s, &m| step(&s, m))
}

fn legal_moves(s: &Position) -> impl Iterator<Item = usize> + '_ {
    (0..N * N).filter(|&m| s.2.is_none() && legal(&s.0, m, false))
}

fn immediate(s: &Position, side: u8) -> Vec<usize> {
    legal_moves(s)
        .filter(|&m| {
            let mut b = s.0;
            b[m] = side;
            win(&b, m, side, Rule::Free)
        })
        .collect()
}

fn policy(extensions: &'static [usize]) -> Policy {
    Policy::Attack(
        &[112],
        Box::new(Policy::Defend(Box::new(Policy::Attack(
            extensions,
            Box::new(Policy::Defend(Box::new(Policy::Attack(
                FINISHES,
                Box::new(Policy::Terminal),
            )))),
        )))),
    )
}

fn verify(s: &Position, fuel: usize, p: &Policy) -> bool {
    match p {
        Policy::Terminal => s.2 == Some(true),
        _ if fuel == 0 || s.2.is_some() => false,
        Policy::Attack(moves, child) => {
            s.1 == 1
                && moves.iter().any(|&m| {
                    step(s, m).is_some_and(|next| verify(&next, fuel - 1, child))
                })
        }
        Policy::Defend(child) => {
            s.1 == 2
                && legal_moves(s).next().is_some()
                && legal_moves(s).all(|m| {
                    step(s, m).is_some_and(|next| verify(&next, fuel - 1, child))
                })
        }
    }
}

fn coverage(root: &Position) -> (usize, usize) {
    let s = step(root, 112).expect("root attack legal");
    let mut first = 0;
    let mut second = 0;
    for d in legal_moves(&s) {
        first += 1;
        let t = step(&s, d).expect("legal defense");
        assert!(t.2.is_none(), "defender counterwin");
        let extension = EXTENSIONS
            .iter()
            .filter_map(|&m| step(&t, m))
            .find(|u| {
                u.2.is_none()
                    && legal_moves(u).next().is_some()
                    && legal_moves(u).all(|q| {
                        let v = step(u, q).expect("legal defense");
                        v.2.is_none()
                            && FINISHES.iter().any(|&w| {
                                step(&v, w).is_some_and(|end| end.2 == Some(true))
                            })
                    })
            })
            .expect("one extension must cover every legal reply");
        second += legal_moves(&extension).count();
    }
    (first, second)
}

impl Policy {
    fn lean(&self) -> String {
        match self {
            Self::Terminal => ".terminal".into(),
            Self::Attack(moves, next) => format!("(.attack {moves:?} {})", next.lean()),
            Self::Defend(next) => format!("(.defend {})", next.lean()),
        }
    }
}

fn main() {
    let root = replay(ROOT).unwrap();
    let attack = step(&root, 112).unwrap();
    let counter = replay(COUNTER).unwrap();
    let full = policy(EXTENSIONS);
    let reduced = policy(&[110]);
    assert!(immediate(&root, 1).is_empty());
    assert!(immediate(&attack, 1).is_empty());
    assert!(verify(&root, 5, &full));
    assert!(!verify(&root, 4, &full));
    assert!(!verify(&root, 5, &reduced));
    assert!(!verify(&counter, 5, &full));
    assert_eq!(coverage(&root), (216, 46_224));

    println!("import CaroVerify\nopen CaroVerify CaroVerify.Threat");
    println!("set_option maxRecDepth 4096");
    println!("set_option maxHeartbeats 50000000");
    println!("def vctMoves : List Nat := {ROOT:?}");
    println!("def vctRoot : FreePosition := (replayFree .x vctMoves).getD initialFree");
    println!("def vctCounter : FreePosition := (replayFree .x {COUNTER:?}).getD initialFree");
    println!("def vctPolicy : Policy := {}", full.lean());
    println!("def reducedPolicy : Policy := {}", reduced.lean());
    println!("#guard (replayFree .x vctMoves).isSome");
    println!("#guard decide (vctRoot.result = .ongoing)");
    println!("#guard (freeLegalMoves vctRoot.board).length == 217");
    println!("#guard (immediateFreeWins vctRoot.board .x).isEmpty");
    println!("#guard (immediateFreeWins (freeStep .x vctRoot 112).board .x).isEmpty");
    println!("#guard (freeLegalMoves (freeStep .x vctRoot 112).board).length == 216");
    println!("#guard verifyPolicy (freeGame .x) 5 vctRoot vctPolicy");
    println!("#guard !(verifyPolicy (freeGame .x) 4 vctRoot vctPolicy)");
    println!("#guard !(verifyPolicy (freeGame .x) 5 vctRoot reducedPolicy)");
    println!("#guard (replayFree .x {COUNTER:?}).isSome");
    println!("#guard decide ((freeStep .x (freeStep .x vctCounter 112) 4).result = .nonwin)");
    println!("#guard !(verifyPolicy (freeGame .x) 5 vctCounter vctPolicy)");
    println!("#guard !(verifyPolicy (freeGame .x) 5 vctRoot .terminal)");
    println!("#guard decide (policyStatus (freeGame .x) 5 vctRoot none = .unknown)");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_root_is_not_a_vcf_attack() {
        let root = replay(ROOT).unwrap();
        assert!(immediate(&root, 1).is_empty());
        assert!(immediate(&step(&root, 112).unwrap(), 1).is_empty());
    }

    #[test]
    fn full_board_vct_covers_every_defense() {
        let root = replay(ROOT).unwrap();
        assert!(verify(&root, 5, &policy(EXTENSIONS)));
        assert_eq!(coverage(&root), (216, 46_224));
    }

    #[test]
    fn reduced_menu_and_short_horizon_rejected() {
        let root = replay(ROOT).unwrap();
        assert!(!verify(&root, 5, &policy(&[110])));
        assert!(!verify(&root, 4, &policy(EXTENSIONS)));
    }

    #[test]
    fn defender_counterwin_rejected() {
        let root = replay(COUNTER).unwrap();
        let after = step(&step(&root, 112).unwrap(), 4).unwrap();
        assert_eq!(after.2, Some(false));
        assert!(!verify(&root, 5, &policy(EXTENSIONS)));
    }

    #[test]
    fn illegal_and_false_terminal_rejected() {
        let root = replay(ROOT).unwrap();
        assert!(step(&root, 111).is_none());
        assert!(replay(&[111, 111]).is_none());
        assert!(!verify(&root, 5, &Policy::Terminal));
    }
}
