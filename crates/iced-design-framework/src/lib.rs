//! Desktop design tokens and common components.
use iced::theme::Palette;
use iced::{
    widget::{button, container, text},
    Border, Color, Element, Length, Theme,
};
pub fn theme() -> Theme {
    Theme::custom(
        "Caro Studio".into(),
        Palette {
            background: Color::from_rgb8(10, 20, 32),
            text: Color::from_rgb8(232, 239, 247),
            primary: Color::from_rgb8(45, 212, 191),
            success: Color::from_rgb8(34, 197, 94),
            danger: Color::from_rgb8(251, 113, 133),
        },
    )
}
pub fn muted<'a>(label: impl ToString) -> text::Text<'a> {
    text(label.to_string()).size(13)
}
pub fn panel<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> container::Container<'a, M> {
    container(content)
        .padding(14)
        .style(|theme: &Theme| container::Style {
            background: Some(
                if *theme == Theme::Light {
                    Color::from_rgb8(248, 250, 252)
                } else {
                    Color::from_rgb8(17, 34, 49)
                }
                .into(),
            ),
            border: Border {
                radius: 10.0.into(),
                width: 1.,
                color: if *theme == Theme::Light {
                    Color::from_rgb8(203, 213, 225)
                } else {
                    Color::from_rgb8(48, 70, 88)
                },
            },
            ..Default::default()
        })
}
pub fn nav<'a, M: Clone + 'a>(label: &'a str, selected: bool) -> button::Button<'a, M> {
    button(text(label).size(15))
        .width(Length::Fill)
        .padding(11)
        .style(move |theme: &Theme, status| button::Style {
            background: Some(
                if selected {
                    Color::from_rgb8(18, 88, 83)
                } else if status == button::Status::Hovered {
                    Color::from_rgb8(42, 57, 76)
                } else if *theme == Theme::Light {
                    Color::from_rgb8(230, 238, 245)
                } else {
                    Color::from_rgb8(17, 34, 49)
                }
                .into(),
            ),
            text_color: if *theme == Theme::Light && !selected {
                Color::from_rgb8(30, 41, 59)
            } else {
                Color::from_rgb8(232, 239, 247)
            },
            border: Border {
                radius: 8.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
}

pub fn control<'a, M: Clone + 'a>(label: impl ToString, selected: bool) -> button::Button<'a, M> {
    button(text(label.to_string()).size(14))
        .padding([10, 12])
        .style(move |theme, status| control_style(theme, status, selected))
}
/// Shared action style for text and SVG buttons.
pub fn control_style(theme: &Theme, status: button::Status, selected: bool) -> button::Style {
    let light = *theme == Theme::Light;
    let disabled = status == button::Status::Disabled;
    let hover = status == button::Status::Hovered;
    let bg = if disabled {
        if light {
            Color::from_rgb8(241, 245, 249)
        } else {
            Color::from_rgb8(24, 32, 44)
        }
    } else if selected {
        if light {
            Color::from_rgb8(204, 251, 241)
        } else {
            Color::from_rgb8(10, 76, 70)
        }
    } else if hover {
        if light {
            Color::from_rgb8(219, 230, 240)
        } else {
            Color::from_rgb8(43, 57, 75)
        }
    } else if light {
        Color::from_rgb8(248, 250, 252)
    } else {
        Color::from_rgb8(25, 43, 59)
    };
    button::Style {
        background: Some(bg.into()),
        text_color: if disabled {
            if light {
                Color::from_rgb8(100, 116, 139)
            } else {
                Color::from_rgb8(112, 128, 148)
            }
        } else if selected {
            if light {
                Color::from_rgb8(15, 85, 78)
            } else {
                Color::from_rgb8(153, 246, 228)
            }
        } else if light {
            Color::from_rgb8(30, 41, 59)
        } else {
            Color::from_rgb8(232, 239, 247)
        },
        border: Border {
            radius: 8.0.into(),
            width: 1.,
            color: if selected && !disabled {
                Color::from_rgb8(20, 184, 166)
            } else if light {
                Color::from_rgb8(203, 213, 225)
            } else {
                Color::from_rgb8(49, 65, 84)
            },
        },
        ..Default::default()
    }
}

pub mod chart;
pub mod icons;

pub mod rating;

pub mod feedback;

/// Shared active card treatment for player and arena headers.
pub fn active_panel<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    active: bool,
) -> container::Container<'a, M> {
    container(content).padding(14).style(move |theme: &Theme| {
        let light = *theme == Theme::Light;
        container::Style {
            background: Some(
                if active {
                    if light {
                        Color::from_rgb8(224, 250, 245)
                    } else {
                        Color::from_rgb8(12, 51, 58)
                    }
                } else if light {
                    Color::from_rgb8(248, 250, 252)
                } else {
                    Color::from_rgb8(17, 34, 49)
                }
                .into(),
            ),
            border: Border {
                radius: 12.0.into(),
                width: if active { 1.5 } else { 1.0 },
                color: if active {
                    Color::from_rgb8(20, 184, 166)
                } else if light {
                    Color::from_rgb8(203, 213, 225)
                } else {
                    Color::from_rgb8(48, 70, 88)
                },
            },
            ..Default::default()
        }
    })
}

/// Compact highlight used for the last rated human move. No nested scroll or GPU effect.
pub fn log_row<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    active: bool,
) -> container::Container<'a, M> {
    container(content)
        .padding([4, 2])
        .width(Length::Fill)
        .style(move |theme: &Theme| container::Style {
            background: if active {
                Some(
                    if *theme == Theme::Light {
                        Color::from_rgb8(204, 251, 241)
                    } else {
                        Color::from_rgb8(18, 63, 67)
                    }
                    .into(),
                )
            } else {
                None
            },
            border: Border {
                radius: 6.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
}
