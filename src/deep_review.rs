use crate::{coord, mark, ui, Msg};
pub use caro_review::*;
use iced::{
    widget::{container, scrollable, text},
    Color, Element, Length,
};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
pub fn view<'a>(
    id: usize,
    r: &'a Review,
    selected: usize,
    guess: Option<usize>,
    light: bool,
) -> Element<'a, Msg> {
    let mut rows = iced::widget::column![].spacing(6);
    for (i, m) in r.rows.iter().enumerate() {
        if let Some(m) = m {
            rows = rows.push(
                ui::control(
                    format!(
                        "{:03} {} {} | loss {} | d{}{}",
                        i + 1,
                        mark(m.side),
                        coord(m.pos),
                        m.loss(),
                        m.depth,
                        if m.critical() { " | Critical" } else { "" }
                    ),
                    selected == i,
                )
                .on_press(Msg::ReviewSelect(i)),
            );
        } else {
            rows = rows.push(text(format!("{:03} | budget exhausted", i + 1)).size(12));
        }
    }
    let samples = r
        .rows
        .iter()
        .enumerate()
        .filter_map(|(i, m)| {
            m.as_ref().map(|m| ui::chart::Sample {
                label: format!("Ply {} | depth {}", i + 1, m.depth),
                value: m.x_score() as f64,
                id: Some(i),
            })
        })
        .collect();
    let mut detail = iced::widget::column![
        text("Advanced Game Review").size(24),
        text("X positive / O negative. Engine units, not win probability.").size(13),
        ui::chart::line(samples, Msg::ReviewSelect),
        text(&r.warning).size(12)
    ]
    .spacing(8);
    if let Some(Some(m)) = r.rows.get(selected) {
        let pv =
            m.pv.iter()
                .map(|&p| coord(p))
                .collect::<Vec<_>>()
                .join(" → ");
        let advantage = (m.x_score() as f64 / 20_000.).tanh();
        let x = (50. + 50. * advantage) as f32;
        let mut bar = iced::widget::row![].height(12);
        if x > 0.01 {
            bar = bar.push(
                container(text(""))
                    .width(Length::FillPortion((x * 10.) as u16 + 1))
                    .height(12)
                    .style(|_| iced::widget::container::Style {
                        background: Some(Color::from_rgb8(13, 148, 136).into()),
                        ..Default::default()
                    }),
            );
        }
        if x < 99.99 {
            bar = bar.push(
                container(text(""))
                    .width(Length::FillPortion(((100. - x) * 10.) as u16 + 1))
                    .height(12)
                    .style(|_| iced::widget::container::Style {
                        background: Some(Color::from_rgb8(225, 75, 108).into()),
                        ..Default::default()
                    }),
            );
        }
        detail = detail
            .push(text(format!(
                "{} {} | actual {} | best {} ({}) | depth {} | nodes {}",
                mark(m.side),
                coord(m.pos),
                m.actual,
                coord(m.best),
                m.optimal,
                m.depth,
                m.nodes
            )))
            .push(bar)
            .push(text(format!("PV: {pv}")))
            .push(ui::control("Replay before move", false).on_press(Msg::InspectPly(id, selected)));
        if m.critical() {
            detail = detail.push(text("Guided practice: choose the recommended move").size(16));
            let mut opts = vec![m.pos, m.best];
            opts.sort_unstable();
            opts.dedup();
            let mut buttons = iced::widget::row![].spacing(8);
            for p in opts {
                buttons = buttons
                    .push(ui::control(coord(p), guess == Some(p)).on_press(Msg::ReviewGuess(p)));
            }
            detail = detail.push(buttons);
            if let Some(p) = guess {
                detail = detail.push(text(if p == m.best {
                    "Matches search recommendation"
                } else {
                    "Try the alternative"
                }));
            }
        }
    }
    let _ = light;
    iced::widget::column![
        iced::widget::row![
            ui::control("Close review", false).on_press(Msg::CloseAnalysis),
            ui::control("Tactical ratings", false).on_press(Msg::Inspect(id))
        ]
        .spacing(8),
        iced::widget::row![
            scrollable(detail).width(Length::Fill).height(Length::Fill),
            scrollable(rows).width(260).height(Length::Fill)
        ]
        .spacing(12)
    ]
    .spacing(10)
    .into()
}

// Cache is keyed by the complete input, schema and search budget, verified on read.
pub fn cached_run(v: &Value, cancel: &AtomicBool, budget_ms: u64) -> Review {
    let key = serde_json::json!({"schema":2,"engine":env!("CARGO_PKG_VERSION"),"budget_ms":budget_ms,"match":v});
    let id = v["match_id"].as_str().filter(|s| {
        !s.is_empty()
            && s.len() < 128
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    });
    let path = id.map(|id| {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("data/analysis")
            .join(format!("{id}.json"))
    });
    if !cancel.load(Ordering::Relaxed) {
        if let Some(path) = &path {
            if let Ok(bytes) = std::fs::read(path) {
                if let Ok(value) = serde_json::from_slice::<Value>(&bytes) {
                    if value["key"] == key {
                        if let Ok(review) =
                            serde_json::from_value::<Review>(value["review"].clone())
                        {
                            if valid_cache(v, &review) {
                                return review;
                            }
                        }
                    }
                }
            }
        }
    }
    let review = run(v, cancel, budget_ms);
    if !cancel.load(Ordering::Relaxed)
        && review.warning.is_empty()
        && review.rows.iter().all(Option::is_some)
    {
        if let Some(path) = path {
            let result = (|| -> std::io::Result<()> {
                std::fs::create_dir_all(path.parent().unwrap())?;
                let tmp = path.with_extension(format!("{}.tmp", crate::selfplay::id()));
                let bytes = serde_json::to_vec(&serde_json::json!({"key":key,"review":review}))
                    .map_err(std::io::Error::other)?;
                std::fs::write(&tmp, bytes)?;
                if path.exists() {
                    if let Err(e) = std::fs::remove_file(&path) {
                        let _ = std::fs::remove_file(&tmp);
                        return Err(e);
                    }
                }
                if let Err(e) = std::fs::rename(&tmp, &path) {
                    let _ = std::fs::remove_file(tmp);
                    return Err(e);
                }
                Ok(())
            })();
            if let Err(e) = result {
                eprintln!("Review cache: {e}")
            }
        }
    }
    review
}
