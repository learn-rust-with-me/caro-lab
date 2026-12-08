//! Desktop design tokens and common components.
use iced::{Color,Theme,Element,Length,Border,widget::{button,container,text}};
use iced::theme::Palette;
pub fn theme()->Theme { Theme::custom("Caro Studio".into(),Palette{background:Color::from_rgb8(12,18,28),text:Color::from_rgb8(232,239,247),primary:Color::from_rgb8(45,212,191),success:Color::from_rgb8(34,197,94),danger:Color::from_rgb8(251,113,133)}) }
pub fn muted<'a>(label:impl ToString)->text::Text<'a>{text(label.to_string()).size(13)}
pub fn panel<'a,M:'a>(content:impl Into<Element<'a,M>>)->container::Container<'a,M>{container(content).padding(14).style(|theme:&Theme|container::Style{background:Some(if *theme==Theme::Light{Color::from_rgb8(248,250,252)}else{Color::from_rgb8(20,30,45)}.into()),border:Border{radius:10.0.into(),width:1.,color:Color::from_rgb8(44,60,80)},..Default::default()})}
pub fn nav<'a,M:Clone+'a>(label:&'a str,selected:bool)->button::Button<'a,M>{button(text(label).size(15)).width(Length::Fill).padding(11).style(move|theme:&Theme,status|button::Style{background:Some(if selected{Color::from_rgb8(18,88,83)}else if status==button::Status::Hovered{Color::from_rgb8(42,57,76)}else if *theme==Theme::Light{Color::from_rgb8(230,238,245)}else{Color::from_rgb8(20,30,45)}.into()),text_color:if *theme==Theme::Light&&!selected{Color::from_rgb8(30,41,59)}else{Color::from_rgb8(232,239,247)},border:Border{radius:8.0.into(),..Default::default()},..Default::default()})}

pub fn control<'a,M:Clone+'a>(label:impl ToString, selected:bool)->button::Button<'a,M>{
    button(text(label.to_string()).size(14)).padding([9,12]).style(move|theme:&Theme,status|{
        let disabled=status==button::Status::Disabled;
        let bg=if disabled{Color::from_rgb8(25,35,49)}else if selected{Color::from_rgb8(17,91,84)}else if status==button::Status::Hovered{Color::from_rgb8(47,63,82)}else if *theme==Theme::Light{Color::from_rgb8(226,232,240)}else{Color::from_rgb8(32,45,62)};
        button::Style{background:Some(bg.into()),text_color:if disabled{Color::from_rgb8(110,126,145)}else if *theme==Theme::Light&&!selected&&status!=button::Status::Hovered{Color::from_rgb8(30,41,59)}else{Color::from_rgb8(232,239,247)},border:Border{radius:7.0.into(),width:1.,color:if selected&&!disabled{Color::from_rgb8(45,212,191)}else{Color::from_rgb8(55,72,92)}},..Default::default()}
    })
}

pub mod icons;
pub mod chart;

pub mod rating;
