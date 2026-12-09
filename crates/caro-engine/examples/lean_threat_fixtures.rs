//! Archived Free-rule forcing witness, using existing caro-core win/legal.
//! No engine search, new dependencies, or production policy changes.
use caro_core::{legal, win, Board, Rule, N};

const ARCHIVE: &str =
    include_str!("../../../verification/lean/fixtures/free_loss_36ec72d.json");

#[derive(Clone)]
enum Certificate {
    Terminal,
    Choose(usize, Box<Certificate>),
    All(Vec<(usize, Certificate)>),
}

fn legal_moves(board: &Board) -> Vec<usize> {
    (0..N * N).filter(|&p| legal(board, p, false)).collect()
}

fn result_after(board: &Board, p: usize, side: u8) -> Option<bool> {
    if win(board, p, side, Rule::Free) {
        Some(side == 1)
    } else if board.iter().all(|&v| v != 0) {
        Some(false)
    } else {
        None
    }
}

fn replay(moves: &[usize]) -> (Board, u8, Option<bool>) {
    let mut board = [0; N * N];
    let mut side = 1;
    let mut result = None;
    for &p in moves {
        assert!(result.is_none(), "post-terminal move");
        assert!(legal(&board, p, false), "illegal archive move");
        board[p] = side;
        result = result_after(&board, p, side);
        side = 3 - side;
    }
    (board, side, result)
}

fn archived_moves() -> Vec<usize> {
    let record: serde_json::Value = serde_json::from_str(ARCHIVE).unwrap();
    assert_eq!(record["schema_version"], 1);
    assert_eq!(record["rule"], "Free");
    assert_eq!(record["expert_side"], 2);
    assert_eq!(record["winner"], 1);
    let moves: Vec<usize> = serde_json::from_value(record["moves"].clone()).unwrap();
    assert_eq!(moves.len(), 53);
    assert_eq!(&moves[47..], &[99, 66, 36, 52, 38, 108]);
    assert_eq!(replay(&moves).2, Some(true));
    moves
}

fn build(board: &Board, side: u8, fuel: usize, ply: usize) -> Certificate {
    assert!(fuel > 0, "historical plan exceeds horizon");
    if side == 1 {
        let immediate = legal_moves(board).into_iter().find(|&p| {
            let mut next = *board;
            next[p] = 1;
            win(&next, p, 1, Rule::Free)
        });
        let p = immediate.unwrap_or_else(|| match ply {
            0 => 66,
            2 => 52,
            _ => panic!("no immediate win and no historical continuation"),
        });
        assert!(legal(board, p, false));
        let mut next = *board;
        next[p] = 1;
        let child = match result_after(&next, p, 1) {
            Some(true) => Certificate::Terminal,
            Some(false) => panic!("non-winning terminal"),
            None => build(&next, 2, fuel - 1, ply + 1),
        };
        Certificate::Choose(p, Box::new(child))
    } else {
        let moves = legal_moves(board);
        assert!(!moves.is_empty(), "empty AND is not a win");
        Certificate::All(
            moves
                .into_iter()
                .map(|p| {
                    let mut next = *board;
                    next[p] = 2;
                    assert!(result_after(&next, p, 2).is_none(), "counterwin/draw");
                    (p, build(&next, 1, fuel - 1, ply + 1))
                })
                .collect(),
        )
    }
}

fn verify(
    board: &Board,
    side: u8,
    result: Option<bool>,
    fuel: usize,
    cert: &Certificate,
) -> bool {
    match cert {
        Certificate::Terminal => result == Some(true),
        _ if fuel == 0 || result.is_some() => false,
        Certificate::Choose(p, child) => {
            if side != 1 || !legal(board, *p, false) {
                return false;
            }
            let mut next = *board;
            next[*p] = side;
            verify(&next, 3 - side, result_after(&next, *p, side), fuel - 1, child)
        }
        Certificate::All(replies) => {
            let moves = legal_moves(board);
            side == 2
                && !moves.is_empty()
                && moves.len() == replies.len()
                && moves.iter().zip(replies).all(|(&p, (q, child))| {
                    if p != *q {
                        return false;
                    }
                    let mut next = *board;
                    next[p] = side;
                    verify(&next, 3 - side, result_after(&next, p, side), fuel - 1, child)
                })
        }
    }
}

impl Certificate {
    fn lean(&self) -> String {
        match self {
            Self::Terminal => ".terminal".to_owned(),
            Self::Choose(p, child) => format!("(.choose {p} {})", child.lean()),
            Self::All(replies) => {
                let entries = replies
                    .iter()
                    .map(|(p, child)| format!("({p}, {})", child.lean()))
                    .collect::<Vec<_>>()
                    .join(",\n");
                format!("(.all [{entries}])")
            }
        }
    }

    fn stats(&self) -> (usize, usize, usize, usize) {
        match self {
            Self::Terminal => (0, 0, 1, 0),
            Self::Choose(_, child) => {
                let (o, a, t, e) = child.stats();
                (o + 1, a, t, e)
            }
            Self::All(replies) => replies.iter().fold(
                (0, 1, 0, replies.len()),
                |(o, a, t, e), (_, child)| {
                    let (co, ca, ct, ce) = child.stats();
                    (o + co, a + ca, t + ct, e + ce)
                },
            ),
        }
    }

    fn first_replies_mut(&mut self) -> &mut Vec<(usize, Certificate)> {
        match self {
            Self::Choose(_, child) => match child.as_mut() {
                Self::All(replies) => replies,
                _ => panic!("expected first defense node"),
            },
            _ => panic!("expected root attack"),
        }
    }
}

fn fixture() -> (Vec<usize>, Board, Certificate) {
    let moves = archived_moves();
    let (board, side, result) = replay(&moves[..48]);
    assert_eq!((side, result), (1, None));
    assert_eq!(legal_moves(&board).len(), 177);
    let cert = build(&board, 1, 5, 0);
    assert_eq!(cert.stats(), (351, 2, 349, 350));
    assert!(verify(&board, 1, None, 5, &cert));
    (moves, board, cert)
}

fn main() {
    let (moves, board, cert) = fixture();
    let mut missing = cert.clone();
    missing.first_replies_mut().pop().expect("defense");
    let mut duplicate = cert.clone();
    let replies = duplicate.first_replies_mut();
    replies[1] = replies[0].clone();
    let occupied = Certificate::Choose(moves[0], Box::new(Certificate::Terminal));
    assert!(!verify(&board, 1, None, 4, &cert));
    for invalid in [&missing, &duplicate, &occupied] {
        assert!(!verify(&board, 1, None, 5, invalid));
    }

    println!("import CaroVerify\nopen CaroVerify.Threat");
    println!("set_option maxRecDepth 4096");
    println!("def archivedPrefix : List Nat := {:?}", &moves[..48]);
    println!("def archivedRoot : FreePosition := (replayFree .x archivedPrefix).getD initialFree");
    println!("def archivedCert : Certificate := {}", cert.lean());
    println!("def missingCert : Certificate := {}", missing.lean());
    println!("def duplicateCert : Certificate := {}", duplicate.lean());
    println!("#guard (replayFree .x archivedPrefix).isSome");
    println!("#guard decide (archivedRoot.result = .ongoing)");
    println!("#guard archivedRoot.toMove.code == 1");
    println!("#guard (freeLegalMoves archivedRoot.board).length == 177");
    println!("#guard verify (freeGame .x) 5 archivedRoot archivedCert");
    println!("#guard !(verify (freeGame .x) 4 archivedRoot archivedCert)");
    println!("#guard !(verify (freeGame .x) 5 archivedRoot missingCert)");
    println!("#guard !(verify (freeGame .x) 5 archivedRoot duplicateCert)");
    println!(
        "#guard !(verify (freeGame .x) 5 archivedRoot (.choose {} .terminal))",
        moves[0]
    );
    println!("#guard !(verify (freeGame .x) 5 archivedRoot .terminal)");
    println!("#guard decide (classify (freeGame .x) 5 archivedRoot none = .unknown)");
    println!(
        "#guard decide ((replayFree .x {:?}).map (fun s => s.result) = some .win)",
        moves
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_is_replayed_and_all_defenses_are_covered() {
        fixture();
    }

    #[test]
    fn shorter_horizon_rejected() {
        let (_, board, cert) = fixture();
        assert!(!verify(&board, 1, None, 4, &cert));
    }

    #[test]
    fn missing_and_duplicate_defenses_rejected() {
        let (_, board, mut cert) = fixture();
        let replies = cert.first_replies_mut();
        replies[1] = replies[0].clone();
        assert!(!verify(&board, 1, None, 5, &cert));
        cert.first_replies_mut().pop().expect("defense");
        assert!(!verify(&board, 1, None, 5, &cert));
    }

    #[test]
    fn illegal_attack_and_false_terminal_rejected() {
        let (moves, board, _) = fixture();
        let occupied = Certificate::Choose(moves[0], Box::new(Certificate::Terminal));
        assert!(!verify(&board, 1, None, 5, &occupied));
        assert!(!verify(&board, 1, None, 5, &Certificate::Terminal));
    }

    #[test]
    fn counterwin_is_not_attacker_win() {
        let board = [0; N * N];
        assert!(!verify(&board, 1, Some(false), 5, &Certificate::Terminal));
    }
}
