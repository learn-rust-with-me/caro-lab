//! Reusable line chart with cursor inspection and selection.
use iced::{
    mouse,
    widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke},
    Color, Element, Length, Pixels, Point, Rectangle, Renderer, Theme,
};
#[derive(Clone, Debug)]
pub struct Sample {
    pub label: String,
    pub value: f64,
    pub id: Option<usize>,
}
struct Chart<M> {
    samples: Vec<Sample>,
    select: fn(usize) -> M,
}
fn nearest(p: Point, w: f32, n: usize) -> Option<usize> {
    if n == 0 || w <= 64. || p.x < 32. || p.x > w - 32. {
        return None;
    }
    Some((((p.x - 32.) / (w - 64.) * (n - 1) as f32).round() as usize).min(n - 1))
}
impl<M> canvas::Program<M> for Chart<M> {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let n = self.samples.len();
        if n == 0 || w <= 64. || h <= 90. {
            return vec![f.into_geometry()];
        }
        let fg = if *theme == Theme::Light {
            Color::from_rgb8(30, 41, 59)
        } else {
            Color::from_rgb8(195, 210, 225)
        };
        let min = self
            .samples
            .iter()
            .map(|s| s.value)
            .fold(f64::INFINITY, f64::min);
        let max = self
            .samples
            .iter()
            .map(|s| s.value)
            .fold(f64::NEG_INFINITY, f64::max);
        let pad = ((max - min) * 0.1).max(10.);
        let lo = min - pad;
        let hi = max + pad;
        let point = |i: usize| {
            Point::new(
                32. + (w - 64.) * i as f32 / (n - 1).max(1) as f32,
                58. + (h - 82.) * (1. - ((self.samples[i].value - lo) / (hi - lo)) as f32),
            )
        };
        let label = |f: &mut Frame, s: String, x: f32, y: f32| {
            f.fill_text(canvas::Text {
                content: s,
                position: Point::new(x, y),
                color: fg,
                size: Pixels(12.),
                ..Default::default()
            })
        };
        for j in 0..=4 {
            let y = 58. + (h - 82.) * j as f32 / 4.;
            f.stroke(
                &Path::line(Point::new(32., y), Point::new(w - 32., y)),
                Stroke::default().with_color(Color::from_rgba(0.5, 0.6, 0.7, 0.25)),
            );
            label(
                &mut f,
                format!("{:.0}", hi - (hi - lo) * j as f64 / 4.),
                2.,
                y,
            );
        }
        let accent = Color::from_rgb8(13, 148, 136);
        for i in 0..n {
            let p = point(i);
            if i > 0 {
                f.stroke(
                    &Path::line(point(i - 1), p),
                    Stroke::default().with_width(2.5).with_color(accent),
                );
            }
            f.fill(&Path::circle(p, 3.), accent);
        }
        if let Some(i) = cursor.position_in(bounds).and_then(|p| nearest(p, w, n)) {
            let p = point(i);
            f.stroke(
                &Path::line(Point::new(p.x, 58.), Point::new(p.x, h - 24.)),
                Stroke::default().with_color(fg),
            );
            f.fill(&Path::circle(p, 5.), accent);
            label(
                &mut f,
                format!("{} | {:.0}", self.samples[i].label, self.samples[i].value),
                32.,
                15.,
            );
            label(
                &mut f,
                if self.samples[i].id.is_some() {
                    "Click to inspect".into()
                } else {
                    "Initial rating".into()
                },
                32.,
                32.,
            );
        }
        vec![f.into_geometry()]
    }
    fn update(
        &self,
        _: &mut (),
        event: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<M>) {
        if let canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            if let Some(id) = cursor
                .position_in(bounds)
                .and_then(|p| nearest(p, bounds.width, self.samples.len()))
                .and_then(|i| self.samples[i].id)
            {
                return (canvas::event::Status::Captured, Some((self.select)(id)));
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
        if cursor
            .position_in(bounds)
            .and_then(|p| nearest(p, bounds.width, self.samples.len()))
            .and_then(|i| self.samples[i].id)
            .is_some()
        {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}
pub fn line<'a, M: 'a>(samples: Vec<Sample>, select: fn(usize) -> M) -> Element<'a, M> {
    Canvas::new(Chart { samples, select })
        .width(Length::Fill)
        .height(260)
        .into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nearest_bounds() {
        assert_eq!(nearest(Point::new(32., 80.), 300., 5), Some(0));
        assert_eq!(nearest(Point::new(268., 80.), 300., 5), Some(4));
        assert_eq!(nearest(Point::new(0., 80.), 300., 5), None);
        assert_eq!(nearest(Point::new(32., 80.), 300., 0), None);
    }
}
