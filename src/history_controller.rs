//! GUI history catalog and refresh/pagination coordination.
//! Journal, SQLite projection and live game/replay state stay separate.
use super::{history_view, Game, Msg};
use iced::Task;
use serde_json::Value;

pub(super) struct HistoryController {
    page: usize,
    first: Option<i64>,
    last: Option<i64>,
    page_len: usize,
    dirty: bool,
    loading: bool,
    revision: u64,
    summary: history_view::Summary,
    records: Vec<Value>,
}

impl Default for HistoryController {
    fn default() -> Self {
        Self {
            page: 0,
            first: None,
            last: None,
            page_len: 0,
            dirty: true,
            loading: false,
            revision: 0,
            summary: history_view::Summary::default(),
            records: vec![],
        }
    }
}

impl HistoryController {
    pub(super) fn page(&self) -> usize {
        self.page
    }

    pub(super) fn page_len(&self) -> usize {
        self.page_len
    }

    pub(super) fn dirty(&self) -> bool {
        self.dirty
    }

    pub(super) fn loading(&self) -> bool {
        self.loading
    }

    pub(super) fn summary(&self) -> &history_view::Summary {
        &self.summary
    }

    pub(super) fn records(&self) -> &[Value] {
        &self.records
    }

    // Keep page records first, in the original reverse display order;
    // chart records follow at page_len + sample index.
    fn install_page(&mut self, rows: Vec<(i64, Value)>, target: usize) {
        self.first = rows.first().map(|r| r.0);
        self.last = rows.last().map(|r| r.0);
        self.page_len = rows.len();
        self.page = target;
        self.records = rows.into_iter().rev().map(|(_, v)| v).collect();
        self.records
            .extend(self.summary.chart.iter().map(|(v, _)| v.clone()));
    }
}

impl Game {
    fn install_history_page(&mut self, rows: Vec<(i64, Value)>, target: usize) {
        self.replay = None;
        self.catalog.install_page(rows, target);
    }
    pub(super) fn invalidate_history(&mut self) {
        self.catalog.dirty = true;
        self.catalog.revision = self.catalog.revision.wrapping_add(1);
    }
    pub(super) fn refresh_history(&mut self) -> Task<Msg> {
        if self.catalog.loading
            || self.tasks.batch_running()
            || self.persistence.has_pending_history()
        {
            return Task::none();
        }
        self.catalog.loading = true;
        let revision = self.catalog.revision;
        let ticket = self.tasks.history_ticket();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let _ticket = ticket;
                    history_view::snapshot()
                })
                .await
                .map_err(|e| format!("History worker: {e}"))?
                .map_err(|e| e.to_string())
            },
            move |result| Msg::HistoryReady(revision, result),
        )
    }
    pub(super) fn finish_history(
        &mut self,
        revision: u64,
        result: Result<history_view::Snapshot, String>,
    ) {
        self.catalog.loading = false;
        if revision != self.catalog.revision || self.persistence.has_pending_history() {
            self.catalog.dirty = true;
            return;
        }
        match result {
            Ok(snapshot) => {
                self.catalog.summary = snapshot.summary;
                self.install_history_page(snapshot.rows, 0);
                self.catalog.dirty = false;
            }
            Err(e) => {
                self.catalog.dirty = true;
                self.notice = format!("History catalog: {e}");
            }
        }
    }
    pub(super) fn change_history_page(&mut self, target: usize) -> std::io::Result<()> {
        if self.catalog.dirty || self.catalog.loading {
            return Ok(());
        }
        let rows = if target > self.catalog.page {
            history_view::page(self.catalog.last)?
        } else {
            history_view::previous(
                self.catalog
                    .first
                    .ok_or_else(|| std::io::Error::other("Missing page cursor"))?,
            )?
        };
        self.install_history_page(rows, target);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn stale_history_result_is_not_installed() {
        let mut game = Game {
            catalog: HistoryController {
                loading: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let revision = game.catalog.revision;
        game.invalidate_history();
        game.finish_history(
            revision,
            Ok(history_view::Snapshot {
                summary: history_view::Summary {
                    total: 42,
                    ..Default::default()
                },
                rows: vec![],
            }),
        );
        assert!(game.catalog.dirty);
        assert!(!game.catalog.loading);
        assert_eq!(game.catalog.summary.total, 0);
    }
    #[test]
    fn failed_refresh_preserves_previous_summary() {
        let mut game = Game::default();
        game.catalog.summary.total = 9;
        game.catalog.loading = true;
        game.finish_history(game.catalog.revision, Err("disk error".into()));
        assert_eq!(game.catalog.summary.total, 9);
        assert!(game.catalog.dirty);
        assert!(!game.catalog.loading);
    }
    #[test]
    fn current_refresh_installs_snapshot() {
        let mut game = Game {
            catalog: HistoryController {
                loading: true,
                ..Default::default()
            },
            ..Default::default()
        };
        game.finish_history(
            game.catalog.revision,
            Ok(history_view::Snapshot {
                summary: history_view::Summary {
                    total: 1,
                    ..Default::default()
                },
                rows: vec![(1, json!({"match_id":"sample"}))],
            }),
        );
        assert!(!game.catalog.dirty);
        assert!(!game.catalog.loading);
        assert_eq!(game.catalog.page_len, 1);
        assert_eq!(game.catalog.records[0]["match_id"], "sample");
    }

    #[test]
    fn page_and_chart_record_indices_are_preserved() {
        let mut catalog = HistoryController::default();
        catalog
            .summary
            .chart
            .push_back((json!({"match_id":"chart"}), 1200.));
        catalog.install_page(
            vec![
                (9, json!({"match_id":"newer"})),
                (8, json!({"match_id":"older"})),
            ],
            2,
        );
        assert_eq!(catalog.first, Some(9));
        assert_eq!(catalog.last, Some(8));
        assert_eq!(catalog.page(), 2);
        assert_eq!(catalog.page_len(), 2);
        assert_eq!(catalog.records()[0]["match_id"], "older");
        assert_eq!(catalog.records()[1]["match_id"], "newer");
        assert_eq!(catalog.records()[catalog.page_len()]["match_id"], "chart");
    }

    #[test]
    fn page_replacement_clears_replay_selection() {
        let mut game = Game {
            replay: Some((0, 1)),
            ..Default::default()
        };
        game.install_history_page(vec![(1, json!({"match_id":"next"}))], 1);
        assert!(game.replay.is_none());
        assert_eq!(game.catalog.page(), 1);
        assert_eq!(game.catalog.records()[0]["match_id"], "next");
    }

    #[test]
    fn pending_write_keeps_previous_catalog() {
        let mut game = Game {
            persistence:
                crate::persistence_controller::PersistenceController::with_pending_for_test(
                    json!({"match_id":"pending"}),
                ),
            ..Default::default()
        };
        game.catalog.summary.total = 9;
        game.catalog.loading = true;
        game.finish_history(
            game.catalog.revision,
            Ok(history_view::Snapshot {
                summary: history_view::Summary {
                    total: 42,
                    ..Default::default()
                },
                rows: vec![],
            }),
        );
        assert_eq!(game.catalog.summary().total, 9);
        assert!(game.catalog.dirty());
        assert!(!game.catalog.loading());
    }

    #[test]
    fn replay_steps_do_not_change_live_board_or_history() {
        let mut game = Game::default();
        game.install_history_page(vec![(1, json!({"moves":[112,113,127]}))], 0);
        let board = game.b;
        let history = game.history.clone();
        let _ = game.update_inner(Msg::Replay(0));
        assert_eq!(game.replay, Some((0, 3)));
        let _ = game.update_inner(Msg::Step(-1));
        assert_eq!(game.replay, Some((0, 2)));
        let _ = game.update_inner(Msg::Step(-99));
        assert_eq!(game.replay, Some((0, 0)));
        let _ = game.update_inner(Msg::Step(99));
        assert_eq!(game.replay, Some((0, 3)));
        let _ = game.update_inner(Msg::Live);
        assert!(game.replay.is_none());
        assert_eq!(game.b, board);
        assert_eq!(game.history, history);
    }

    #[test]
    fn dirty_or_loading_page_request_does_not_query_storage() {
        let mut game = Game::default();
        // No cursor exists: if the request were sent to previous(), it
        // would fail. Both guards must return without accessing storage.
        assert!(game.change_history_page(0).is_ok());
        game.catalog.dirty = false;
        game.catalog.loading = true;
        assert!(game.change_history_page(0).is_ok());
        assert_eq!(game.catalog.page(), 0);
        assert!(game.catalog.records().is_empty());
    }
}
