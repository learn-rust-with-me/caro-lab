//! Shared Caro design system plus SEAF semantic spacing and typography.
use iced::{
    widget::{column, container, text},
    Element, Length, Theme,
};
pub const SPACE: u16 = 12;
pub const SECTION: u16 = 16;
pub const TITLE: u16 = 28;
pub const BODY: u16 = 15;
pub const CAPTION: u16 = 12;
pub const SIDEBAR: u16 = 208;
pub const TARGET: u16 = 44;
pub fn theme(light: bool) -> Theme {
    if light {
        Theme::Light
    } else {
        iced_design_framework::theme()
    }
}
pub fn panel<'a, M: 'a>(
    title: impl Into<String>,
    content: impl Into<Element<'a, M>>,
) -> container::Container<'a, M> {
    iced_design_framework::panel(
        column![text(title.into()).size(18), content.into()].spacing(SPACE),
    )
    .width(Length::Fill)
}
