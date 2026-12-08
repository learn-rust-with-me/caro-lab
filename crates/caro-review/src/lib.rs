//! Bounded, deterministic review search. Scores are engine units, not probabilities.
use caro_engine::{self as engine, Board, Rule, N};
use serde_json::Value;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
const MATE: i64 = 50_000_000;
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ReviewMove {
    pub pos: usize,
    pub side: u8,
    pub best: usize,
    pub actual: i64,
    pub optimal: i64,
    pub depth: u8,
    pub pv: Vec<usize>,
    pub nodes: u64,
}
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Review {
    pub rows: Vec<Option<ReviewMove>>,
    pub warning: String,
}
// Exact entries only: no cutoff bound is reused as a PV or exact score.
// Include ply because mate scores depend on distance from the root.
type ReviewKey = (Board, u8, u8, u8);
struct Search<'a> {
    end: Instant,
    cancel: &'a AtomicBool,
    nodes: u64,
    r: Rule,
    nc: bool,
    table: std::collections::HashMap<ReviewKey, (i64, Vec<usize>)>,
}
impl Search<'_> {
    fn check(&self) -> Result<(), ()> {
        if self.cancel.load(Ordering::Relaxed) || Instant::now() >= self.end {
            Err(())
        } else {
            Ok(())
        }
    }
    fn moves(&self, b: &Board, s: u8, width: usize) -> Result<Vec<usize>, ()> {
        let mut all = vec![];
        let mut wins = vec![];
        let mut threats = vec![];
        for p in 0..N * N {
            self.check()?;
            if engine::legal_for(b, p, s, self.r, self.nc) {
                let mut c = *b;
                c[p] = s;
                if engine::win(&c, p, s, self.r) {
                    wins.push(p)
                }
                all.push((p, engine::review_score(b, p, s, self.r)));
            }
            if engine::legal_for(b, p, 3 - s, self.r, self.nc) {
                let mut c = *b;
                c[p] = 3 - s;
                if engine::win(&c, p, 3 - s, self.r) {
                    threats.push(p)
                }
            }
        }
        if !wins.is_empty() {
            return Ok(wins);
        }
        all.sort_unstable_by_key(|&(p, v)| (std::cmp::Reverse(v), p));
        let mut out: Vec<_> = all.iter().take(width).map(|&(p, _)| p).collect();
        for p in threats {
            if all.iter().any(|&(q, _)| q == p) && !out.contains(&p) {
                out.push(p)
            }
        }
        Ok(out)
    }
    fn leaf(&self, b: &Board, s: u8) -> Result<i64, ()> {
        let mut a = 0;
        let mut d = 0;
        for p in 0..N * N {
            self.check()?;
            if engine::legal_for(b, p, s, self.r, false) {
                a = a.max(engine::review_attack(b, p, s, self.r));
            }
            if engine::legal_for(b, p, 3 - s, self.r, false) {
                d = d.max(engine::review_attack(b, p, 3 - s, self.r));
            }
        }
        Ok((a - d).clamp(-MATE / 2, MATE / 2))
    }
    fn node(
        &mut self,
        b: &Board,
        s: u8,
        depth: u8,
        ply: u8,
        mut alpha: i64,
        beta: i64,
    ) -> Result<(i64, Vec<usize>), ()> {
        self.check()?;
        self.nodes += 1;
        if b.iter().all(|&x| x != 0) {
            return Ok((0, vec![]));
        }
        if depth == 0 {
            return Ok((self.leaf(b, s)?, vec![]));
        }
        let key = (*b, s, depth, ply);
        if let Some(entry) = self.table.get(&key) {
            return Ok(entry.clone());
        }
        let a0 = alpha;
        let ms = self.moves(b, s, 8)?;
        if ms.is_empty() {
            return Ok((0, vec![]));
        }
        let mut best = -MATE * 2;
        let mut pv = vec![];
        for p in ms {
            let (v, line) = self.branch(b, s, p, depth, ply, alpha, beta)?;
            if v > best {
                best = v;
                pv = line
            }
            alpha = alpha.max(v);
            if alpha >= beta {
                break;
            }
        }
        if best > a0 && best < beta && self.table.len() < 8192 {
            self.table.insert(key, (best, pv.clone()));
        }
        Ok((best, pv))
    }
    fn branch(
        &mut self,
        b: &Board,
        s: u8,
        p: usize,
        depth: u8,
        ply: u8,
        alpha: i64,
        beta: i64,
    ) -> Result<(i64, Vec<usize>), ()> {
        self.check()?;
        let mut c = *b;
        c[p] = s;
        if engine::win(&c, p, s, self.r) {
            return Ok((MATE - ply as i64, vec![p]));
        }
        let (v, line) = self.node(&c, 3 - s, depth - 1, ply + 1, -beta, -alpha)?;
        let mut pv = vec![p];
        pv.extend(line);
        Ok((-v, pv))
    }
}
fn position(
    b: &Board,
    s: u8,
    p: usize,
    r: Rule,
    nc: bool,
    cancel: &AtomicBool,
    budget: Duration,
) -> Option<ReviewMove> {
    let mut search = Search {
        end: Instant::now() + budget,
        cancel,
        nodes: 0,
        r,
        nc,
        table: Default::default(),
    };
    let mut candidates = search.moves(b, s, 12).ok()?;
    if !candidates.contains(&p) {
        candidates.push(p)
    }
    let mut result = None;
    for depth in 1..=5 {
        let run = (|| -> Result<ReviewMove, ()> {
            let mut optimal = -MATE * 2;
            let mut actual = 0;
            let mut best = p;
            let mut pv = vec![];
            for &q in &candidates {
                let (score, line) = search.branch(b, s, q, depth, 0, -MATE * 2, MATE * 2)?;
                if q == p {
                    actual = score
                }
                if score > optimal {
                    optimal = score;
                    best = q;
                    pv = line
                }
            }
            Ok(ReviewMove {
                pos: p,
                side: s,
                best,
                actual,
                optimal,
                depth,
                pv,
                nodes: search.nodes,
            })
        })();
        match run {
            Ok(row) => result = Some(row),
            Err(_) => break,
        }
    }
    result
}
pub fn run(v: &Value, cancel: &AtomicBool, budget_ms: u64) -> Review {
    let mut out = Review::default();
    let Some(r) = caro_core::parse_rule(v["rule"].as_str().unwrap_or("")) else {
        out.warning = "Unknown rule".into();
        return out;
    };
    let Some(moves) = v["moves"].as_array() else {
        out.warning = "Missing moves".into();
        return out;
    };
    let nc = v["no_center"].as_bool().unwrap_or(false);
    let mut b = [0; N * N];
    for (i, m) in moves.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            out.warning = "Cancelled".into();
            break;
        }
        let s = (i % 2 + 1) as u8;
        let Some(p) = m
            .as_u64()
            .and_then(|x| usize::try_from(x).ok())
            .filter(|&p| engine::legal_for(&b, p, s, r, nc))
        else {
            out.warning = format!("Invalid move {}", i + 1);
            break;
        };
        out.rows.push(position(
            &b,
            s,
            p,
            r,
            nc,
            cancel,
            Duration::from_millis(budget_ms),
        ));
        b[p] = s;
        if engine::win(&b, p, s, r) {
            if i + 1 < moves.len() {
                out.warning = "Moves after terminal position".into()
            }
            break;
        }
    }
    out
}
impl ReviewMove {
    pub fn loss(&self) -> i64 {
        self.optimal - self.actual
    }
    pub fn x_score(&self) -> i64 {
        if self.side == 1 {
            self.actual
        } else {
            -self.actual
        }
    }
    pub fn critical(&self) -> bool {
        self.loss() >= 20_000
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn winning_move() {
        let mut b = [0; N * N];
        for p in 0..4 {
            b[p] = 1
        }
        let m = position(
            &b,
            1,
            4,
            Rule::Free,
            false,
            &AtomicBool::new(false),
            Duration::from_secs(2),
        )
        .unwrap();
        assert_eq!(m.best, 4);
        assert_eq!(m.actual, MATE);
        assert_eq!(m.loss(), 0)
    }
    #[test]
    fn cancelled() {
        let r = run(
            &json!({"rule":"Free","moves":[0]}),
            &AtomicBool::new(true),
            100,
        );
        assert!(r.rows.is_empty())
    }
    #[test]
    fn invalid() {
        let r = run(
            &json!({"rule":"Free","moves":[0,0]}),
            &AtomicBool::new(false),
            10,
        );
        assert_eq!(r.rows.len(), 1);
        assert!(!r.warning.is_empty())
    }
}
#[cfg(test)]
mod table_tests {
    use super::*;
    #[test]
    fn exact_entry_reused() {
        let mut b = [0; N * N];
        b[112] = 1;
        let cancel = AtomicBool::new(false);
        let mut s = Search {
            end: Instant::now() + Duration::from_secs(10),
            cancel: &cancel,
            nodes: 0,
            r: Rule::Free,
            nc: false,
            table: Default::default(),
        };
        let first = s.node(&b, 2, 1, 0, -MATE * 2, MATE * 2).unwrap();
        assert_eq!(s.table.len(), 1);
        let n = s.nodes;
        assert_eq!(s.node(&b, 2, 1, 0, -MATE * 2, MATE * 2).unwrap(), first);
        assert_eq!(s.nodes, n + 1);
        cancel.store(true, Ordering::Relaxed);
        assert!(s.node(&b, 2, 1, 0, -MATE * 2, MATE * 2).is_err());
    }
}

// Cache files are disposable, but malformed entries must not reach UI indexing.
pub fn valid_cache(v: &Value, review: &Review) -> bool {
    let Some(moves) = v["moves"].as_array() else {
        return false;
    };
    if !review.warning.is_empty() || review.rows.len() != moves.len() {
        return false;
    }
    review.rows.iter().enumerate().all(|(i, row)| {
        row.as_ref().is_some_and(|m| {
            m.pos < N * N
                && moves[i].as_u64() == Some(m.pos as u64)
                && m.best < N * N
                && m.side == (i % 2 + 1) as u8
                && (1..=5).contains(&m.depth)
                && m.pv.first() == Some(&m.best)
                && m.pv.iter().all(|&p| p < N * N)
                && (-MATE..=MATE).contains(&m.actual)
                && (-MATE..=MATE).contains(&m.optimal)
                && m.actual <= m.optimal
        })
    })
}
