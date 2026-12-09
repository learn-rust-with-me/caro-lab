use crate::engine::Rule;
pub use caro_selfplay::id;
use serde_json::Value;
use std::sync::{atomic::AtomicBool, Arc};
pub fn append(kind: &str, v: &Value) -> std::io::Result<()> {
    let path = crate::batch_checkpoint::root()
        .join("selfplay")
        .join(chrono::Local::now().format("%Y-%m-%d").to_string());
    crate::storage::append_jsonl(&path.join(format!("{kind}.jsonl")), v)
}
pub fn batch(
    count: u32,
    r: Rule,
    nc: bool,
    cancel: Arc<AtomicBool>,
    progress: Arc<Progress>,
    resume: bool,
    workers: usize,
) -> (String, Option<(Rule, bool)>) {
    let root = crate::batch_checkpoint::root();
    let scope = if resume {
        caro_selfplay::pending_scope(&root)
    } else {
        Some((r, nc))
    };
    let result = caro_selfplay::run_batch_with_workers(
        &root,
        count,
        r,
        nc,
        &cancel,
        &progress.0,
        caro_selfplay::BatchOptions { resume, workers },
    );
    match result {
        Ok(true) => ("Self-play completed; journal archived.".into(), scope),
        Ok(false) => ("Self-play paused; checkpoint saved. Resume to continue.".into(), None),
        Err(e) => (format!("Self-play error: {e}. Journal retained for recovery."), None),
    }
}

pub fn learn(
    r: Rule,
    nc: bool,
    cancel: Arc<AtomicBool>,
    progress: Arc<caro_selfplay::learning::Progress>,
) -> String {
    match caro_selfplay::learning::run_cycle(
        &crate::batch_checkpoint::root(),
        r,
        nc,
        &cancel,
        &progress,
    ) {
        Ok(state) => state.summary(),
        Err(e) => format!("Huấn luyện kết thúc: {e}. Kiểm tra trạng thái Champion."),
    }
}
#[derive(Default)]
pub struct Progress(caro_selfplay::Progress, Option<std::time::Instant>, usize);
impl Progress {
    pub fn results(&self) -> caro_selfplay::Results {
        self.0.results()
    }
    pub fn new(total: u32, workers: usize) -> Self {
        Self(
            caro_selfplay::Progress::new(total),
            Some(std::time::Instant::now()),
            workers,
        )
    }
    pub fn view(&self) -> iced::Element<'_, crate::Msg> {
        use iced::widget::{column, progress_bar, text};
        let s = self.0.snapshot();
        let elapsed = self.1.map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0);
        let memory = caro_selfplay::resources::sample()
            .map(|m| {
                format!(
                    "RAM working set: {} MiB | System available: {} MiB",
                    m.rss / caro_selfplay::resources::MIB,
                    m.available / caro_selfplay::resources::MIB
                )
            })
            .unwrap_or_else(|| "RAM monitoring unavailable".into());
        let cpu = caro_selfplay::resources::cpu_sample()
            .map(|m| {
                format!(
                    "CPU app: {:.1}% | System: {:.1}%",
                    m.process_percent, m.system_percent
                )
            })
            .unwrap_or_else(|| "CPU: sampling / unavailable".into());
        column![
            text(memory),
            text(cpu),
            text(format!("{} / {} completed", s.completed, s.total)),
            progress_bar(0.0..=s.total.max(1) as f32, s.completed as f32),
            text(format!(
                "Match {} | Ply {} | Duplicates {} | Workers {}",
                s.current, s.ply, s.duplicates, self.2
            )),
            text(format!(
                "Elapsed {:.0}s | New games / min {:.1}",
                elapsed,
                if elapsed > 0.0 {
                    s.completed.saturating_sub(s.recovered) as f64 * 60.0 / elapsed
                } else {
                    0.0
                }
            ))
        ]
        .spacing(12)
        .into()
    }
}
