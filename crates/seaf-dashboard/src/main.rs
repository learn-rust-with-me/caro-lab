#![forbid(unsafe_code)]
mod app;
mod design;
mod evidence;

fn main() -> iced::Result {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--version")) {
        println!("seaf-dashboard {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    iced::application(
        "SEAF Studio | Evidence Dashboard",
        app::App::update,
        app::App::view,
    )
    .theme(app::App::theme)
    .window(iced::window::Settings {
        size: iced::Size::new(1320., 860.),
        min_size: Some(iced::Size::new(1000., 650.)),
        ..Default::default()
    })
    .run()
}
