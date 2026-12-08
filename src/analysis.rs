//! Offline tactical audit and heuristic move ratings.
use crate::engine::{Board, Rule, N};
use crate::{coord, engine, mark, ui, Msg};
use iced::{
    widget::{scrollable, text},
    Element, Length,
};
use iced_design_framework::rating::Rating;
use serde_json::Value;
pub(super) fn rule(v: &Value) -> Option<Rule> {
    caro_core::parse_rule(v["rule"].as_str()?)
}
fn wins(b: &Board, s: u8, r: Rule, nc: bool) -> Vec<usize> {
    (0..N * N)
        .filter(|&p| engine::legal_for(b, p, s, r, nc))
        .filter(|&p| {
            let mut c = *b;
            c[p] = s;
            engine::win(&c, p, s, r)
        })
        .collect()
}
fn coords(ps: &[usize]) -> String {
    ps.iter().map(|&p| coord(p)).collect::<Vec<_>>().join(", ")
}
#[derive(Debug)]
pub struct RatedMove {
    pub rating: Rating,
    pub side: u8,
    pub pos: usize,
    pub note: String,
}
#[derive(Debug)]
pub struct Audit {
    pub rows: Vec<RatedMove>,
    pub warning: Option<String>,
}
fn rate(b: &Board, p: usize, s: u8, r: Rule, nc: bool, book: bool) -> (Rating, String) {
    let own = wins(b, s, r, nc);
    let enemy = wins(b, 3 - s, r, nc);
    let mut c = *b;
    c[p] = s;
    if engine::win(&c, p, s, r) {
        return (Rating::Best, "Thắng ngay".into());
    }
    if !own.is_empty() {
        return (Rating::Miss, format!("Bỏ lỡ thắng ngay: {}", coords(&own)));
    }
    let remaining = wins(&c, 3 - s, r, false);
    if !remaining.is_empty() {
        let avoidable = (0..N * N).any(|q| {
            if !engine::legal_for(b, q, s, r, nc) {
                return false;
            }
            let mut d = *b;
            d[q] = s;
            wins(&d, 3 - s, r, false).is_empty()
        });
        if avoidable {
            return (
                Rating::Blunder,
                format!("Để đối thủ thắng ngay: {}", coords(&remaining)),
            );
        }
        return (
            Rating::Good,
            "Đối thủ có thắng bắt buộc; không quy lỗi nước đi này".into(),
        );
    }
    let threats = wins(&c, s, r, false);
    if threats.len() >= 2 {
        return (
            Rating::Brilliant,
            format!(
                "Tạo nhiều ô thắng ngay: {} (kiểm tra chiến thuật một lượt)",
                coords(&threats)
            ),
        );
    }
    if !enemy.is_empty() {
        return (Rating::Great, "Chặn toàn bộ nguy cơ thắng ngay".into());
    }
    if book {
        return (Rating::Book, "Khớp khai cuộc đã ghi trong lịch sử".into());
    }
    let actual = engine::review_score(b, p, s, r);
    let best = (0..N * N)
        .filter(|&q| engine::legal_for(b, q, s, r, nc))
        .map(|q| engine::review_score(b, q, s, r))
        .max()
        .unwrap_or(actual);
    let ratio = actual.max(0) as f64 / best.max(1) as f64;
    let rating = if actual == best {
        Rating::Best
    } else if ratio >= 0.9 {
        Rating::Excellent
    } else if ratio >= 0.7 {
        Rating::Good
    } else if ratio >= 0.4 {
        Rating::Inaccuracy
    } else {
        Rating::Mistake
    };
    (
        rating,
        format!("Điểm heuristic {actual}/{best}; không phải xác suất thắng"),
    )
}
pub fn audit(v: &Value) -> Audit {
    let mut a = Audit {
        rows: vec![],
        warning: None,
    };
    let Some(r) = rule(v) else {
        a.warning = Some("Không nhận diện được luật.".into());
        return a;
    };
    let Some(moves) = v["moves"].as_array() else {
        a.warning = Some("Thiếu nước đi.".into());
        return a;
    };
    let nc = v["no_center"].as_bool().unwrap_or(false);
    let mut b = [0; N * N];
    let mut book_prefix = true;
    for (i, m) in moves.iter().enumerate() {
        let s = (i % 2 + 1) as u8;
        let Some(p) = m
            .as_u64()
            .and_then(|x| usize::try_from(x).ok())
            .filter(|&p| engine::legal_for(&b, p, s, r, nc))
        else {
            a.warning = Some(format!("Nước {} không hợp lệ; dừng phân tích.", i + 1));
            break;
        };
        book_prefix =
            book_prefix && v["plan"]["opening"].get(i).and_then(Value::as_u64) == Some(p as u64);
        let (rating, note) = rate(&b, p, s, r, nc, book_prefix);
        a.rows.push(RatedMove {
            rating,
            side: s,
            pos: p,
            note,
        });
        b[p] = s;
        if engine::win(&b, p, s, r) {
            if i + 1 < moves.len() {
                a.warning = Some("Có nước đi sau khi ván đã kết thúc.".into());
            }
            break;
        }
    }
    a
}
pub fn view<'a>(v: &'a Value, a: &'a Audit, id: usize) -> Element<'a, Msg> {
    let mut rows = iced::widget::column![].spacing(7).width(Length::Fill);
    for (i, r) in a.rows.iter().enumerate() {
        rows = rows.push(
            iced::widget::row![
                text(format!("{:03} {} {}", i + 1, mark(r.side), coord(r.pos)))
                    .size(14)
                    .width(100),
                r.rating.view::<Msg>(r.note.clone()),
                text(&r.note).size(13).width(Length::Fill),
                ui::control("Xem", false).on_press(Msg::InspectPly(id, i + 1))
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center),
        );
    }
    let mut legend = iced::widget::column![].spacing(4);
    for chunk in Rating::ALL.chunks(5) {
        let mut line = iced::widget::row![].spacing(12);
        for &rating in chunk {
            let x = a
                .rows
                .iter()
                .filter(|r| r.side == 1 && r.rating == rating)
                .count();
            let o = a
                .rows
                .iter()
                .filter(|r| r.side == 2 && r.rating == rating)
                .count();
            line = line.push(
                iced::widget::row![
                    rating.icon(),
                    text(format!("{} X:{} O:{}", rating.label(), x, o)).size(12)
                ]
                .spacing(4)
                .align_y(iced::Alignment::Center),
            );
        }
        legend = legend.push(line);
    }
    ui::panel(iced::widget::column![iced::widget::row![text(format!("Phân tích ván #{}",id+1)).size(22),ui::control("Đóng",false).on_press(Msg::CloseAnalysis)].spacing(12),text(format!("{} | {} | {} | {} nước",v["date"],v["mode"],v["rule"],a.rows.len())),legend,ui::muted("Rating thử nghiệm: chiến thuật một lượt và điểm heuristic, không phải phân tích sâu."),text(a.warning.as_deref().unwrap_or("")),scrollable(rows).height(Length::Fill)].spacing(10)).width(Length::Fill).into()
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn invalid_duplicate() {
        let a = audit(&json!({"rule":"Free","moves":[0,0]}));
        assert_eq!(a.rows.len(), 1);
        assert!(a.warning.is_some());
    }
    #[test]
    fn missed_win() {
        let a = audit(&json!({"rule":"Free","moves":[0,30,1,32,2,34,3,36,100]}));
        assert_eq!(a.rows.last().unwrap().rating, Rating::Miss);
    }
    #[test]
    fn book() {
        let a = audit(&json!({"rule":"Free","moves":[112],"plan":{"opening":[112]}}));
        assert_eq!(a.rows[0].rating, Rating::Book);
    }
    #[test]
    fn block() {
        let mut b = [0; N * N];
        for p in 0..4 {
            b[p] = 2
        }
        assert_eq!(rate(&b, 4, 1, Rule::Free, false, false).0, Rating::Great);
        assert_eq!(
            rate(&b, 100, 1, Rule::Free, false, false).0,
            Rating::Blunder
        );
    }
}
