//! Bounded, offline, one-ply live review. Scores are heuristic, not probabilities.
use crate::{
    coord,
    engine::{self, Board, Rule, N},
    ui, Game, Msg,
};
use iced::{
    widget::{container, text},
    Color, Element, Length, Task,
};
use iced_design_framework::rating::Rating;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    match_id: String,
    rule: Rule,
    nc: bool,
    moves: Vec<usize>,
}
#[derive(Debug, Clone)]
pub struct Rated {
    pub rating: Rating,
    pub note: String,
    pub best: usize,
    pub score: i64,
    pub pos: usize,
}
#[derive(Default)]
pub struct Live {
    pub enabled: bool,
    pub arrows: bool,
    pub chart: bool,
    key: Option<Key>,
    pub rows: Vec<Rated>,
    running: Option<(Key, Arc<AtomicBool>)>,
    pub error: bool,
}
impl Live {
    pub fn new() -> Self {
        Self {
            enabled: true,
            ..Default::default()
        }
    }
    pub fn cancel(&self) {
        if let Some((_, flag)) = &self.running {
            flag.store(true, Ordering::Relaxed);
        }
    }
    fn reconcile(&mut self, key: &Key) {
        let same = self.key.as_ref().is_some_and(|old| {
            old.match_id == key.match_id && old.rule == key.rule && old.nc == key.nc
        });
        let common = if same {
            self.key
                .as_ref()
                .unwrap()
                .moves
                .iter()
                .zip(&key.moves)
                .take_while(|(a, b)| a == b)
                .count()
        } else {
            0
        };
        self.rows.truncate(common);
        if let Some((job, _)) = &self.running {
            if job.match_id != key.match_id
                || job.rule != key.rule
                || job.nc != key.nc
                || !key.moves.starts_with(&job.moves)
            {
                self.cancel();
            }
        }
        if self.key.as_ref() != Some(key) {
            self.error = false;
        }
        self.key = Some(key.clone());
    }
    pub fn finish(&mut self, key: Key, result: Option<Rated>) {
        let Some((job, flag)) = self.running.take() else {
            return;
        };
        if job != key {
            self.running = Some((job, flag));
            return;
        }
        if flag.load(Ordering::Relaxed) {
            return;
        }
        if self.enabled
            && self.key.as_ref().is_some_and(|current| {
                current.match_id == key.match_id
                    && current.rule == key.rule
                    && current.nc == key.nc
                    && current.moves.starts_with(&key.moves)
            })
            && key.moves.len() == self.rows.len() + 1
        {
            if let Some(row) = result {
                self.rows.push(row);
            } else {
                self.error = true;
            }
        }
    }
}
fn stopped(flag: &AtomicBool) -> bool {
    flag.load(Ordering::Relaxed)
}
type ScanResult = (Vec<usize>, Option<(usize, i64)>, i64);

fn scan(
    b: &Board,
    s: u8,
    r: Rule,
    nc: bool,
    flag: &AtomicBool,
) -> Option<ScanResult> {
    let mut wins = Vec::new();
    let mut best = None;
    let mut attack = 0;
    for p in 0..N * N {
        if stopped(flag) {
            return None;
        }
        if !engine::legal_for(b, p, s, r, nc) {
            continue;
        }
        let mut c = *b;
        c[p] = s;
        let win = engine::win(&c, p, s, r);
        if win {
            wins.push(p);
        }
        let score = engine::review_score(b, p, s, r);
        let order = if win { i64::MAX } else { score };
        if best.is_none_or(|(_, v)| order > v) {
            best = Some((p, order));
        }
        attack = attack.max(engine::review_attack(b, p, s, r));
    }
    Some((wins, best, attack))
}
fn evaluate(key: &Key, flag: &AtomicBool) -> Option<Rated> {
    let (&p, prefix) = key.moves.split_last()?;
    let s = (prefix.len() % 2 + 1) as u8;
    let mut b = [0; N * N];
    for (i, &q) in prefix.iter().enumerate() {
        if q >= N * N || b[q] != 0 {
            return None;
        }
        b[q] = (i % 2 + 1) as u8;
    }
    if stopped(flag) || !engine::legal_for(&b, p, s, key.rule, key.nc) {
        return None;
    }
    let (own, best, _) = scan(&b, s, key.rule, key.nc, flag)?;
    let (enemy, _, _) = scan(&b, 3 - s, key.rule, false, flag)?;
    let mut c = b;
    c[p] = s;
    let (threats, _, a) = scan(&c, s, key.rule, false, flag)?;
    let (remaining, _, d) = scan(&c, 3 - s, key.rule, false, flag)?;
    let win = engine::win(&c, p, s, key.rule);
    let best = best.map(|v| v.0).unwrap_or(p);
    let actual = engine::review_score(&b, p, s, key.rule);
    let optimal = engine::review_score(&b, best, s, key.rule);
    let ratio = actual.max(0) as f64 / optimal.max(1) as f64;
    let mut defense = None;
    let (rating, note) = if win {
        (Rating::Best, "Thắng ngay".into())
    } else if !own.is_empty() {
        (Rating::Miss, format!("Bỏ lỡ thắng ngay: {}", coord(own[0])))
    } else if !remaining.is_empty() {
        // Check every legal defense, including blocked-end and Renju effects.
        let candidates: Vec<usize> = (0..N * N).collect();
        let mut avoidable = false;
        for q in candidates {
            if stopped(flag) {
                return None;
            }
            if engine::legal_for(&b, q, s, key.rule, key.nc) {
                let mut alt = b;
                alt[q] = s;
                if scan(&alt, 3 - s, key.rule, false, flag)?.0.is_empty() {
                    avoidable = true;
                    defense = Some(q);
                    break;
                }
            }
        }
        if avoidable {
            (
                Rating::Blunder,
                format!("Để đối thủ thắng ngay: {}", coord(remaining[0])),
            )
        } else {
            (
                Rating::Good,
                "Đối thủ có đe dọa thắng ngay; chưa tìm được cách chặn hết".into(),
            )
        }
    } else if threats.len() >= 2 {
        (
            Rating::Brilliant,
            "Tạo nhiều ô thắng ngay (kiểm tra một lượt)".into(),
        )
    } else if !enemy.is_empty() {
        (Rating::Great, "Chặn nguy cơ thắng ngay".into())
    } else {
        (
            if actual == optimal {
                Rating::Best
            } else if ratio >= 0.9 {
                Rating::Excellent
            } else if ratio >= 0.7 {
                Rating::Good
            } else if ratio >= 0.4 {
                Rating::Inaccuracy
            } else {
                Rating::Mistake
            },
            format!("Điểm heuristic {actual}/{optimal}"),
        )
    };
    let score = if win {
        if s == 1 {
            10_000_000
        } else {
            -10_000_000
        }
    } else if s == 1 {
        a - d
    } else {
        d - a
    };
    // Only recommend a verified immediate win, or a heuristic candidate when there is no immediate enemy threat.
    let best = if win {
        p
    } else if let Some(&q) = own.first() {
        q
    } else if let Some(q) = defense {
        q
    } else if enemy.is_empty() && remaining.is_empty() {
        best
    } else {
        p
    };
    Some(Rated {
        rating,
        note,
        best,
        score,
        pos: p,
    })
}
pub fn schedule(game: &mut Game) -> Task<Msg> {
    let key = Key {
        match_id: game.match_id.clone(),
        rule: game.rule,
        nc: game.no_center,
        moves: game.history.clone(),
    };
    game.live_review.reconcile(&key);
    let live = &mut game.live_review;
    if !live.enabled
        || game.batch_running
        || game.headless
        || game.self_play
        || game.history_loading
        || game.review_pending
        || game.page != 0
        || game.replay.is_some()
        || game.busy
        || game.confirm_new
        || (!game.done && game.limit != 0)
    {
        live.cancel();
        return Task::none();
    }
    if live.running.is_some()
        || live.error
        || live.rows.len() >= key.moves.len()
        || caro_selfplay::resources::sample().is_some_and(|m| m.pressured())
    {
        return Task::none();
    }
    let mut job = key;
    job.moves.truncate(live.rows.len() + 1);
    let flag = Arc::new(AtomicBool::new(false));
    live.running = Some((job.clone(), flag.clone()));
    let work = job.clone();
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || evaluate(&work, &flag))
                .await
                .ok()
                .flatten()
        },
        move |r| Msg::LiveRated(job.clone(), r),
    )
}
// Only the human's own moves are rated in the PvE presentation. The
// position evaluation remains independent of move ownership.
fn player_ply(pvp: bool, human: u8, swap: bool, phase: u8, i: usize) -> bool {
    // Opening authorship cannot be reconstructed reliably from colors alone.
    if swap && (phase != 4 || i < 5) {
        return false;
    }
    pvp || (i % 2 + 1) as u8 == human
}
pub fn visible_ply(game: &Game, i: usize) -> bool {
    player_ply(game.pvp, game.human(), game.swap, game.phase, i)
}
pub fn latest_player_rating(game: &Game) -> Option<&Rated> {
    let i = (0..game.history.len())
        .rev()
        .find(|&i| visible_ply(game, i))?;
    game.live_review
        .rows
        .get(i)
        .filter(|r| game.history.get(i) == Some(&r.pos))
}
pub fn bar(game: &Game) -> Element<'_, Msg> {
    let current = game
        .live_review
        .rows
        .last()
        .filter(|_| game.live_review.rows.len() == game.history.len());
    let mut col =
        iced::widget::column![ui::muted("Heuristic X / O · không phải xác suất")].spacing(4);
    if let Some(r) = current {
        let x = (50. + 50. * (r.score as f64 / 20_000.).tanh()).clamp(0., 100.);
        let fill = |n: f64, c: Color| {
            container(text(""))
                .width(Length::FillPortion((n * 10.) as u16 + 1))
                .height(8)
                .style(move |_| container::Style {
                    background: Some(c.into()),
                    ..Default::default()
                })
        };
        col = col
            .push(iced::widget::row![
                fill(x, Color::from_rgb8(13, 148, 136)),
                fill(100. - x, Color::from_rgb8(225, 75, 108))
            ])
            .push(
                text(if game.done && game.winner != 0 {
                    format!("{} thắng", if game.winner == 1 { "X" } else { "O" })
                } else {
                    format!("Thế cờ X {:+}", r.score)
                })
                .size(12),
            );
    } else {
        col = col.push(ui::muted(if game.live_review.error {
            "Không thể đánh giá"
        } else if !game.done && game.limit != 0 {
            "Đánh giá sau ván có giờ"
        } else if game.history.is_empty() {
            "Chưa có nước đi"
        } else {
            "Đang chờ đánh giá"
        }));
    }
    if let Some(r) = latest_player_rating(game) {
        col = col.push(
            iced::widget::row![
                r.rating.icon(),
                text(format!(
                    "{} {} · {}",
                    if game.pvp { "Nước" } else { "Bạn" },
                    coord(r.pos),
                    if game.english {
                        r.rating.label()
                    } else {
                        r.rating.label_vi()
                    }
                ))
                .size(14)
            ]
            .spacing(5)
            .align_y(iced::Alignment::Center),
        );
    }
    col.into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missed_win() {
        let key = Key {
            match_id: "test".into(),
            rule: Rule::Free,
            nc: false,
            moves: vec![0, 30, 1, 32, 2, 34, 3, 36, 100],
        };
        let r = evaluate(&key, &AtomicBool::new(false)).unwrap();
        assert_eq!(r.rating, Rating::Miss);
        assert_eq!(r.best, 4);
    }
    #[test]
    fn cancelled() {
        let key = Key {
            match_id: "test".into(),
            rule: Rule::Free,
            nc: false,
            moves: vec![112],
        };
        assert!(evaluate(&key, &AtomicBool::new(true)).is_none());
    }
    #[test]
    fn undo_invalidates() {
        let mut l = Live::new();
        let mut k = Key {
            match_id: "test".into(),
            rule: Rule::Free,
            nc: false,
            moves: vec![112],
        };
        l.reconcile(&k);
        l.rows.push(evaluate(&k, &AtomicBool::new(false)).unwrap());
        k.moves.clear();
        l.reconcile(&k);
        assert!(l.rows.is_empty());
    }
}

#[cfg(test)]
mod ownership_tests {
    use super::*;
    #[test]
    fn pve_x_and_o() {
        assert!(player_ply(false, 1, false, 0, 0));
        assert!(!player_ply(false, 1, false, 0, 1));
        assert!(!player_ply(false, 2, false, 0, 0));
        assert!(player_ply(false, 2, false, 0, 1));
    }
    #[test]
    fn pvp_both() {
        assert!(player_ply(true, 1, false, 0, 0));
        assert!(player_ply(true, 1, false, 0, 1));
    }
    #[test]
    fn swap_opening_not_misattributed() {
        assert!(!player_ply(false, 2, true, 4, 1));
        assert!(!player_ply(false, 2, true, 2, 3));
        assert!(player_ply(false, 2, true, 4, 5));
    }
}
