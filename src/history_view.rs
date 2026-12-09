//! Bounded GUI history snapshots. JSONL remains authoritative.
use crate::storage::history_index::HistoryIndex;
use serde_json::Value;
use std::{collections::VecDeque, io};
pub const PAGE: usize = 50;
const CHART: usize = 64;
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Summary {
    pub total: u64,
    pub selfplay: u64,
    pub stats: [u64; 6],
    pub elo: f64,
    pub chart: VecDeque<(Value, f64)>,
}
impl Summary {
    fn add(&mut self, v: Value) {
        self.total += 1;
        let w = v["winner"].as_u64().unwrap_or(0);
        match v["mode"].as_str() {
            Some("BotvBot") => self.selfplay += 1,
            Some("PvP") => {
                self.stats[if w == 1 {
                    0
                } else if w == 2 {
                    1
                } else {
                    2
                }] += 1
            }
            Some("PvE") if v["colors_assigned"].as_bool() != Some(false) => {
                let human = if v["human_first"].as_bool().unwrap_or(true) {
                    1
                } else {
                    2
                };
                self.stats[if w == 0 {
                    5
                } else if w == human {
                    3
                } else {
                    4
                }] += 1;
                let bot = match v["level"].as_u64() {
                    Some(1) => 1000.,
                    Some(3) => 1800.,
                    _ => 1400.,
                };
                let actual = if w == 0 {
                    0.5
                } else if w == human {
                    1.
                } else {
                    0.
                };
                self.elo += 32. * (actual - 1. / (1. + 10_f64.powf((bot - self.elo) / 400.)));
                if self.chart.len() == CHART {
                    self.chart.pop_front();
                }
                self.chart.push_back((v, self.elo));
            }
            _ => {}
        }
    }
}
fn path() -> std::path::PathBuf {
    crate::batch_checkpoint::root().join("checkpoints/gui-history.sqlite")
}
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub summary: Summary,
    pub rows: Vec<(i64, Value)>,
}
pub fn snapshot() -> io::Result<Snapshot> {
    if caro_selfplay::resources::sample().is_some_and(|m| m.pressured()) {
        return Err(io::Error::new(
            io::ErrorKind::OutOfMemory,
            "Free RAM before refreshing history",
        ));
    }
    let summary = rebuild()?;
    let rows = page(None)?;
    Ok(Snapshot { summary, rows })
}
pub fn rebuild() -> io::Result<Summary> {
    let mut index = HistoryIndex::refresh_checked(&path(), &crate::history_dir(), || {
        if caro_selfplay::resources::sample().is_some_and(|m| m.pressured()) {
            Err(io::Error::new(
                io::ErrorKind::OutOfMemory,
                "History rebuild memory pressure",
            ))
        } else {
            Ok(())
        }
    })?;
    index.fold_cached(
        "gui-summary-v1",
        Summary {
            elo: 1200.,
            ..Summary::default()
        },
        |summary, v| {
            if summary.total % 256 == 0
                && caro_selfplay::resources::sample().is_some_and(|m| m.pressured())
            {
                return Err(io::Error::new(
                    io::ErrorKind::OutOfMemory,
                    "History summary memory pressure",
                ));
            }
            summary.add(v);
            Ok(())
        },
    )
}
pub fn page(before: Option<i64>) -> io::Result<Vec<(i64, Value)>> {
    HistoryIndex::open(&path())?.page(before, PAGE)
}
pub fn previous(after: i64) -> io::Result<Vec<(i64, Value)>> {
    HistoryIndex::open(&path())?.previous(after, PAGE)
}
pub fn duplicate(key: &str) -> io::Result<bool> {
    let mut found = false;
    crate::storage::visit_valid_indexed(
        &crate::history_dir(),
        |_| Ok(true),
        |v| {
            found |= v["canonical_key"].as_str() == Some(key);
            Ok(())
        },
    )?;
    Ok(found)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn summary_bounded() {
        let mut s = Summary {
            elo: 1200.,
            ..Summary::default()
        };
        for _ in 0..1000 {
            s.add(serde_json::json!({"mode":"PvE","winner":1,"human_first":true,"level":3}));
        }
        assert_eq!(s.total, 1000);
        assert_eq!(s.stats[3], 1000);
        assert_eq!(s.chart.len(), 64);
        assert!(s.elo > 1200.);
    }
}
