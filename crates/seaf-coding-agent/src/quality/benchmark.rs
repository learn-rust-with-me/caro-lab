//! Paired referee independent of the game engine. Only the Linux adapter
//! executes workers, in isolated containers. No signing or release authority.
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(any(target_os = "linux", test))]
use super::{check, replay, won, Game, Result, CELLS};
#[cfg(target_os = "linux")]
use super::{parse_suite, sha256, summarize_pairs, Binding, Pair};
#[cfg(any(target_os = "linux", test))]
use serde::Deserialize;
#[cfg(target_os = "linux")]
use serde::Serialize;
#[cfg(any(target_os = "linux", test))]
use serde_json::{json, Value};
#[cfg(any(target_os = "linux", test))]
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Player {
    Baseline,
    Candidate,
}

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Response {
    schema: String,
    #[serde(rename = "move")]
    position: u16,
}

#[cfg(any(target_os = "linux", test))]
fn decode_response(raw: &[u8]) -> Result<u16> {
    check(!raw.is_empty() && raw.len() <= 256, "worker_response_size")?;
    let r: Response = serde_json::from_slice(raw)?;
    check(
        r.schema == "seaf-caro-worker/1" && usize::from(r.position) < CELLS,
        "worker_response",
    )?;
    Ok(r.position)
}

// Same deterministic seed at a given ply in both games of a pair.
#[cfg(any(target_os = "linux", test))]
fn seed(suite_sha: &str, pair: usize, ply: usize) -> u64 {
    let h = ring::digest::digest(
        &ring::digest::SHA256,
        format!("seaf-paired-seed/1:{suite_sha}:{pair}:{ply}").as_bytes(),
    );
    u64::from_be_bytes(h.as_ref()[..8].try_into().expect("eight bytes"))
}

#[cfg(any(target_os = "linux", test))]
trait Worker {
    fn next(&mut self, player: Player, request: &[u8], deadline: Instant) -> Result<Vec<u8>>;
}

#[cfg(any(target_os = "linux", test))]
struct Referee<'a, W> {
    worker: &'a mut W,
    suite_sha: &'a str,
    deadline: Instant,
    requests: u64,
    max_requests: u64,
}
#[cfg(any(target_os = "linux", test))]
impl<W: Worker> Referee<'_, W> {
    fn game(&mut self, index: usize, opening: [u16; 4], candidate_side: u8) -> Result<Game> {
        let mut moves = opening.to_vec();
        let mut board = [0; CELLS];
        for (i, &p) in moves.iter().enumerate() {
            board[usize::from(p)] = (i % 2 + 1) as u8;
        }
        loop {
            check(
                self.requests < self.max_requests && Instant::now() < self.deadline,
                "benchmark_budget_exhausted",
            )?;
            let side = (moves.len() % 2 + 1) as u8;
            let player = if side == candidate_side {
                Player::Candidate
            } else {
                Player::Baseline
            };
            let req = serde_json::to_vec(&json!({"schema":"seaf-caro-worker/1","moves":moves,
                "seed":seed(self.suite_sha,index,moves.len())}))?;
            self.requests += 1;
            let p = decode_response(&self.worker.next(player, &req, self.deadline)?)?;
            check(Instant::now() < self.deadline, "benchmark_deadline")?;
            check(board[usize::from(p)] == 0, "worker_illegal_move")?;
            board[usize::from(p)] = side;
            moves.push(p);
            if won(&board, usize::from(p), side) || moves.len() == CELLS {
                break;
            }
        }
        let g = Game {
            candidate_side,
            moves,
        };
        replay(&g, opening, candidate_side)?;
        Ok(g)
    }
}
#[cfg(target_os = "linux")]
#[derive(Serialize)]
struct MatchEvidence {
    schema: &'static str,
    binding: Binding,
    suite_sha256: String,
    baseline_binary_sha256: String,
    candidate_binary_sha256: String,
    pairs: Vec<Pair>,
    match_summary: super::MatchSummary,
    worker_requests: u64,
    performance_measured: bool,
    regressions_executed: bool,
    signature_verified: bool,
    release_eligible: bool,
}

#[cfg(target_os = "linux")]
struct RunLimits {
    deadline: Instant,
    max_requests: u64,
}

#[cfg(target_os = "linux")]
fn run<W: Worker>(
    worker: &mut W,
    suite_raw: &[u8],
    suite_sha: &str,
    binding: &Binding,
    binary_hashes: [String; 2],
    limits: RunLimits,
    mut journal: impl FnMut(usize, &Pair) -> Result<()>,
) -> Result<Value> {
    let RunLimits {
        deadline,
        max_requests,
    } = limits;
    binding.validate()?;
    let suite = parse_suite(suite_raw, suite_sha)?;
    check(
        binary_hashes.iter().all(|h| super::hex(h, 64)) && binary_hashes[0] != binary_hashes[1],
        "worker_binary_hashes",
    )?;
    check(
        max_requests >= suite.openings.len() as u64 * 2 && max_requests <= 60_000,
        "benchmark_request_limit",
    )?;
    let mut referee = Referee {
        worker,
        suite_sha,
        deadline,
        requests: 0,
        max_requests,
    };
    let mut pairs = Vec::new();
    for (index, &opening) in suite.openings.iter().enumerate() {
        // Alternate which color assignment is executed first to reduce drift.
        let games = if index % 2 == 0 {
            [
                referee.game(index, opening, 1)?,
                referee.game(index, opening, 2)?,
            ]
        } else {
            let second = referee.game(index, opening, 2)?;
            [referee.game(index, opening, 1)?, second]
        };
        let pair = Pair { opening, games };
        journal(index, &pair)?;
        pairs.push(pair);
    }
    check(Instant::now() < deadline, "benchmark_deadline")?;
    let match_summary = summarize_pairs(&suite, &pairs)?;
    let [baseline_binary_sha256, candidate_binary_sha256] = binary_hashes;
    Ok(serde_json::to_value(MatchEvidence {
        schema: "seaf-caro-match-evidence/1",
        binding: binding.clone(),
        suite_sha256: sha256(suite_raw),
        baseline_binary_sha256,
        candidate_binary_sha256,
        pairs,
        match_summary,
        worker_requests: referee.requests,
        performance_measured: false,
        regressions_executed: false,
        signature_verified: false,
        release_eligible: false,
    })?)
}

#[cfg(test)]
mod tests {
    use super::super::Error;
    use super::*;
    use std::time::Duration;
    struct FirstFree {
        seeds: Vec<(usize, u64)>,
    }
    impl Worker for FirstFree {
        fn next(&mut self, _: Player, request: &[u8], _: Instant) -> Result<Vec<u8>> {
            let v: Value = serde_json::from_slice(request)?;
            let moves = v["moves"].as_array().unwrap();
            self.seeds.push((moves.len(), v["seed"].as_u64().unwrap()));
            let p = (0..CELLS).find(|&p| !moves.contains(&json!(p))).unwrap();
            Ok(serde_json::to_vec(
                &json!({"schema":"seaf-caro-worker/1","move":p}),
            )?)
        }
    }
    struct Illegal;
    impl Worker for Illegal {
        fn next(&mut self, _: Player, _: &[u8], _: Instant) -> Result<Vec<u8>> {
            Ok(br#"{"schema":"seaf-caro-worker/1","move":0}"#.to_vec())
        }
    }
    #[test]
    fn paired_identical_worker_has_no_advantage() {
        let mut worker = FirstFree { seeds: Vec::new() };
        let mut r = Referee {
            worker: &mut worker,
            suite_sha: "suite",
            deadline: Instant::now() + Duration::from_secs(10),
            requests: 0,
            max_requests: 1000,
        };
        let a = r.game(0, [0, 30, 1, 31], 1).unwrap();
        let b = r.game(0, [0, 30, 1, 31], 2).unwrap();
        assert_eq!(a.moves, b.moves);
        assert_eq!(
            replay(&a, [0, 30, 1, 31], 1).unwrap() + replay(&b, [0, 30, 1, 31], 2).unwrap(),
            2
        );
        assert!(worker.seeds.chunks(a.moves.len() - 4).count() == 2);
        let n = a.moves.len() - 4;
        assert_eq!(&worker.seeds[..n], &worker.seeds[n..]);
    }
    #[test]
    fn illegal_or_unbounded_response_fails() {
        let mut w = Illegal;
        let mut r = Referee {
            worker: &mut w,
            suite_sha: "suite",
            deadline: Instant::now() + Duration::from_secs(10),
            requests: 0,
            max_requests: 100,
        };
        assert!(matches!(
            r.game(0, [0, 30, 1, 31], 1),
            Err(Error::Invalid("worker_illegal_move"))
        ));
        assert!(decode_response(br#"{"schema":"seaf-caro-worker/1","move":1,"move":2}"#).is_err());
        assert!(decode_response(br#"{"schema":"seaf-caro-worker/1","move":225}"#).is_err());
        assert!(decode_response(&[b'x'; 257]).is_err());
        r.max_requests = 0;
        assert!(matches!(
            r.game(0, [0, 30, 1, 31], 1),
            Err(Error::Invalid("benchmark_budget_exhausted"))
        ));
    }
}
