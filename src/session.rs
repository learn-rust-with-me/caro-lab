//! Recoverable two-slot checkpoints; human and observed bot matches are persisted.
use crate::{
    engine::{self, Board, Rule, N},
    Game,
};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub match_id: String,
    pub moves: Vec<usize>,
    pub level: u8,
    pub pvp: bool,
    pub human_first: bool,
    pub rule: String,
    pub no_center: bool,
    pub limit: u64,
    pub remaining: [u64; 2],
    pub swap: bool,
    pub phase: u8,
    pub first_color: u8,
    #[serde(default)]
    pub watch: bool,
    #[serde(default)]
    pub watch_results: [u64; 3],
    #[serde(default)]
    pub plan: Option<serde_json::Value>,
}
#[derive(Serialize, Deserialize)]
struct Envelope {
    version: u32,
    generation: u64,
    session: Option<Session>,
}
fn dir() -> PathBuf {
    crate::batch_checkpoint::root().join("session")
}
impl Session {
    pub fn capture(g: &Game) -> Option<Self> {
        if g.done || g.headless || g.history.is_empty() {
            return None;
        }
        Some(Self {
            match_id: g.match_id.clone(),
            moves: g.history.clone(),
            level: g.level,
            pvp: g.pvp,
            human_first: g.human_first,
            rule: g.rule_name().into(),
            no_center: g.no_center,
            limit: g.limit,
            remaining: g.remaining,
            swap: g.swap,
            phase: g.phase,
            first_color: g.first_color,
            watch: g.self_play,
            watch_results: if g.self_play { g.watch_results } else { [0; 3] },
            plan: if g.self_play {
                g.plan.as_ref().map(|p| p.metadata())
            } else {
                None
            },
        })
    }
    fn validate(&self) -> Option<(Board, Rule)> {
        let r = caro_core::parse_rule(&self.rule)?;
        if self.match_id.is_empty()
            || !(1..=3).contains(&self.level)
            || !(1..=2).contains(&self.first_color)
            || ![0, 300000, 600000].contains(&self.limit)
            || self
                .remaining
                .iter()
                .any(|&v| v > self.limit || (self.limit > 0 && v == 0))
            || self.moves.is_empty()
            || self.moves.len() >= N * N
        {
            return None;
        }
        if self.watch
            && (self.pvp
                || self.swap
                || self.limit != 0
                || self.level != 3
                || self.watch_plan().is_none())
        {
            return None;
        }
        let n = self.moves.len();
        if self.swap {
            if r != Rule::Exact || self.no_center || !caro_core::swap2::valid_phase(self.phase, n) {
                return None;
            }
        } else if self.phase != 0 || self.first_color != 1 {
            return None;
        }
        let mut b = [0; N * N];
        for (i, &p) in self.moves.iter().enumerate() {
            let s = (i % 2 + 1) as u8;
            if !engine::legal_for(&b, p, s, r, self.no_center) {
                return None;
            }
            b[p] = s;
            if engine::win(&b, p, s, r) {
                return None;
            }
        }
        Some((b, r))
    }
    fn watch_plan(&self) -> Option<crate::diversity::Plan> {
        let v = self.plan.as_ref()?;
        crate::diversity::Plan::from_metadata(v)
    }
    pub fn restore(self, g: &mut Game) -> bool {
        let Some((b, r)) = self.validate() else {
            return false;
        };
        if crate::storage::history_contains(&crate::history_dir(), &self.match_id).unwrap_or(true) {
            return false;
        }
        g.plan = if self.watch { self.watch_plan() } else { None };
        g.self_play = self.watch;
        g.paused = self.watch;
        g.watch_auto = false;
        g.watch_results = self.watch_results;
        g.b = b;
        g.rule = r;
        g.match_id = self.match_id;
        g.history = self.moves;
        g.level = self.level;
        g.pvp = self.pvp;
        g.human_first = self.human_first;
        g.no_center = self.no_center;
        g.limit = self.limit;
        g.remaining = self.remaining;
        g.swap = self.swap;
        g.phase = self.phase;
        g.first_color = self.first_color;
        g.last_tick = std::time::Instant::now();
        true
    }
}
impl caro_storage::snapshot_writer::SnapshotSession for Session {
    fn same_structure(&self, other: &Self) -> bool {
        let mut a = self.clone();
        a.remaining = other.remaining;
        &a == other
    }
}

const MAX_SESSION_BYTES: usize = 1024 * 1024;

fn read_slot(p: &Path) -> Option<Envelope> {
    let bytes = caro_storage::read_bounded_file(p, MAX_SESSION_BYTES).ok()?;
    let e: Envelope = serde_json::from_slice(&bytes).ok()?;
    if e.version != 1 || e.session.as_ref().is_some_and(|s| s.validate().is_none()) {
        return None;
    }
    Some(e)
}
fn latest(d: &Path) -> Option<Envelope> {
    ["slot0.json", "slot1.json"]
        .iter()
        .filter_map(|n| read_slot(&d.join(n)))
        .max_by_key(|e| e.generation)
}
pub fn load() -> Option<Session> {
    latest(&dir())?.session
}
fn write_at(d: &Path, s: Option<Session>) -> io::Result<()> {
    std::fs::create_dir_all(d)?;
    let generation = latest(d).map_or(1, |e| e.generation.saturating_add(1));
    let dest = d.join(format!("slot{}.json", generation % 2));
    let tmp = d.join(format!("{}.tmp", crate::selfplay::id()));
    let bytes = serde_json::to_vec(&Envelope {
        version: 1,
        generation,
        session: s,
    })
    .map_err(io::Error::other)?;
    if bytes.len() > MAX_SESSION_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Oversized session checkpoint",
        ));
    }
    let result = (|| {
        let mut f = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        drop(f);
        if dest.exists() {
            std::fs::remove_file(&dest)?;
        }
        std::fs::rename(&tmp, &dest)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}
pub fn save(s: Option<Session>) -> io::Result<()> {
    write_at(&dir(), s)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Session {
        Session {
            match_id: "test".into(),
            moves: vec![112, 113],
            level: 3,
            pvp: false,
            human_first: true,
            rule: "Free".into(),
            no_center: false,
            limit: 0,
            remaining: [0; 2],
            swap: false,
            phase: 0,
            first_color: 1,
            watch: false,
            watch_results: [0; 3],
            plan: None,
        }
    }
    #[test]
    fn rejects_duplicate_and_out_of_range() {
        let mut s = sample();
        s.moves.push(112);
        assert!(s.validate().is_none());
        s.moves[2] = 225;
        assert!(s.validate().is_none());
    }
    #[test]
    fn oversized_newer_slot_falls_back_without_modifying_it() {
        let d = std::env::temp_dir().join(crate::selfplay::id());
        let s = sample();
        write_at(&d, Some(s.clone())).unwrap();
        write_at(&d, None).unwrap();
        let bad = d.join("slot0.json");
        let bytes = vec![b' '; MAX_SESSION_BYTES + 1];
        std::fs::write(&bad, &bytes).unwrap();
        assert_eq!(latest(&d).unwrap().session, Some(s));
        assert_eq!(std::fs::read(bad).unwrap(), bytes);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn round_trip_and_corruption() {
        let d = std::env::temp_dir().join(crate::selfplay::id());
        let s = sample();
        write_at(&d, Some(s.clone())).unwrap();
        assert_eq!(latest(&d).unwrap().session, Some(s.clone()));
        write_at(&d, None).unwrap();
        assert!(latest(&d).unwrap().session.is_none());
        std::fs::write(d.join("slot0.json"), b"broken").unwrap();
        assert_eq!(latest(&d).unwrap().session, Some(s));
        std::fs::remove_dir_all(d).unwrap();
    }
}
#[cfg(test)]
mod watch_checkpoint_tests {
    use super::*;
    #[test]
    fn plan_round_trip_and_legacy_defaults() {
        let mut g = Game::default();
        g.prepare_watch();
        let p = g.plan.as_ref().unwrap().opening[0];
        g.b[p] = 1;
        g.history.push(p);
        let s = Session::capture(&g).unwrap();
        assert!(s.watch);
        assert!(s.validate().is_some());
        assert_eq!(
            s.watch_plan().unwrap().metadata(),
            g.plan.as_ref().unwrap().metadata()
        );
        let mut v = serde_json::to_value(s).unwrap();
        for k in ["watch", "watch_results", "plan"] {
            v.as_object_mut().unwrap().remove(k);
        }
        let legacy: Session = serde_json::from_value(v).unwrap();
        assert!(!legacy.watch);
        assert!(legacy.plan.is_none());
    }
}
