//! Desktop design tokens and common components.
use iced::{Color,Theme,Element,Length,Border,widget::{button,container,text}};
use iced::theme::Palette;
pub fn theme()->Theme { Theme::custom("Caro Studio".into(),Palette{background:Color::from_rgb8(12,18,28),text:Color::from_rgb8(232,239,247),primary:Color::from_rgb8(45,212,191),success:Color::from_rgb8(34,197,94),danger:Color::from_rgb8(251,113,133)}) }
pub fn muted<'a>(label:impl ToString)->text::Text<'a>{text(label.to_string()).size(13)}
pub fn panel<'a,M:'a>(content:impl Into<Element<'a,M>>)->container::Container<'a,M>{container(content).padding(14).style(|theme:&Theme|container::Style{background:Some(if *theme==Theme::Light{Color::from_rgb8(248,250,252)}else{Color::from_rgb8(20,30,45)}.into()),border:Border{radius:10.0.into(),width:1.,color:Color::from_rgb8(44,60,80)},..Default::default()})}
pub fn nav<'a,M:Clone+'a>(label:&'a str,selected:bool)->button::Button<'a,M>{button(text(label).size(15)).width(Length::Fill).padding(11).style(move|theme:&Theme,status|button::Style{background:Some(if selected{Color::from_rgb8(18,88,83)}else if status==button::Status::Hovered{Color::from_rgb8(42,57,76)}else if *theme==Theme::Light{Color::from_rgb8(230,238,245)}else{Color::from_rgb8(20,30,45)}.into()),text_color:if *theme==Theme::Light&&!selected{Color::from_rgb8(30,41,59)}else{Color::from_rgb8(232,239,247)},border:Border{radius:8.0.into(),..Default::default()},..Default::default()})}

pub fn control<'a,M:Clone+'a>(label:impl ToString, selected:bool)->button::Button<'a,M>{
    button(text(label.to_string()).size(14)).padding([10,12]).style(move|theme,status|control_style(theme,status,selected))
}
/// Shared action style for text and SVG buttons.
pub fn control_style(theme:&Theme,status:button::Status,selected:bool)->button::Style {
    let light=*theme==Theme::Light;
    let disabled=status==button::Status::Disabled;
    let hover=status==button::Status::Hovered;
    let bg=if disabled {if light{Color::from_rgb8(241,245,249)}else{Color::from_rgb8(24,32,44)}} else if selected {if light{Color::from_rgb8(204,251,241)}else{Color::from_rgb8(19,71,68)}} else if hover {if light{Color::from_rgb8(219,230,240)}else{Color::from_rgb8(43,57,75)}} else if light {Color::from_rgb8(248,250,252)}else{Color::from_rgb8(30,41,56)};
    button::Style{background:Some(bg.into()),text_color:if disabled{if light{Color::from_rgb8(100,116,139)}else{Color::from_rgb8(112,128,148)}}else if selected{if light{Color::from_rgb8(15,85,78)}else{Color::from_rgb8(153,246,228)}}else if light{Color::from_rgb8(30,41,59)}else{Color::from_rgb8(232,239,247)},border:Border{radius:8.0.into(),width:1.,color:if selected&&!disabled{Color::from_rgb8(13,148,136)}else if light{Color::from_rgb8(203,213,225)}else{Color::from_rgb8(49,65,84)}},..Default::default()}
}

pub mod icons;
pub mod chart;

pub mod rating;

pub mod feedback;
