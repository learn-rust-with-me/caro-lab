//! Reusable inline feedback and confirmation components.
use crate::{control, muted, panel};
use iced::{
    widget::{column, row, text},
    Element, Length,
};
pub fn notice<'a, M: Clone + 'a>(message: impl ToString, dismiss: M) -> Element<'a, M> {
    panel(
        row![
            text(message.to_string()).size(14).width(Length::Fill),
            control("Dismiss", false).on_press(dismiss)
        ]
        .spacing(10),
    )
    .into()
}
/// Inline confirmation panel. Host owns visibility and handles the actions.
/// This is not a focus-trapping modal overlay.
pub fn confirm<'a, M: Clone + 'a>(
    title: impl ToString,
    description: impl ToString,
    yes: M,
    no: M,
) -> Element<'a, M> {
    panel(
        column![
            text(title.to_string()).size(20),
            muted(description),
            row![
                control("Confirm", true).on_press(yes),
                control("Cancel", false).on_press(no)
            ]
            .spacing(8)
        ]
        .spacing(12),
    )
    .into()
}
pub fn data_table<'a, M: 'a>(headers: &[&str], rows: Vec<Vec<String>>) -> Element<'a, M> {
    let head = headers.iter().fold(row![].spacing(8), |r, h| {
        r.push(text(h.to_string()).size(13).width(Length::Fill))
    });
    let body = rows
        .into_iter()
        .fold(column![head].spacing(8), |c, values| {
            c.push(values.into_iter().fold(row![].spacing(8), |r, v| {
                r.push(text(v).size(14).width(Length::Fill))
            }))
        });
    panel(body).into()
}
