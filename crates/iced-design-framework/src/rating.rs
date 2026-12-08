use iced::{widget::{svg,row,text,tooltip},Element,Alignment};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Rating{Brilliant,Great,Best,Excellent,Good,Book,Inaccuracy,Mistake,Miss,Blunder}
impl Rating {
pub const ALL:[Self;10]=[Self::Brilliant,Self::Great,Self::Best,Self::Excellent,Self::Good,Self::Book,Self::Inaccuracy,Self::Mistake,Self::Miss,Self::Blunder];
pub fn label(self)->&'static str{match self{Self::Brilliant=>"Brilliant",Self::Great=>"Great Move",Self::Best=>"Best Move",Self::Excellent=>"Excellent",Self::Good=>"Good",Self::Book=>"Book",Self::Inaccuracy=>"Inaccuracy",Self::Mistake=>"Mistake",Self::Miss=>"Miss",Self::Blunder=>"Blunder"}}
pub fn icon(self)->svg::Svg<'static>{let bytes:&[u8]=match self{Self::Brilliant=>include_bytes!("../assets/ratings/brilliant.svg"),Self::Great=>include_bytes!("../assets/ratings/great.svg"),Self::Best=>include_bytes!("../assets/ratings/best.svg"),Self::Excellent=>include_bytes!("../assets/ratings/excellent.svg"),Self::Good=>include_bytes!("../assets/ratings/good.svg"),Self::Book=>include_bytes!("../assets/ratings/book.svg"),Self::Inaccuracy=>include_bytes!("../assets/ratings/inaccuracy.svg"),Self::Mistake=>include_bytes!("../assets/ratings/mistake.svg"),Self::Miss=>include_bytes!("../assets/ratings/miss.svg"),Self::Blunder=>include_bytes!("../assets/ratings/blunder.svg")};svg(svg::Handle::from_memory(bytes)).width(22).height(22)}
pub fn view<'a,M:'a>(self,help:String)->Element<'a,M>{tooltip(row![self.icon(),text(self.label()).size(14)].spacing(6).align_y(Alignment::Center),text(help).size(13),tooltip::Position::Top).into()}
}
