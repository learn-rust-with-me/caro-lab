//! Self-play dashboard. Uses existing messages and actual batch progress.
use super::{Game, Msg};
use crate::engine::Rule;
use crate::ui::{active_panel, control, icons::Icon, muted, panel};
use iced::{
    widget::{column, row, scrollable, text},
    Alignment, Color, Element, Length,
};
impl Game {
    pub(super) fn selfplay_arena(&self, compact: bool) -> Element<'_, Msg> {
        let running = self.batch_running;
        let ready = self.self_play
            && self.headless
            && !running
            && !self.history_loading
            && !self.review_pending
            && !crate::batch_checkpoint::pending();
        let watched = self.self_play && !self.headless && !self.done;
        let workers =
            iced::widget::Row::with_children((1..=caro_selfplay::worker_limit()).map(|n| {
                Element::from(
                    control(n.to_string(), self.workers == n)
                        .on_press_maybe((!running).then_some(Msg::Workers(n))),
                )
            }))
            .spacing(8);
        let learning = panel(
            column![
                row![Icon::Robot.view(), text("Adaptive Expert Bot").size(18)]
                    .spacing(8)
                    .align_y(Alignment::Center),
                text(self.learning_state.summary()),
                text(self.learning_state.last.map_or_else(
                    || "Chưa có kết quả kiểm định.".to_owned(),
                    |trial| {
                        let score = |t: caro_selfplay::learning::Tally| {
                            format!("{:.1}% / {} ván", 50.0 * f64::from(t.points_twice()) / f64::from(t.games()), t.games())
                        };
                        format!(
                            "Sàng lọc: {} | Holdout: {}",
                            score(trial.screen),
                            trial.holdout.map(score).unwrap_or_else(|| "Không đạt vòng 1".into())
                        )
                    }
                )).size(13),
                control(
                    if self.auto_learning {
                        "Tự học sau batch: BẬT"
                    } else {
                        "Tự học sau batch: TẮT"
                    },
                    self.auto_learning,
                )
                .on_press_maybe((!running).then_some(Msg::LearningToggle)),
                control("Huấn luyện Champion", true)
                    .on_press_maybe((ready && self.done && !self.busy).then_some(Msg::LearningStart)),
                muted("Chỉ áp dụng cho Rất khó, không Swap2; 8 ván sàng lọc + 16 ván kiểm định nếu đạt.")
            ]
            .spacing(10)
        )
        .width(Length::Fill);
        let controls = column![
            learning,
            panel(
                column![
                    text("Chế độ thi đấu").size(18),
                    row![
                        control("Bot × Bot: quan sát", self.self_play && !self.headless)
                            .on_press_maybe(
                                (!running && !self.busy).then_some(Msg::SelfPlay(true))
                            ),
                        control("Không quan sát", self.self_play && self.headless).on_press_maybe(
                            (!running && !self.busy).then_some(Msg::SelfPlay(false))
                        )
                    ]
                    .spacing(8)
                ]
                .spacing(12)
            )
            .width(Length::Fill),
            panel(
                column![
                    text("Số ván thi đấu").size(18),
                    row![
                        control("1 ván", self.batch_count == 1)
                            .on_press_maybe((!running).then_some(Msg::BatchCount(1))),
                        control("10 ván", self.batch_count == 10)
                            .on_press_maybe((!running).then_some(Msg::BatchCount(10))),
                        control("100 ván", self.batch_count == 100)
                            .on_press_maybe((!running).then_some(Msg::BatchCount(100)))
                    ]
                    .spacing(8)
                ]
                .spacing(12)
            )
            .width(Length::Fill),
            panel(
                column![
                    text("Điều khiển").size(18),
                    row![
                        control("Bắt đầu", true).on_press_maybe(
                            if watched && self.paused && !self.busy {
                                Some(Msg::WatchStart)
                            } else {
                                ready.then_some(Msg::Batch(self.batch_count))
                            }
                        ),
                        control(
                            if self.paused {
                                "Tiếp tục"
                            } else {
                                "Tạm dừng"
                            },
                            false
                        )
                        .on_press_maybe((watched && !running).then_some(Msg::PauseSelf)),
                        control("Dừng", false)
                            .on_press_maybe((running || watched).then_some(Msg::StopSelf))
                    ]
                    .spacing(8),
                    control("Khôi phục Self-play", false).on_press_maybe(
                        (!running
                            && !self.history_loading
                            && !self.review_pending
                            && crate::batch_checkpoint::pending())
                        .then_some(Msg::ResumeBatch)
                    )
                ]
                .spacing(10)
            )
            .width(Length::Fill),
            panel(
                column![
                    row![Icon::Cpu.view(), text("CPU workers").size(18)]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    workers,
                    muted("Cấu hình RAM 8 GB · tối đa 2 worker"),
                    row![Icon::Layers.view(), text("Luật Self-play").size(18)]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    row![
                        control("Tự do", self.rule == Rule::Free)
                            .on_press_maybe((!running).then_some(Msg::Rule(Rule::Free))),
                        control("Chặn hai đầu", self.rule == Rule::Blocked)
                            .on_press_maybe((!running).then_some(Msg::Rule(Rule::Blocked))),
                        control("Renju beta", self.rule == Rule::Renju)
                            .on_press_maybe((!running).then_some(Msg::Rule(Rule::Renju)))
                    ]
                    .spacing(6),
                    control(
                        if self.no_center {
                            "Cấm trung tâm: bật"
                        } else {
                            "Cấm trung tâm: tắt"
                        },
                        self.no_center
                    )
                    .on_press_maybe((!running).then_some(Msg::Center))
                ]
                .spacing(10)
            )
            .width(Length::Fill)
        ]
        .spacing(12)
        .width(Length::Fill);
        let status = if self.learning_running {
            "Đang kiểm định Champion"
        } else if running {
            "Đang chạy Self-play"
        } else if watched {
            "Đang ở chế độ quan sát"
        } else {
            "Sẵn sàng / đã dừng"
        };
        let results = self.progress.results();
        let count_card = |label: &'static str, count: u32, color: Color| {
            panel(column![text(count.to_string()).size(30).color(color), muted(label)].spacing(5))
                .width(Length::Fill)
        };
        let mut events = column![].spacing(6);
        if results.recent.is_empty() {
            events = events.push(muted("Chưa có kết quả batch."));
        }
        for &(index, winner) in results.recent.iter().rev() {
            events = events.push(
                text(format!(
                    "Ván {index:03} · {}",
                    match winner {
                        1 => "X thắng",
                        2 => "O thắng",
                        _ => "Hòa / không có nước hợp lệ",
                    }
                ))
                .size(13),
            );
        }
        let training_progress: Element<'_, Msg> = if self.learning_running {
            column![
                text(format!(
                    "{} / tối đa {} ván kiểm định",
                    self.learning_progress.completed(),
                    caro_selfplay::learning::MAX_GAMES
                )),
                iced::widget::progress_bar(
                    0.0..=caro_selfplay::learning::MAX_GAMES as f32,
                    self.learning_progress.completed() as f32,
                ),
                muted("Dừng để hủy ứng viên chưa hoàn tất; Champion trước đó vẫn được giữ.")
            ]
            .spacing(8)
            .into()
        } else {
            self.progress.view()
        };
        let progress = column![
            panel(
                column![
                    row![Icon::Activity.view(), text("Tiến trình").size(20)]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    text(status),
                    training_progress
                ]
                .spacing(12)
            )
            .width(Length::Fill),
            panel(
                column![
                    text("Kết quả batch đã ghi").size(18),
                    row![
                        count_card("X thắng", results.counts[1], Color::from_rgb8(45, 170, 150)),
                        count_card("O thắng", results.counts[2], Color::from_rgb8(225, 75, 108)),
                        count_card(
                            "Hòa / khác",
                            results.counts[0],
                            Color::from_rgb8(130, 145, 160)
                        )
                    ]
                    .spacing(6)
                ]
                .spacing(10)
            )
            .width(Length::Fill),
            panel(
                column![
                    text("Nhật ký phiên · 12 kết quả gần nhất").size(18),
                    scrollable(events).height(150),
                    text(if self.notice.is_empty() {
                        "Chưa có thông báo."
                    } else {
                        &self.notice
                    })
                    .size(14),
                    control("Xóa thông báo", false).on_press_maybe(
                        (!running && !self.notice.is_empty()).then_some(Msg::DismissNotice)
                    )
                ]
                .spacing(8)
            )
            .width(Length::Fill)
        ]
        .spacing(12)
        .width(Length::Fill);
        let body: Element<'_, Msg> = if compact {
            column![controls, progress].spacing(12).into()
        } else {
            row![controls, progress].spacing(14).into()
        };
        scrollable(column![active_panel(column![row![Icon::Robot.view(),text("Expert × Expert").size(28)].spacing(10).align_y(Alignment::Center),muted("Opening Book · Evaluation Profiles · Paired Matches")].spacing(8),true).width(Length::Fill),body,panel(muted("Dữ liệu lưu tại data/selfplay theo ngày. Chọn Không quan sát, số ván rồi Bắt đầu; quan sát mở bàn cờ rồi chọn Bắt đầu.")).width(Length::Fill)].spacing(14)).height(Length::Fill).width(Length::Fill).into()
    }
}
