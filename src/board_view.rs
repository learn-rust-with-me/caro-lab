use super::*;
use iced::{
    mouse,
    widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke},
    Point, Rectangle, Renderer, Size,
};
struct BoardView {
    b: Board,
    last: Option<usize>,
    hint: Option<usize>,
    win: Vec<usize>,
    danger: Vec<usize>,
    legal: Vec<usize>,
    light: bool,
    recommendation: Option<(usize, usize)>,
    rating: Option<(usize, iced_design_framework::rating::Rating)>,
}
impl canvas::Program<Msg> for BoardView {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, bounds.size());
        let c = cell_size(bounds);
        if c < 1.0 {
            return vec![];
        }
        let fg = if self.light {
            Color::from_rgb8(30, 41, 59)
        } else {
            Color::from_rgb8(180, 195, 215)
        };
        let hover = cursor.position_in(bounds).and_then(|p| hit(p, c));
        for i in 0..N {
            for (label, x, y) in [
                (
                    ((b'A' + i as u8) as char).to_string(),
                    26. + (i as f32 + 0.5) * c,
                    12.,
                ),
                ((i + 1).to_string(), 12., 26. + (i as f32 + 0.5) * c),
            ] {
                f.fill_text(canvas::Text {
                    content: label,
                    position: Point::new(x, y),
                    color: fg,
                    size: iced::Pixels(12.),
                    horizontal_alignment: iced::alignment::Horizontal::Center,
                    vertical_alignment: iced::alignment::Vertical::Center,
                    ..Default::default()
                });
            }
        }
        // Opaque grid strips, drawn once over cell backgrounds. No per-cell strokes.
        let extent = N as f32 * c;
        let grid = if self.light {
            Color::from_rgb8(170, 188, 204)
        } else {
            Color::from_rgb8(72, 96, 118)
        };
        for p in 0..N * N {
            let x = 26. + (p % N) as f32 * c;
            let y = 26. + (p / N) as f32 * c;
            let bg = if self.win.contains(&p) {
                Color::from_rgb8(24, 93, 70)
            } else if self.danger.contains(&p) {
                Color::from_rgb8(125, 45, 54)
            } else if hover == Some(p) && self.legal.contains(&p) {
                Color::from_rgb8(65, 96, 112)
            } else if self.light {
                Color::from_rgb8(235, 241, 247)
            } else {
                Color::from_rgb8(14, 29, 43)
            };
            f.fill(&Path::rectangle(Point::new(x, y), Size::new(c, c)), bg);
        }
        for i in 0..=N {
            let edge = 26. + i as f32 * c;
            f.fill(
                &Path::rectangle(Point::new(edge, 26.), Size::new(1., extent + 1.)),
                grid,
            );
            f.fill(
                &Path::rectangle(Point::new(26., edge), Size::new(extent + 1., 1.)),
                grid,
            );
        }
        // Draw highlights and stones above the grid, strictly inside each cell.
        for p in 0..N * N {
            let x = 26. + (p % N) as f32 * c;
            let y = 26. + (p / N) as f32 * c;
            if (self.last == Some(p) || self.hint == Some(p)) && c >= 5. {
                let rect = Path::rectangle(Point::new(x + 2., y + 2.), Size::new(c - 4., c - 4.));
                f.stroke(
                    &rect,
                    Stroke::default()
                        .with_color(Color::from_rgb8(251, 191, 36))
                        .with_width(1.5),
                );
            }
            let center = Point::new(x + c / 2., y + c / 2.);
            let d = c * 0.26;
            let color = if self.b[p] == 1 {
                if self.light {
                    Color::from_rgb8(13, 148, 136)
                } else {
                    Color::from_rgb8(45, 212, 191)
                }
            } else {
                if self.light {
                    Color::from_rgb8(190, 24, 65)
                } else {
                    Color::from_rgb8(251, 113, 133)
                }
            };
            let stroke = Stroke::default()
                .with_color(color)
                .with_width((c * 0.095).max(1.5));
            match self.b[p] {
                1 => {
                    f.stroke(
                        &Path::line(
                            Point::new(center.x - d, center.y - d),
                            Point::new(center.x + d, center.y + d),
                        ),
                        stroke,
                    );
                    f.stroke(
                        &Path::line(
                            Point::new(center.x + d, center.y - d),
                            Point::new(center.x - d, center.y + d),
                        ),
                        stroke,
                    );
                }
                2 => f.stroke(&Path::circle(center, d), stroke),
                _ => {
                    if self.hint == Some(p) {
                        f.fill(
                            &Path::circle(center, c * 0.09),
                            Color::from_rgb8(251, 191, 36),
                        );
                    }
                }
            }
        }
        if let Some((from, to)) = self
            .recommendation
            .filter(|(a, b)| a != b && *a < N * N && *b < N * N)
        {
            let point = |p: usize| {
                Point::new(
                    26. + (p % N) as f32 * c + c / 2.,
                    26. + (p / N) as f32 * c + c / 2.,
                )
            };
            let a = point(from);
            let b = point(to);
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            let len = (dx * dx + dy * dy).sqrt();
            let ux = dx / len;
            let uy = dy / len;
            let d = c * 0.25;
            let stroke = Stroke::default()
                .with_color(Color::from_rgb8(34, 197, 94))
                .with_width(2.5);
            f.stroke(&Path::line(a, b), stroke);
            for sign in [-1., 1.] {
                f.stroke(
                    &Path::line(
                        b,
                        Point::new(
                            b.x - d * ux + sign * d * uy * 0.6,
                            b.y - d * uy - sign * d * ux * 0.6,
                        ),
                    ),
                    stroke,
                );
            }
        }
        if let Some((p, rating)) = self.rating.filter(|(p, _)| *p < N * N && c >= 12.) {
            let (_, color) = rating.badge();
            let radius = (c * 0.22).min(10.0);
            let center = Point::new(
                26. + (p % N) as f32 * c + c - radius - 1.,
                26. + (p / N) as f32 * c + radius + 1.,
            );
            draw_rating(&mut f, center, radius, rating, color);
        }
        vec![f.into_geometry()]
    }
    fn update(
        &self,
        _: &mut (),
        event: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Msg>) {
        if let canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            let c = cell_size(bounds);
            if let Some(p) = cursor
                .position_in(bounds)
                .and_then(|p| hit(p, c))
                .filter(|p| self.legal.contains(p))
            {
                return (canvas::event::Status::Captured, Some(Msg::Play(p)));
            }
        }
        (canvas::event::Status::Ignored, None)
    }
    fn mouse_interaction(
        &self,
        _: &(),
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        let c = cell_size(bounds);
        if cursor
            .position_in(bounds)
            .and_then(|p| hit(p, c))
            .is_some_and(|p| self.legal.contains(&p))
        {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}
// Font-independent geometry for all ten rating badges.
fn draw_rating(
    f: &mut Frame,
    center: Point,
    r: f32,
    rating: iced_design_framework::rating::Rating,
    color: Color,
) {
    use iced_design_framework::rating::Rating::*;
    f.fill(&Path::circle(center, r), color);
    let point = |x: f32, y: f32| Point::new(center.x + x * r, center.y + y * r);
    let stroke = Stroke::default()
        .with_color(Color::WHITE)
        .with_width((r * 0.19).max(0.8));
    let line = |f: &mut Frame, a: (f32, f32), b: (f32, f32)| {
        f.stroke(&Path::line(point(a.0, a.1), point(b.0, b.1)), stroke)
    };
    let poly = |f: &mut Frame, pts: &[(f32, f32)]| {
        for pair in pts.windows(2) {
            line(f, pair[0], pair[1]);
        }
    };
    let dot = |f: &mut Frame, x: f32| f.fill(&Path::circle(point(x, 0.57), r * 0.10), Color::WHITE);
    let bang = |f: &mut Frame, x: f32| {
        line(f, (x, -0.62), (x, 0.18));
        dot(f, x);
    };
    let question = |f: &mut Frame, x: f32, w: f32| {
        poly(
            f,
            &[
                (x - w, -0.36),
                (x - w * 0.65, -0.58),
                (x + w * 0.65, -0.58),
                (x + w, -0.36),
                (x + w * 0.7, -0.10),
                (x, 0.12),
                (x, 0.26),
            ],
        );
        dot(f, x);
    };
    match rating {
        Best => {
            let star = Path::new(|p| {
                for i in 0..10 {
                    let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.;
                    let d = if i % 2 == 0 { 0.82 } else { 0.36 };
                    let q = point(a.cos() * d, a.sin() * d);
                    if i == 0 {
                        p.move_to(q);
                    } else {
                        p.line_to(q);
                    }
                }
                p.close();
            });
            f.fill(&star, Color::WHITE);
        }
        Good => poly(f, &[(-0.60, 0.), (-0.18, 0.40), (0.61, -0.40)]),
        Excellent => {
            poly(
                f,
                &[
                    (-0.64, 0.58),
                    (-0.64, -0.12),
                    (-0.36, -0.12),
                    (-0.36, 0.58),
                    (-0.64, 0.58),
                ],
            );
            poly(
                f,
                &[
                    (-0.36, -0.12),
                    (-0.05, -0.66),
                    (0.15, -0.66),
                    (0.15, -0.17),
                    (0.61, -0.17),
                    (0.48, 0.58),
                    (-0.36, 0.58),
                ],
            );
        }
        Book => {
            poly(
                f,
                &[
                    (0., -0.42),
                    (-0.65, -0.58),
                    (-0.65, 0.47),
                    (0., 0.62),
                    (0.65, 0.47),
                    (0.65, -0.58),
                    (0., -0.42),
                    (0., 0.62),
                ],
            );
        }
        Miss => {
            line(f, (-0.48, -0.48), (0.48, 0.48));
            line(f, (-0.48, 0.48), (0.48, -0.48));
        }
        Brilliant => {
            bang(f, -0.27);
            bang(f, 0.27);
        }
        Great => bang(f, 0.),
        Mistake => question(f, 0., 0.42),
        Blunder => {
            question(f, -0.34, 0.25);
            question(f, 0.34, 0.25);
        }
        Inaccuracy => {
            question(f, -0.34, 0.25);
            bang(f, 0.43);
        }
    }
}
fn cell_size(bounds: Rectangle) -> f32 {
    ((bounds.width.min(bounds.height) - 27.).max(0.) / N as f32).floor()
}
fn hit(p: Point, c: f32) -> Option<usize> {
    if c < 1. || p.x < 26. || p.y < 26. || p.x >= 26. + N as f32 * c || p.y >= 26. + N as f32 * c {
        return None;
    }
    Some(((p.y - 26.) / c) as usize * N + ((p.x - 26.) / c) as usize)
}
pub(super) fn view(game: &Game, b: Board, last: Option<usize>, cell: f32) -> Element<'_, Msg> {
    let live = game.replay.is_none();
    let legal = if live && !game.busy && !game.done && game.is_human_turn() && !game.choosing() {
        (0..N * N)
            .filter(|&p| engine::legal_for(&b, p, game.turn(), game.rule, game.no_center))
            .collect()
    } else {
        vec![]
    };
    let danger = if live && game.heat {
        (0..N * N)
            .filter(|&p| b[p] == 0 && engine::danger(&b, p, 3 - game.turn(), game.rule))
            .collect()
    } else {
        vec![]
    };
    let recommendation = game.replay.and_then(|(id, n)| {
        game.deep
            .as_ref()
            .filter(|(i, _)| *i == id)
            .and_then(|(_, r)| r.rows.get(n))
            .and_then(Option::as_ref)
            .map(|m| (m.pos, m.best))
    });
    let rating = game.replay.and_then(|(id, n)| {
        n.checked_sub(1)
            .and_then(|i| {
                game.analysis
                    .as_ref()
                    .filter(|(k, _)| *k == id)
                    .and_then(|(_, a)| a.rows.get(i))
            })
            .map(|m| (m.pos, m.rating))
    });
    let current = if live && game.live_review.enabled && !game.self_play && !game.headless {
        crate::live_review::latest_player_rating(game)
    } else {
        None
    };
    let rating = rating.or_else(|| current.map(|r| (r.pos, r.rating)));
    let recommendation = recommendation.or_else(|| {
        current
            .filter(|r| {
                game.live_review.arrows && last == Some(r.pos) && r.best < N * N && b[r.best] == 0
            })
            .map(|r| (r.pos, r.best))
    });
    let size = 27. + N as f32 * cell;
    Canvas::new(BoardView {
        b,
        last,
        hint: if live { game.hint } else { None },
        win: if live { game.line.clone() } else { vec![] },
        danger,
        legal,
        light: game.light,
        recommendation,
        rating,
    })
    .width(size)
    .height(size)
    .into()
}
pub(super) fn replay_board(
    b: Board,
    last: Option<usize>,
    win: Vec<usize>,
    light: bool,
    cell: f32,
) -> Element<'static, Msg> {
    let size = 27. + N as f32 * cell;
    Canvas::new(BoardView {
        b,
        last,
        hint: None,
        win,
        danger: vec![],
        legal: vec![],
        light,
        recommendation: None,
        rating: None,
    })
    .width(size)
    .height(size)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hit_edges() {
        assert_eq!(hit(Point::new(26., 26.), 20.), Some(0));
        assert_eq!(hit(Point::new(325., 325.), 20.), Some(224));
        assert_eq!(hit(Point::new(326., 26.), 20.), None);
    }
}

#[cfg(test)]
mod grid_tests {
    use super::*;
    #[test]
    fn cell_centers_and_outer_border() {
        for side in [207., 533.5, 564., 850.] {
            let bounds = Rectangle {
                x: 0.,
                y: 0.,
                width: side,
                height: side,
            };
            let c = cell_size(bounds);
            assert!(27. + N as f32 * c <= side);
            for p in 0..N * N {
                let x = 26. + (p % N) as f32 * c + c / 2.;
                let y = 26. + (p / N) as f32 * c + c / 2.;
                assert_eq!(hit(Point::new(x, y), c), Some(p));
            }
            assert_eq!(hit(Point::new(26. + N as f32 * c, 26.), c), None);
            assert_eq!(hit(Point::new(26., 26. + N as f32 * c), c), None);
        }
    }
    #[test]
    fn undersized_canvas_has_no_hits() {
        let c = cell_size(Rectangle {
            x: 0.,
            y: 0.,
            width: 30.,
            height: 30.,
        });
        assert_eq!(hit(Point::new(26., 26.), c), None);
    }
}
