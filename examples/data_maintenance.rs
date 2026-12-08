//! Standalone offline maintenance window. Close the main CARO LAB app first.
use iced::{
    widget::{button, column, row, scrollable, text, text_input},
    Element, Length, Task,
};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy)]
enum Action {
    Audit,
    Backup,
    Verify,
    Restore,
    Export,
}
#[derive(Debug, Clone)]
enum Message {
    Source(String),
    Destination(String),
    Run(Action),
    Finished(Result<String, String>),
}
struct Maintenance {
    source: String,
    destination: String,
    busy: bool,
    status: String,
}
impl Default for Maintenance {
    fn default() -> Self {
        let mut status = String::from(
            "Close CARO LAB first. Backup and export require a new destination. Restore never overwrites live data.",
        );
        let source = match caro_storage::runtime_paths::data_dir() {
            Ok(path) => path.display().to_string(),
            Err(e) => {
                status = format!("Enter a valid source directory: {e}");
                String::new()
            }
        };
        Self {
            source,
            destination: String::new(),
            busy: false,
            status,
        }
    }
}
fn execute(action: Action, source: PathBuf, dest: PathBuf) -> Result<String, String> {
    use caro_storage::{backup, dataset_audit, dataset_export};
    match action {
        Action::Audit => {
            let report = dataset_audit::audit(&source).map_err(|e| e.to_string())?;
            Ok(serde_json::to_string_pretty(&report.json()).map_err(|e| e.to_string())?)
        }
        Action::Backup => backup::create_backup(&source, &dest)
            .map(|s| {
                format!(
                    "Backup verified: {} files, {} bytes\n{}",
                    s.files,
                    s.bytes,
                    dest.display()
                )
            })
            .map_err(|e| e.to_string()),
        Action::Verify => backup::verify_backup(&source)
            .map(|s| format!("Verified: {} files, {} bytes", s.files, s.bytes))
            .map_err(|e| e.to_string()),
        Action::Restore => backup::restore_backup(&source, &dest)
            .map(|s| {
                format!(
                    "Restored {} files to new directory:\n{}\nNo live data was replaced.",
                    s.files,
                    dest.display()
                )
            })
            .map_err(|e| e.to_string()),
        Action::Export => dataset_export::export(&source, &dest)
            .map(|s| {
                format!(
                    "Exported {} matches and {} moves\n{}",
                    s.matches,
                    s.moves,
                    dest.display()
                )
            })
            .map_err(|e| e.to_string()),
    }
}
impl Maintenance {
    fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Finished(result) => {
                self.busy = false;
                self.status = result.unwrap_or_else(|e| {
                    format!("Operation failed: {e}\nDo not use incomplete output directories.")
                });
            }
            _ if self.busy => {}
            Message::Source(s) => self.source = s,
            Message::Destination(s) => self.destination = s,
            Message::Run(action) => {
                let needs_dest =
                    matches!(action, Action::Backup | Action::Restore | Action::Export);
                if self.source.trim().is_empty()
                    || (needs_dest && self.destination.trim().is_empty())
                {
                    self.status = "Enter source and, for copy/export, a new destination.".into();
                    return Task::none();
                }
                let src = PathBuf::from(&self.source);
                let dest = PathBuf::from(&self.destination);
                self.busy = true;
                self.status = format!(
                    "{action:?} in progress. Do not close this window or edit source files."
                );
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || execute(action, src, dest))
                            .await
                            .map_err(|e| e.to_string())?
                    },
                    Message::Finished,
                );
            }
        }
        Task::none()
    }
    fn view(&self) -> Element<'_, Message> {
        let enabled = !self.busy && !self.source.trim().is_empty();
        let copy = enabled && !self.destination.trim().is_empty();
        column![
            text("CARO LAB | Data Maintenance").size(28),
            text("Offline operations • close the main game before backup, audit or export."),
            text(
                "Source: data directory (Audit/Backup/Export) or backup envelope (Verify/Restore)"
            ),
            text_input("Source directory", &self.source).on_input(Message::Source),
            text("Destination: new directory only; existing directories are rejected."),
            text_input("New destination", &self.destination).on_input(Message::Destination),
            row![
                button("Audit dataset")
                    .on_press_maybe(enabled.then_some(Message::Run(Action::Audit))),
                button("Create backup")
                    .on_press_maybe(copy.then_some(Message::Run(Action::Backup))),
                button("Verify backup")
                    .on_press_maybe(enabled.then_some(Message::Run(Action::Verify)))
            ]
            .spacing(10),
            row![
                button("Restore to new directory")
                    .on_press_maybe(copy.then_some(Message::Run(Action::Restore))),
                button("Export self-play JSONL")
                    .on_press_maybe(copy.then_some(Message::Run(Action::Export)))
            ]
            .spacing(10),
            text(if self.busy {
                "Running..."
            } else {
                "Operation result"
            })
            .size(18),
            scrollable(text(&self.status)).height(Length::Fill)
        ]
        .spacing(12)
        .padding(24)
        .into()
    }
}
fn main() -> iced::Result {
    iced::application(
        "CARO LAB | Data Maintenance",
        Maintenance::update,
        Maintenance::view,
    )
    .window_size((860., 620.))
    .run()
}
