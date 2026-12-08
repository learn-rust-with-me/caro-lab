use iced::{
    widget::{button, row, svg, text, tooltip},
    Alignment, Element,
};
#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Grid,
    Activity,
    Clock,
    Chart,
    Plus,
    Undo,
    Target,
    Logo,
    Gamepad,
    Settings,
    Cpu,
    Layers,
    User,
    Robot,
    Bulb,
}
impl Icon {
    pub fn view(self) -> svg::Svg<'static> {
        let bytes: &[u8] = match self {
            Self::Grid => include_bytes!("../assets/grid.svg"),
            Self::Activity => include_bytes!("../assets/activity.svg"),
            Self::Clock => include_bytes!("../assets/clock.svg"),
            Self::Chart => include_bytes!("../assets/chart.svg"),
            Self::Plus => include_bytes!("../assets/plus.svg"),
            Self::Undo => include_bytes!("../assets/undo.svg"),
            Self::Target => include_bytes!("../assets/target.svg"),
            Self::Logo => include_bytes!("../assets/logo.svg"),
            Self::Gamepad => include_bytes!("../assets/gamepad.svg"),
            Self::Settings => include_bytes!("../assets/settings.svg"),
            Self::Cpu => include_bytes!("../assets/cpu.svg"),
            Self::Layers => include_bytes!("../assets/layers.svg"),
            Self::User => include_bytes!("../assets/user.svg"),
            Self::Robot => include_bytes!("../assets/robot.svg"),
            Self::Bulb => include_bytes!("../assets/bulb.svg"),
        };
        svg(svg::Handle::from_memory(bytes)).width(18).height(18)
    }
}
pub fn action<'a, M: Clone + 'a>(
    icon: Icon,
    label: &'a str,
    help: &'a str,
    selected: bool,
    message: Option<M>,
) -> Element<'a, M> {
    let b = button(
        row![icon.view(), text(label).size(14)]
            .spacing(8)
            .align_y(Alignment::Center),
    )
    .width(iced::Length::Fill)
    .padding([10, 12])
    .style(move |t, s| crate::control_style(t, s, selected))
    .on_press_maybe(message);
    tooltip(b, text(help), tooltip::Position::Top).into()
}
