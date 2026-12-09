//! Small, recoverable UI preferences; independent of game-session state.
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Write},
    path::PathBuf,
};
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub light: bool,
    pub english: bool,
    pub heat: bool,
    pub settings_open: bool,
    pub chart_window: usize,
    pub workers: usize,
    pub watch_delay: u64,
    pub auto_learning: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            light: false,
            english: false,
            heat: false,
            settings_open: true,
            chart_window: 16,
            workers: caro_selfplay::workers(),
            watch_delay: 250,
            auto_learning: false,
        }
    }
}
fn dir() -> PathBuf {
    crate::batch_checkpoint::root().join("settings")
}
#[derive(Serialize, Deserialize)]
struct Envelope {
    version: u32,
    generation: u64,
    preferences: Preferences,
}
fn latest(d: &std::path::Path) -> Option<Envelope> {
    (0..2)
        .filter_map(|i| {
            let e: Envelope =
                serde_json::from_slice(&std::fs::read(d.join(format!("slot{i}.json"))).ok()?)
                    .ok()?;
            (e.version == 1
                && [16, 32, 64].contains(&e.preferences.chart_window)
                && (1..=8).contains(&e.preferences.workers)
                && [0, 250, 750].contains(&e.preferences.watch_delay))
            .then_some(e)
        })
        .max_by_key(|e| e.generation)
}
pub fn load() -> Preferences {
    latest(&dir()).map(|e| e.preferences).unwrap_or_default()
}
fn write_at(d: &std::path::Path, p: &Preferences) -> io::Result<()> {
    std::fs::create_dir_all(d)?;
    let generation = latest(d).map_or(1, |e| e.generation.saturating_add(1));
    let dest = d.join(format!("slot{}.json", generation % 2));
    let tmp = d.join(format!("{}.tmp", crate::selfplay::id()));
    let result = (|| {
        let mut f = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp)?;
        serde_json::to_writer(
            &mut f,
            &Envelope {
                version: 1,
                generation,
                preferences: p.clone(),
            },
        )
        .map_err(io::Error::other)?;
        f.flush()?;
        f.sync_all()?;
        drop(f);
        if dest.exists() {
            std::fs::remove_file(&dest)?;
        }
        std::fs::rename(&tmp, &dest)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}
pub fn save(p: &Preferences) -> io::Result<()> {
    write_at(&dir(), p)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recover_previous_preferences() {
        let d = std::env::temp_dir().join(crate::selfplay::id());
        let a = Preferences::default();
        write_at(&d, &a).unwrap();
        let b = Preferences {
            light: true,
            ..a.clone()
        };
        write_at(&d, &b).unwrap();
        assert_eq!(latest(&d).unwrap().preferences, b);
        std::fs::write(d.join("slot0.json"), b"broken").unwrap();
        assert_eq!(latest(&d).unwrap().preferences, a);
        std::fs::remove_dir_all(d).unwrap();
    }
}
