use iced::{
    widget::{column, scrollable, text},
    Element, Task,
};
use iced_design_framework::{control, feedback};
#[derive(Default)]
struct State {
    notice: bool,
    confirm: bool,
}
#[derive(Debug, Clone)]
enum Msg {
    Show,
    Ask,
    Yes,
    No,
    Dismiss,
}
fn update(s: &mut State, m: Msg) -> Task<Msg> {
    match m {
        Msg::Show => s.notice = true,
        Msg::Ask => s.confirm = true,
        Msg::Yes => {
            s.confirm = false;
            s.notice = true
        }
        Msg::No => s.confirm = false,
        Msg::Dismiss => s.notice = false,
    }
    Task::none()
}
fn view(s: &State) -> Element<'_, Msg> {
    let mut c = column![
        text("Component showcase").size(26),
        control("Show notification", false).on_press(Msg::Show),
        control("Show confirmation", true).on_press(Msg::Ask)
    ]
    .spacing(12)
    .padding(20);
    if s.notice {
        c = c.push(feedback::notice("Saved", Msg::Dismiss));
    }
    if s.confirm {
        c = c.push(feedback::confirm(
            "Continue?",
            "Example inline confirmation",
            Msg::Yes,
            Msg::No,
        ));
    }
    c = c.push(feedback::data_table(
        &["Name", "Status"],
        vec![vec!["Table".into(), "Ready".into()]],
    ));
    scrollable(c).into()
}
fn main() -> iced::Result {
    iced::application("Design Framework Showcase", update, view).run()
}
