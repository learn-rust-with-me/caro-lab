//! Emit deterministic executable Lean checks from the public Rust rules API.
//! No Lean or Rust implementation is generated from the other.
use caro_core::{legal, win, Board, Rule, N};

fn sparse(board: &Board) -> String {
    board
        .iter()
        .enumerate()
        .filter(|(_, v)| **v != 0)
        .map(|(p, v)| format!("({p}, {v})"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn emit_win(board: &Board, p: usize, side: u8, rule: Rule) {
    let color = if side == 1 { ".x" } else { ".o" };
    let name = match rule {
        Rule::Free => ".free",
        Rule::Blocked => ".blocked",
        Rule::Exact => ".exact",
        Rule::Renju => ".renju",
    };
    let expected = win(board, p, side, rule);
    println!(
        "#guard winsAt (boardOf [{}]) {p} {color} {name} == {expected}",
        sparse(board)
    );
}

fn main() {
    assert_eq!(N, 15);
    println!("import CaroVerify\nopen CaroVerify");
    let rules = [Rule::Free, Rule::Blocked, Rule::Exact, Rule::Renju];
    // Each direction is a maximal length-15 line of the board.
    for (x0, y0, dx, dy) in [(0, 7, 1, 0), (7, 0, 0, 1), (0, 0, 1, 1), (0, 14, 1, -1)] {
        let pos = |k: i32| ((y0 + dy * k) * 15 + x0 + dx * k) as usize;
        for n in [1, 4, 5, 6, 15] {
            let mut starts = vec![0, (15 - n) / 2, 15 - n];
            starts.sort_unstable();
            starts.dedup();
            for start in starts {
                for left in [false, true] {
                    for right in [false, true] {
                        if (left && start == 0) || (right && start + n == 15) {
                            continue;
                        }
                        for side in [1u8, 2] {
                            let mut board: Board = [0; N * N];
                            for k in start..start + n {
                                board[pos(k)] = side;
                            }
                            if left {
                                board[pos(start - 1)] = 3 - side;
                            }
                            if right {
                                board[pos(start + n)] = 3 - side;
                            }
                            for rule in rules {
                                emit_win(&board, pos(start + n / 2), side, rule);
                            }
                        }
                    }
                }
            }
        }
    }
    let empty: Board = [0; N * N];
    let mut occupied = empty;
    occupied[112] = 1;
    for rule in rules {
        for side in [1u8, 2] {
            emit_win(&empty, 112, side, rule);
            emit_win(&occupied, 112, side, rule);
            emit_win(&occupied, N * N, side, rule);
        }
    }
    for board in [empty, occupied] {
        for p in [0, 112, 224, 225, 226] {
            for no_center in [false, true] {
                let expected = legal(&board, p, no_center);
                println!(
                    "#guard basicLegal (boardOf [{}]) {p} {no_center} == {expected}",
                    sparse(&board)
                );
            }
        }
    }
}
