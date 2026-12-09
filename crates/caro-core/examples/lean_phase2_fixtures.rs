//! Phase 2 differential checks. Expected values call the existing public API.
use caro_core::{legal_for, swap2, Board, Rule, N};

fn transform(p: usize, t: usize) -> usize {
    let (x, y) = (p % N, p / N);
    let (mut x, y) = if t & 1 != 0 { (y, x) } else { (x, y) };
    if t & 2 != 0 {
        x = N - 1 - x;
    }
    let y = if t & 4 != 0 { N - 1 - y } else { y };
    y * N + x
}

fn emit_renju(xs: &[usize], os: &[usize], p: usize, side: u8, nc: bool) {
    let mut board: Board = [0; N * N];
    for &q in xs {
        board[q] = 1;
    }
    for &q in os {
        board[q] = 2;
    }
    let list = |v: &[usize]| {
        v.iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(",")
    };
    let expected = legal_for(&board, p, side, Rule::Renju, nc);
    println!(
        "#guard renjuLegal (blackBoard [{}] [{}]) {p} {side} {nc} == {expected}",
        list(xs),
        list(os)
    );
}

fn main() {
    assert_eq!(N, 15);
    println!("import CaroVerify\nopen CaroVerify");
    // Include genuine and false threats, crossing precedence, edge and recursive
    // extension candidates. Transform every pattern by the eight square symmetries.
    let cases: &[(&[usize], &[usize], usize)] = &[
        (&[108, 109, 110, 111, 37, 52, 67, 82, 97], &[], 112),
        (&[107, 108, 109, 110, 111], &[], 112),
        (&[109, 110, 111, 67, 82, 97], &[], 112),
        (&[111, 113, 97, 127], &[], 112),
        (&[109, 111, 113, 115], &[], 112),
        (&[109, 110, 111], &[], 112),
        (&[111, 113, 97, 127], &[109, 115], 112),
        (&[107, 109, 110, 111, 114, 67, 82, 97], &[], 112),
        (&[0, 1, 2, 3], &[], 4),
        (&[0, 1, 2, 3, 4], &[], 5),
        (
            &[111, 113, 97, 127, 95, 80, 65, 50, 35, 99, 84, 69, 54, 39],
            &[],
            112,
        ),
        (&[112], &[], 112),
        (&[], &[], 112),
    ];
    for &(xs, os, p) in cases {
        for t in 0..8 {
            let xs: Vec<_> = xs.iter().map(|&q| transform(q, t)).collect();
            let os: Vec<_> = os.iter().map(|&q| transform(q, t)).collect();
            for side in [0, 1, 2, 3, 255] {
                emit_renju(&xs, &os, transform(p, t), side, false);
            }
        }
    }
    for p in [0, 112, 224, 225, 226, usize::MAX] {
        for side in [0, 1, 2, 3, 255] {
            for nc in [false, true] {
                emit_renju(&[], &[], p, side, nc);
            }
        }
    }
    // Exhaust valid board ply counts, plus invalid upper boundaries; all u8 phases,
    // colors and actors are sampled at their valid and invalid representatives.
    for phase in [0, 1, 2, 3, 4, 5, 255] {
        for ply in 0..=226 {
            println!(
                "#guard Swap2.validPhase {phase} {ply} == {}",
                swap2::valid_phase(phase, ply)
            );
            println!(
                "#guard Swap2.afterPlacement {phase} {ply} == {}",
                swap2::after_placement(phase, ply)
            );
        }
        for color in [0, 1, 2, 3, 255] {
            let expected = swap2::choose_color(phase, color)
                .map_or_else(|| "none".to_owned(), |v| format!("some {v}"));
            println!("#guard Swap2.chooseColor {phase} {color} == ({expected})");
            for side in [0, 1, 2, 3, 255] {
                println!(
                    "#guard Swap2.actor {phase} {side} {color} == {}",
                    swap2::actor(phase, side, color)
                );
            }
        }
    }
}
