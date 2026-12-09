//! Read-only history playback, separate from the current game and review engine.
use super::{board_view, coord, mark, ui, Board, Game, Msg, N};
use caro_core::{legal_for, parse_rule, winning_line, Rule};
use iced::{
    widget::{column, container, pick_list, row, slider, text},
    Alignment, Element, Length, Size,
};
use serde_json::Value;

#[derive(Debug)]
pub(super) struct Replay {
    index: usize,
    moves: Vec<usize>,
    ply: usize,
    rule: Rule,
    invalid: bool,
}

impl Replay {
    pub(super) fn new(index: usize, record: &Value) -> Self {
        let parsed = record["rule"].as_str().and_then(parse_rule);
        let rule = parsed.unwrap_or(Rule::Free);
        let mut result = Self {
            index,
            moves: vec![],
            ply: 0,
            rule,
            invalid: parsed.is_none(),
        };
        let Some(moves) = record["moves"].as_array() else {
            result.invalid = true;
            return result;
        };
        if result.invalid {
            return result;
        }
        let nc = record["no_center"].as_bool().unwrap_or(false);
        let mut b = [0; N * N];
        for (i, v) in moves.iter().enumerate() {
            let side = (i % 2 + 1) as u8;
            let Some(p) = v.as_u64().and_then(|v| usize::try_from(v).ok()) else {
                result.invalid = true;
                break;
            };
            if !legal_for(&b, p, side, rule, nc) {
                result.invalid = true;
                break;
            }
            b[p] = side;
            result.moves.push(p);
            if !winning_line(&b, p, side, rule).is_empty() && i + 1 < moves.len() {
                result.invalid = true;
                break;
            }
        }
        result.ply = result.moves.len();
        result
    }

    pub(super) fn seek(&mut self, ply: usize) {
        self.ply = ply.min(self.moves.len());
    }

    fn board(&self) -> Board {
        let mut b = [0; N * N];
        for (i, &p) in self.moves.iter().take(self.ply).enumerate() {
            b[p] = (i % 2 + 1) as u8;
        }
        b
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MatchChoice {
    index: usize,
    label: String,
}

impl std::fmt::Display for MatchChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

pub(super) fn view(game: &Game, size: Size, nav_width: f32) -> Element<'_, Msg> {
    use ui::{control, muted, panel};
    let options: Vec<_> = game
        .records
        .iter()
        .take(game.history_len)
        .enumerate()
        .rev()
        .map(|(i, v)| {
            let number = game
                .history_summary
                .total
                .saturating_sub((game.history_page * 50 + game.history_len - 1 - i) as u64);
            MatchChoice {
                index: i,
                label: format!(
                    "#{} · {} · {}",
                    number,
                    v["date"].as_str().unwrap_or("?"),
                    v["mode"].as_str().unwrap_or("?")
                ),
            }
        })
        .collect();
    let selected = game
        .history_replay
        .as_ref()
        .and_then(|r| options.iter().find(|v| v.index == r.index))
        .cloned();
    let toolbar = row![
        control("Làm mới", false).on_press_maybe(
            (!game.history_loading && !game.review_pending).then_some(Msg::Page(2))
        ),
        control("Trang trước", false).on_press_maybe(
            (!game.history_loading && game.history_page > 0).then_some(Msg::HistoryPage(-1))
        ),
        muted(format!(
            "Trang {} / {}",
            game.history_page + 1,
            game.history_summary.total.saturating_sub(1) / 50 + 1
        )),
        control("Trang sau", false).on_press_maybe(
            (!game.history_loading
                && (((game.history_page + 1) * 50) as u64) < game.history_summary.total)
                .then_some(Msg::HistoryPage(1))
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    let status = if game.history_loading {
        "Đang tải lịch sử…"
    } else if game.history_dirty {
        "Có dữ liệu mới · chọn Làm mới"
    } else {
        "Lịch sử chỉ đọc · không thay đổi ván đang chơi"
    };
    let selector = pick_list(options, selected, |v: MatchChoice| {
        Msg::HistorySelect(v.index)
    })
    .width(Length::Fill);
    let mut content = column![toolbar, muted(status), selector].spacing(10);
    let Some(r) = game.history_replay.as_ref() else {
        return panel(content.push(text("Chưa có ván đấu để xem lại.").size(18)))
            .width(Length::Fill)
            .into();
    };
    let Some(record) = game.records.get(r.index) else {
        return panel(content.push(text("Ván đấu không còn trong trang hiện tại.")))
            .width(Length::Fill)
            .into();
    };
    let max = r.moves.len();
    let n = r.ply;
    let b = r.board();
    let last = n.checked_sub(1).and_then(|i| r.moves.get(i)).copied();
    let line = last
        .map(|p| winning_line(&b, p, b[p], r.rule))
        .unwrap_or_default();
    let stacked = size.width < 900.0;
    let side_width = 210.0;
    let reserve = if stacked { 0.0 } else { side_width };
    let cell = ((size.width - nav_width - reserve - 122.0) / N as f32)
        .min((size.height - 350.0) / N as f32)
        .clamp(12.0, 48.0);
    let board = board_view::replay_board(b, last, line, game.light, cell);
    let mut recent = column![text("Nước đi gần đây").size(17), muted("Quân · Tọa độ")].spacing(5);
    for (i, &position) in r.moves.iter().enumerate().take(n).skip(n.saturating_sub(8)) {
        recent = recent.push(
            control(
                format!(
                    "{:02}   {}   {}",
                    i + 1,
                    mark((i % 2 + 1) as u8),
                    coord(position)
                ),
                i + 1 == n,
            )
            .on_press(Msg::HistorySeek(i + 1))
            .width(Length::Fill),
        );
    }
    if n == 0 {
        recent = recent.push(muted("Vị trí bắt đầu"));
    }
    let result = match record["winner"].as_u64() {
        Some(1) => "X thắng",
        Some(2) => "O thắng",
        _ => "Hòa / chưa xác định",
    };
    let info = column![
        text(result).size(20),
        muted(record["rule"].as_str().unwrap_or("?")),
        muted(format!("Nước {n} / {max}")),
        recent,
    ]
    .spacing(8);
    let controls = row![
        control("|< Đầu", false).on_press_maybe((n > 0).then_some(Msg::HistorySeek(0))),
        control("< Trước", false)
            .on_press_maybe((n > 0).then_some(Msg::HistorySeek(n.saturating_sub(1)))),
        control("Sau >", false).on_press_maybe((n < max).then_some(Msg::HistorySeek(n + 1))),
        control("Cuối >|", false).on_press_maybe((n < max).then_some(Msg::HistorySeek(max))),
    ]
    .spacing(6);
    if r.invalid {
        content =
            content.push(text("Bản ghi lỗi hoặc thiếu luật: chỉ hiển thị phần hợp lệ.").size(14));
    }
    // Keep playback controls immediately below the board, independent of the
    // length of the recent-moves rail; stack the rail on narrower windows.
    let mut playback = column![container(board), controls].spacing(8);
    if max > 0 {
        playback = playback.push(
            slider(0..=max as u16, n as u16, |v| {
                Msg::HistorySeek(usize::from(v))
            })
            .width(Length::Fill),
        );
    }
    content = if stacked {
        content.push(playback).push(panel(info).width(Length::Fill))
    } else {
        content.push(row![playback, panel(info).width(side_width)].spacing(10))
    };
    panel(iced::widget::scrollable(content).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_to_end_and_seek_is_bounded() {
        let mut r = Replay::new(0, &json!({"rule":"Free","moves":[112,113,97]}));
        assert_eq!(r.ply, 3);
        assert_eq!(r.board()[97], 1);
        r.seek(1);
        assert_eq!(r.board()[113], 0);
        r.seek(0);
        assert_eq!(r.board(), [0; N * N]);
        r.seek(usize::MAX);
        assert_eq!(r.ply, 3);
    }

    #[test]
    fn rejects_duplicate_and_out_of_range() {
        for moves in [json!([112, 112, 97]), json!([112, 225, 97])] {
            let r = Replay::new(0, &json!({"rule":"Free","moves":moves}));
            assert!(r.invalid);
            assert_eq!(r.moves, vec![112]);
            assert_eq!(r.board()[112], 1);
        }
    }

    #[test]
    fn rejects_unknown_rule_and_forbidden_center() {
        let r = Replay::new(0, &json!({"rule":"unknown","moves":[112]}));
        assert!(r.invalid && r.moves.is_empty());
        let r = Replay::new(0, &json!({"rule":"Free","no_center":true,"moves":[112]}));
        assert!(r.invalid && r.moves.is_empty());
    }

    #[test]
    fn history_selection_and_seek_do_not_mutate_live_match() {
        let mut game = Game::default();
        game.b[110] = 1;
        game.history.push(110);
        game.epoch = 42;
        game.history_dirty = false;
        game.install_history_page(
            vec![
                (2, json!({"rule":"Free","moves":[112,113,97]})),
                (1, json!({"rule":"Exact","moves":[98,99]})),
            ],
            0,
        );
        let _ = game.update_inner(Msg::Page(2));
        let latest = game.history_replay.as_ref().unwrap();
        assert_eq!((latest.index, latest.ply), (1, 3));
        let _ = game.update_inner(Msg::HistorySeek(0));
        let _ = game.update_inner(Msg::HistorySelect(0));
        let older = game.history_replay.as_ref().unwrap();
        assert_eq!((older.index, older.ply), (0, 2));
        let _ = game.update_inner(Msg::HistorySeek(usize::MAX));
        assert_eq!(game.history_replay.as_ref().unwrap().ply, 2);
        assert_eq!(game.history, vec![110]);
        assert_eq!(game.b[110], 1);
        assert_eq!(game.epoch, 42);
        assert!(game.replay.is_none());
        game.install_history_page(vec![], 1);
        assert!(game.history_replay.is_none());
    }

    #[test]
    fn stops_after_win() {
        let r = Replay::new(
            0,
            &json!({"rule":"Free","moves":[0,15,1,16,2,17,3,18,4,19]}),
        );
        assert!(r.invalid);
        assert_eq!(r.ply, 9);
        assert_eq!(r.board()[19], 0);
    }
}
