//! Iced presentation; event routing and persistence remain in the application.
use super::{analysis, board_view, clock_text, coord, deep_review, mark, ui, Game, Msg};
use crate::engine::{Rule, N};
use iced::{
    widget::{button, column, container, row, scrollable, text},
    Alignment, Color, Element, Length,
};

impl Game {
    pub(super) fn view(&self) -> Element<'_, Msg> {
        if self.tasks.closing() {
            let work = self.tasks.work_snapshot();
            return container(
                column![
                    text("Đang đóng CARO LAB an toàn").size(28),
                    text(format!("Tác vụ chưa kết thúc: {}", work.total())),
                    text(work.describe()),
                    text(&self.notice),
                    text("Không tắt cưỡng chế ứng dụng khi đang lưu checkpoint.")
                ]
                .spacing(12),
            )
            .padding(24)
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
        }
        iced::widget::responsive(move |size| self.view_sized(size)).into()
    }
    fn view_sized(&self, size: iced::Size) -> Element<'_, Msg> {
        let compact = size.width < 1280.0;
        let nav_width = if compact { 116.0 } else { 148.0 };
        let side_width = if compact { 300.0 } else { 568.0 };
        let cell_size = ((size.width - nav_width - side_width - 184.0) / 15.0)
            .min((size.height - 352.0) / 15.0)
            .clamp(12.0, 55.0);
        use ui::icons::{action, Icon};
        use ui::{active_panel, control, muted, panel};
        let navigation = column![
            row![Icon::Logo.view(), text("CARO LAB").size(20)]
                .spacing(6)
                .align_y(Alignment::Center),
            muted("LAB / STUDIO"),
            action(
                Icon::Grid,
                "Thi đấu",
                "Phòng thi đấu",
                self.page == 0,
                Some(Msg::Page(0))
            ),
            action(
                Icon::Activity,
                "Self-play",
                "Bot tự thi đấu",
                self.page == 1,
                Some(Msg::Page(1))
            ),
            action(
                Icon::Clock,
                "Lịch sử",
                "Ván đã lưu",
                self.page == 2,
                Some(Msg::Page(2))
            ),
            action(
                Icon::Chart,
                "Phân tích",
                "Elo và chiến thuật",
                self.page == 3,
                Some(Msg::Page(3))
            ),
            iced::widget::vertical_space().height(Length::Fill),
            row![
                text("●").color(Color::from_rgb8(34, 197, 94)).size(13),
                muted("ENGINE V14 · OFFLINE")
            ]
            .spacing(5),
            muted("Rust + Iced")
        ]
        .spacing(10)
        .width(nav_width);
        let (mut b, mut moves) = (self.b, self.history.clone());
        if let Some((i, n)) = self.replay {
            b = [0; N * N];
            moves.clear();
            if let Some(a) = self.catalog.records()[i]["moves"].as_array() {
                for (j, v) in a.iter().take(n).enumerate() {
                    if let Some(p) = v.as_u64().map(|p| p as usize).filter(|&p| p < N * N) {
                        b[p] = (j % 2 + 1) as u8;
                        moves.push(p)
                    }
                }
            }
        }
        let board = board_view::view(self, b, moves.last().copied(), cell_size);
        let mut log = column![].spacing(3).width(Length::Fill);
        log = log.push(
            row![
                muted("#").width(42),
                muted("Quân").width(54),
                muted("Ô").width(Length::Fill)
            ]
            .spacing(4),
        );
        for (i, p) in moves.iter().enumerate().rev() {
            log = log.push(ui::log_row(
                row![
                    muted(format!("{:03}", i + 1)).width(42),
                    text(mark((i % 2 + 1) as u8))
                        .color(if i % 2 == 0 {
                            if self.light {
                                Color::from_rgb8(13, 116, 105)
                            } else {
                                Color::from_rgb8(45, 212, 191)
                            }
                        } else {
                            if self.light {
                                Color::from_rgb8(190, 24, 65)
                            } else {
                                Color::from_rgb8(251, 113, 133)
                            }
                        })
                        .width(54),
                    text(coord(*p)).size(14).width(Length::Fill)
                ]
                .spacing(4)
                .align_y(Alignment::Center),
                i + 1 == moves.len(),
            ));
        }

        let mut archive = column![].spacing(4);
        let history_page = self.catalog.page();
        if self.page == 2 {
            for (i, v) in self.catalog.records()[..self.catalog.page_len()]
                .iter()
                .enumerate()
                .rev()
            {
                archive = archive.push(
                    row![
                        button(
                            text(format!(
                                "{} #{} {} {}",
                                v["date"].as_str().unwrap_or("?"),
                                self.catalog.summary().total.saturating_sub(
                                    (history_page * 50 + self.catalog.page_len() - 1 - i) as u64
                                ),
                                v["mode"].as_str().unwrap_or("?"),
                                match v["winner"].as_u64() {
                                    Some(1) => "X thắng",
                                    Some(2) => "O thắng",
                                    _ => "Hòa",
                                }
                            ))
                            .size(12)
                        )
                        .on_press(Msg::Replay(i)),
                        control("Phân tích", false).on_press(Msg::Inspect(i)),
                        control("Deep review", false).on_press_maybe(
                            (!self.catalog.loading() && !self.tasks.review_pending())
                                .then_some(Msg::DeepInspect(i))
                        )
                    ]
                    .spacing(8),
                );
            }
        }
        let stats = self.catalog.summary().stats;
        let status = if self.self_play && !self.headless && self.watch_stopped {
            "Đã dừng Bot × Bot".into()
        } else if self.self_play && self.paused && self.history.is_empty() {
            "Sẵn sàng · Bot × Bot".into()
        } else if self.paused {
            "Đang tạm dừng".into()
        } else if let Some((i, n)) = self.replay {
            format!("Xem lại #{} · nước {}", i + 1, n)
        } else if self.done {
            if self.winner == 0 {
                "Hòa".into()
            } else {
                format!("{} thắng!", mark(self.winner))
            }
        } else if self.tasks.busy() {
            if !self.self_play && self.level == 3 {
                "Bot đang tìm kiếm sâu...".into()
            } else {
                "Bot đang tính...".into()
            }
        } else {
            format!("Lượt {}", mark(self.turn()))
        };
        let config = column![
            row![Icon::Gamepad.view(), muted("CHẾ ĐỘ THI ĐẤU").size(13)]
                .spacing(6)
                .align_y(Alignment::Center),
            row![
                control("Người – Người", self.pvp && !self.self_play)
                    .on_press_maybe((!self.tasks.busy()).then_some(Msg::Mode(true))),
                control("Người – Bot", !self.pvp && !self.self_play)
                    .on_press_maybe((!self.tasks.busy()).then_some(Msg::Mode(false)))
            ]
            .spacing(6),
            control("Bot × Bot · quan sát", self.self_play && !self.headless)
                .width(Length::Fill)
                .on_press_maybe((!self.tasks.busy()).then_some(Msg::SelfPlay(true))),
            if self.self_play {
                column![
                    muted("BOT X / BOT O · EXPERT LEVEL 3"),
                    muted(format!(
                        "Phiên quan sát: {} ván",
                        self.watch_results.iter().sum::<u64>()
                    )),
                    row![
                        text(format!("X: {}", self.watch_results[1])),
                        text(format!("O: {}", self.watch_results[2])),
                        text(format!("Hòa: {}", self.watch_results[0]))
                    ]
                    .spacing(10),
                    muted("TỐC ĐỘ QUAN SÁT"),
                    row![
                        control("Nhanh", self.watch_delay == 0).on_press(Msg::WatchSpeed(0)),
                        control("Vừa", self.watch_delay == 250).on_press(Msg::WatchSpeed(250)),
                        control("Chậm", self.watch_delay == 750).on_press(Msg::WatchSpeed(750))
                    ]
                    .spacing(4),
                    control(
                        if self.watch_auto {
                            "Tự chạy ván sau: bật"
                        } else {
                            "Tự chạy ván sau: tắt"
                        },
                        self.watch_auto
                    )
                    .on_press(Msg::WatchAuto),
                    control("Self-play không quan sát", false)
                        .on_press_maybe((!self.tasks.busy()).then_some(Msg::SelfPlay(false)))
                ]
                .spacing(6)
            } else {
                column![
                    row![Icon::User.view(), muted("QUÂN CỦA BẠN").size(13)]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    row![
                        control("X · Đi trước", self.human_first).on_press(Msg::First(true)),
                        control("O · Đi sau", !self.human_first).on_press(Msg::First(false))
                    ]
                    .spacing(6)
                ]
                .spacing(6)
            },
            row![Icon::Layers.view(), muted("LUẬT THI ĐẤU").size(13)]
                .spacing(6)
                .align_y(Alignment::Center),
            row![
                control("Tự do", self.rule == Rule::Free).on_press(Msg::Rule(Rule::Free)),
                control("Chặn hai đầu", self.rule == Rule::Blocked)
                    .on_press(Msg::Rule(Rule::Blocked))
            ]
            .spacing(6),
            row![
                control("Renju beta", self.rule == Rule::Renju).on_press(Msg::Rule(Rule::Renju)),
                control("Swap2", self.swap).on_press_maybe((!self.self_play).then_some(Msg::Swap))
            ]
            .spacing(6),
            control("Cấm trung tâm lượt đầu", self.no_center).on_press(Msg::Center),
            row![Icon::Cpu.view(), muted("ĐỘ KHÓ AI").size(13)]
                .spacing(6)
                .align_y(Alignment::Center),
            row![
                control("Cơ bản", self.level == 1)
                    .on_press_maybe((!self.self_play).then_some(Msg::Level(1))),
                control("Nâng cao", self.level == 2)
                    .on_press_maybe((!self.self_play).then_some(Msg::Level(2))),
                control("Rất khó", self.level == 3).on_press(Msg::Level(3))
            ]
            .spacing(4)
        ]
        .spacing(8);
        let replay_controls = row![
            control("Trước", false).on_press(Msg::Step(-1)),
            control("Sau", false).on_press(Msg::Step(1)),
            control("Live", self.replay.is_none()).on_press(Msg::Live)
        ]
        .spacing(5);
        let mut opening = row![].spacing(5);
        if self.choosing() && self.is_human_turn() {
            opening = opening
                .push(button("Chọn X").on_press(Msg::ColorPick(1)))
                .push(button("Chọn O").on_press(Msg::ColorPick(2)));
            if self.phase == 1 {
                opening = opening.push(button("Thêm O + X").on_press(Msg::AddPair));
            }
        }
        let samples = self
            .catalog
            .summary()
            .chart
            .iter()
            .enumerate()
            .skip(
                self.catalog
                    .summary()
                    .chart
                    .len()
                    .saturating_sub(self.chart_window),
            )
            .map(|(j, (v, value))| ui::chart::Sample {
                label: format!(
                    "{} | {}",
                    v["match_id"].as_str().unwrap_or("Legacy"),
                    v["date"].as_str().unwrap_or("?")
                ),
                value: *value,
                id: Some(self.catalog.page_len() + j),
            })
            .collect();
        let bars = ui::chart::line(samples, Msg::Inspect);

        let clocks = row![
            control("Không giờ", self.limit == 0).on_press(Msg::Time(0)),
            control("5 phút", self.limit == 300000)
                .on_press_maybe((!self.self_play).then_some(Msg::Time(300000))),
            control("10 phút", self.limit == 600000)
                .on_press_maybe((!self.self_play).then_some(Msg::Time(600000)))
        ]
        .spacing(6);
        let settings = if self.settings_open {
            column![
                row![Icon::Settings.view(), text("Thiết lập ván đấu").size(20)]
                    .spacing(8)
                    .align_y(Alignment::Center),
                control(
                    if self.settings_open {
                        "Ẩn thiết lập"
                    } else {
                        "Mở thiết lập"
                    },
                    false
                )
                .on_press(Msg::Settings),
                muted("Đổi thiết lập sẽ bắt đầu ván mới"),
                config,
                row![Icon::Clock.view(), muted("THỜI GIAN").size(13)]
                    .spacing(6)
                    .align_y(Alignment::Center),
                clocks,
                opening,
                control("Heatmap", self.heat)
                    .width(Length::Fill)
                    .on_press(Msg::Heat)
            ]
            .spacing(12)
        } else {
            column![control("Mở thiết lập", false).on_press(Msg::Settings)]
        };
        let actions = row![
            action(
                Icon::Plus,
                "Ván mới",
                "Ctrl+N",
                true,
                (!self.headless && (!self.self_play || !self.tasks.busy())).then_some(Msg::New)
            ),
            action(
                Icon::Undo,
                "Đi lại",
                "Ctrl+Z",
                false,
                (!self.self_play
                    && !self.swap
                    && self.limit == 0
                    && !self.done
                    && self.replay.is_none())
                .then_some(Msg::Undo)
            ),
            action(
                Icon::Bulb,
                "Gợi ý",
                "Gợi ý từ engine offline",
                false,
                (!self.self_play && !self.tasks.busy() && !self.done && self.replay.is_none())
                    .then_some(Msg::Hint)
            )
        ]
        .spacing(8)
        .width(Length::Fill);
        let players = row![
            active_panel(
                column![
                    row![
                        text("X").size(24).color(Color::from_rgb8(45, 212, 191)),
                        muted(if !self.done && self.turn() == 1 && self.replay.is_none() {
                            "ĐẾN LƯỢT"
                        } else {
                            "QUÂN X"
                        })
                    ]
                    .spacing(8),
                    text(if self.self_play || self.pvp || self.human() == 1 {
                        if self.self_play {
                            "Bot X · Expert"
                        } else {
                            "Người chơi X"
                        }
                    } else {
                        "Bot X"
                    })
                    .size(20)
                ],
                !self.done && self.turn() == 1 && self.replay.is_none()
            )
            .width(Length::Fill),
            active_panel(
                column![
                    row![
                        text("O").size(24).color(Color::from_rgb8(251, 113, 133)),
                        muted(if !self.done && self.turn() == 2 && self.replay.is_none() {
                            "ĐẾN LƯỢT"
                        } else {
                            "QUÂN O"
                        })
                    ]
                    .spacing(8),
                    text(if self.self_play {
                        "Bot O · Expert"
                    } else if self.pvp || self.human() == 2 {
                        "Người chơi O"
                    } else {
                        "Bot O"
                    })
                    .size(20)
                ],
                !self.done && self.turn() == 2 && self.replay.is_none()
            )
            .width(Length::Fill)
        ]
        .spacing(12);
        if moves.is_empty() {
            log = log
                .push(container(muted("Chưa có nước đi. Hãy đặt quân trên bàn cờ.")).padding(12));
        }
        let tracker = panel(
            column![
                row![Icon::Clock.view(), text("Nhật ký").size(18)]
                    .spacing(8)
                    .align_y(Alignment::Center),
                muted(format!("{} lượt", moves.len())),
                scrollable(container(log).padding([0, 2]))
                    .width(Length::Fill)
                    .height(Length::Fill),
                replay_controls
            ]
            .spacing(10),
        )
        .width(if compact { 272 } else { 276 })
        .height(if compact {
            Length::Fixed(430.0)
        } else {
            Length::Fill
        });
        let metrics = row![
            panel(
                column![
                    muted(if self.catalog.dirty() {
                        "ELO (chưa cập nhật)"
                    } else {
                        "ELO LUYỆN TẬP"
                    }),
                    text(format!(
                        "{:.0}",
                        if self.catalog.dirty() && self.catalog.summary().total == 0 {
                            1200.
                        } else {
                            self.catalog.summary().elo
                        }
                    ))
                    .size(32),
                    bars
                ]
                .spacing(8)
            )
            .width(Length::Fill),
            panel(
                column![
                    muted("VÁN ĐÃ LƯU"),
                    text(self.catalog.summary().total.to_string()).size(32),
                    muted(format!("Self-play: {}", self.catalog.summary().selfplay))
                ]
                .spacing(8)
            )
            .width(Length::Fill)
        ]
        .spacing(12);
        let heading = if self.english {
            match self.page {
                1 => "Self-play Arena",
                2 => "Match history",
                3 => "Analytics & coaching",
                _ => "Match arena",
            }
        } else {
            match self.page {
                1 => "Self-play Arena",
                2 => "Lịch sử thi đấu",
                3 => "Phân tích & huấn luyện",
                _ => "Phòng thi đấu",
            }
        };
        let content: Element<'_, Msg> = if self.confirm_new {
            iced_design_framework::feedback::confirm(
                "Bắt đầu ván mới?",
                "Ván hiện tại sẽ bị thay thế.",
                Msg::ConfirmNew,
                Msg::CancelNew,
            )
        } else {
            match if self.tasks.batch_running() {
                1
            } else {
                self.page
            } {
                1 => self.selfplay_arena(compact),
                2 => panel(
                    column![
                        text("Kho ván đấu").size(24),
                        muted(if self.catalog.loading() {
                            "Đang cập nhật lịch sử..."
                        } else if self.catalog.dirty() {
                            "Dữ liệu mới: chọn Làm mới để cập nhật"
                        } else {
                            "Chọn một ván để xem lại từng nước đi"
                        }),
                        control("Làm mới", false).on_press_maybe(
                            (!self.catalog.loading() && !self.tasks.review_pending())
                                .then_some(Msg::Page(2))
                        ),
                        row![
                            control("Trang trước", false).on_press_maybe(
                                (!self.catalog.loading() && history_page > 0)
                                    .then_some(Msg::HistoryPage(-1))
                            ),
                            text(format!(
                                "Trang {} / {}",
                                history_page + 1,
                                self.catalog.summary().total.saturating_sub(1) / 50 + 1
                            )),
                            control("Trang sau", false).on_press_maybe(
                                (!self.catalog.loading()
                                    && (((history_page + 1) * 50) as u64)
                                        < self.catalog.summary().total)
                                    .then_some(Msg::HistoryPage(1))
                            )
                        ]
                        .spacing(8),
                        scrollable(archive).height(Length::Fill)
                    ]
                    .spacing(12),
                )
                .width(Length::Fill)
                .into(),
                3 if self.tasks.review_pending() => panel(
                    column![
                        text("Deep review đang chạy").size(24),
                        muted("Tìm kiếm nền, giới hạn 250 ms mỗi nước"),
                        control("Hủy", false).on_press(Msg::CancelReview)
                    ]
                    .spacing(12),
                )
                .into(),
                3 if self.deep.is_some() => {
                    let (i, r) = self.deep.as_ref().unwrap();
                    deep_review::view(*i, r, self.review_selected, self.review_guess, self.light)
                }
                3 if self.analysis.is_some() => {
                    let (i, a) = self.analysis.as_ref().unwrap();
                    analysis::view(&self.catalog.records()[*i], a, *i)
                }
                3 => column![
                    metrics,
                    panel(
                        column![
                            text("Thống kê").size(20),
                            row![
                                control("16 ván", self.chart_window == 16)
                                    .on_press(Msg::ChartWindow(16)),
                                control("32 ván", self.chart_window == 32)
                                    .on_press(Msg::ChartWindow(32)),
                                control("64 ván", self.chart_window == 64)
                                    .on_press(Msg::ChartWindow(64))
                            ]
                            .spacing(6),
                            text(format!(
                                "PvP  X {}  /  O {}  /  Hòa {}",
                                stats[0], stats[1], stats[2]
                            )),
                            text(format!(
                                "PvE  Thắng {}  /  Thua {}  /  Hòa {}",
                                stats[3], stats[4], stats[5]
                            ))
                        ]
                        .spacing(12)
                    )
                    .width(Length::Fill),
                    panel(
                        column![
                            text("AI Coach").size(20),
                            control("Phân tích ChatGPT", true).on_press_maybe(
                                (!self.tasks.coach_pending() && self.replay.is_none())
                                    .then_some(Msg::Coach)
                            ),
                            scrollable(text(&self.advice)).height(180)
                        ]
                        .spacing(12)
                    )
                    .width(Length::Fill)
                ]
                .spacing(14)
                .into(),
                _ => {
                    if self.headless && self.replay.is_none() {
                        panel(
                            column![
                                text("Chế độ không quan sát").size(24),
                                button("Mở Self-play").on_press(Msg::Page(1)),
                                button("Người × Bot").on_press(Msg::Mode(false)),
                                button("Người × Người").on_press(Msg::Mode(true))
                            ]
                            .spacing(12),
                        )
                        .into()
                    } else {
                        row![
                            column![
                                players,
                                actions,
                                row![
                                    text(status).size(17),
                                    iced::widget::horizontal_space(),
                                    text(if self.limit == 0 {
                                        "Không giới hạn".into()
                                    } else {
                                        format!(
                                            "P1 {} / P2 {}",
                                            clock_text(self.remaining[0]),
                                            clock_text(self.remaining[1])
                                        )
                                    })
                                ]
                                .align_y(Alignment::Center),
                                panel(board),
                                if self.self_play {
                                    row![
                                        control(
                                            if self.paused && !self.history.is_empty() {
                                                "Tiếp tục"
                                            } else {
                                                "Bắt đầu"
                                            },
                                            true
                                        )
                                        .on_press_maybe(
                                            (!self.tasks.busy() && (self.paused || self.done))
                                                .then_some(Msg::WatchStart)
                                        ),
                                        control("Tạm dừng", self.paused).on_press_maybe(
                                            (!self.paused && !self.done).then_some(Msg::PauseSelf)
                                        ),
                                        control("Dừng", false)
                                            .on_press_maybe((!self.done).then_some(Msg::StopSelf))
                                    ]
                                    .spacing(8)
                                } else {
                                    row![]
                                }
                            ]
                            .spacing(12),
                            if compact {
                                Element::from(
                                    scrollable(column![panel(settings), tracker].spacing(12))
                                        .width(if compact { 300 } else { 280 })
                                        .height(Length::Fill),
                                )
                            } else {
                                Element::from(
                                    row![
                                        scrollable(panel(settings).width(Length::Fill))
                                            .width(if compact { 300 } else { 280 })
                                            .height(Length::Fill),
                                        tracker
                                    ]
                                    .spacing(12)
                                    .width(side_width)
                                    .height(Length::Fill),
                                )
                            }
                        ]
                        .spacing(14)
                        .into()
                    }
                }
            }
        };
        container(
            row![
                panel(navigation).height(Length::Fill),
                column![
                    row![
                        match self.page {
                            1 => Icon::Robot,
                            2 => Icon::Clock,
                            3 => Icon::Chart,
                            _ => Icon::Gamepad,
                        }
                        .view(),
                        text(heading).size(28),
                        iced::widget::horizontal_space(),
                        control(if self.light { "Dark" } else { "Light" }, false)
                            .on_press(Msg::ThemeToggle),
                        control(if self.english { "EN" } else { "VI" }, false)
                            .on_press(Msg::Language),
                        muted(self.rule_name())
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    content,
                    muted(&self.notice)
                ]
                .spacing(14)
                .width(Length::Fill)
            ]
            .spacing(14),
        )
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}
