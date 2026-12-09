use super::{engine, Game, Msg};
use crate::engine::{Board, N};
use iced::{
    mouse,
    widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke},
    Color, Element, Point, Rectangle, Renderer, Size, Theme,
};
struct BoardView {
    b: Board,
    last: Option<usize>,
    hint: Option<usize>,
    win: Vec<usize>,
    danger: Vec<usize>,
    legal: Vec<usize>,
    light: bool,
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
    let legal =
        if live && !game.tasks.busy() && !game.done && game.is_human_turn() && !game.choosing() {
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
    let size = 27. + N as f32 * cell;
    Canvas::new(BoardView {
        b,
        last,
        hint: if live { game.hint } else { None },
        win: if live { game.line.clone() } else { vec![] },
        danger,
        legal,
        light: game.light,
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
