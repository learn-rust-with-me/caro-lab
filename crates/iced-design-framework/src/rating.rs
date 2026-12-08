use iced::{
    widget::{row, svg, text, tooltip},
    Alignment, Element,
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rating {
    Brilliant,
    Great,
    Best,
    Excellent,
    Good,
    Book,
    Inaccuracy,
    Mistake,
    Miss,
    Blunder,
}
impl Rating {
    pub const ALL: [Self; 10] = [
        Self::Brilliant,
        Self::Great,
        Self::Best,
        Self::Excellent,
        Self::Good,
        Self::Book,
        Self::Inaccuracy,
        Self::Mistake,
        Self::Miss,
        Self::Blunder,
    ];
    /// Compact vector badge for Canvas renderers; no font file or network required.
    pub fn badge(self) -> (&'static str, iced::Color) {
        let (symbol, r, g, b) = match self {
            Self::Brilliant => ("!!", 0, 156, 149),
            Self::Great => ("!", 57, 127, 168),
            Self::Best => ("★", 82, 125, 25),
            Self::Excellent => ("+", 97, 133, 33),
            Self::Good => ("✓", 83, 124, 89),
            Self::Book => ("B", 152, 104, 61),
            Self::Inaccuracy => ("?!", 166, 108, 0),
            Self::Mistake => ("?", 196, 92, 0),
            Self::Miss => ("×", 201, 75, 67),
            Self::Blunder => ("??", 192, 24, 53),
        };
        (symbol, iced::Color::from_rgb8(r, g, b))
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Brilliant => "Brilliant",
            Self::Great => "Great Move",
            Self::Best => "Best Move",
            Self::Excellent => "Excellent",
            Self::Good => "Good",
            Self::Book => "Book",
            Self::Inaccuracy => "Inaccuracy",
            Self::Mistake => "Mistake",
            Self::Miss => "Miss",
            Self::Blunder => "Blunder",
        }
    }
    /// Compact Vietnamese labels suitable for narrow move-history columns.
    pub fn label_vi(self) -> &'static str {
        match self {
            Self::Brilliant => "Xuất sắc",
            Self::Great => "Tuyệt vời",
            Self::Best => "Tốt nhất",
            Self::Excellent => "Rất tốt",
            Self::Good => "Tốt",
            Self::Book => "Khai cuộc",
            Self::Inaccuracy => "Thiếu chuẩn",
            Self::Mistake => "Sai lầm",
            Self::Miss => "Bỏ lỡ",
            Self::Blunder => "Lỗi nặng",
        }
    }
    pub fn icon(self) -> svg::Svg<'static> {
        let bytes: &[u8] = match self {
            Self::Brilliant => include_bytes!("../assets/ratings/brilliant.svg"),
            Self::Great => include_bytes!("../assets/ratings/great.svg"),
            Self::Best => include_bytes!("../assets/ratings/best.svg"),
            Self::Excellent => include_bytes!("../assets/ratings/excellent.svg"),
            Self::Good => include_bytes!("../assets/ratings/good.svg"),
            Self::Book => include_bytes!("../assets/ratings/book.svg"),
            Self::Inaccuracy => include_bytes!("../assets/ratings/inaccuracy.svg"),
            Self::Mistake => include_bytes!("../assets/ratings/mistake.svg"),
            Self::Miss => include_bytes!("../assets/ratings/miss.svg"),
            Self::Blunder => include_bytes!("../assets/ratings/blunder.svg"),
        };
        svg(svg::Handle::from_memory(bytes)).width(22).height(22)
    }
    pub fn view<'a, M: 'a>(self, help: String) -> Element<'a, M> {
        tooltip(
            row![self.icon(), text(self.label()).size(14)]
                .spacing(6)
                .align_y(Alignment::Center),
            text(help).size(13),
            tooltip::Position::Top,
        )
        .into()
    }
}
