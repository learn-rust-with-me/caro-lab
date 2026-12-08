use super::*;
use iced::{mouse, Point, Rectangle, Size, Renderer, widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke}};
struct BoardView { b: Board, last: Option<usize>, hint: Option<usize>, win: Vec<usize>, danger: Vec<usize>, legal: Vec<usize>, light: bool, recommendation: Option<(usize,usize)>, rating: Option<(usize,iced_design_framework::rating::Rating)> }
impl canvas::Program<Msg> for BoardView {
    type State = ();
    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, bounds.size());
        let c = (bounds.width.min(bounds.height)-26.0).max(1.0)/N as f32;
        let fg=if self.light {Color::from_rgb8(30,41,59)}else{Color::from_rgb8(180,195,215)};
        let hover=cursor.position_in(bounds).and_then(|p| hit(p,c));
        for i in 0..N {
            for (label,x,y) in [(((b'A'+i as u8) as char).to_string(),26.+(i as f32+0.5)*c,12.),((i+1).to_string(),12.,26.+(i as f32+0.5)*c)] {
                f.fill_text(canvas::Text{content:label,position:Point::new(x,y),color:fg,size:iced::Pixels(12.),horizontal_alignment:iced::alignment::Horizontal::Center,vertical_alignment:iced::alignment::Vertical::Center,..Default::default()});
            }
        }
        for p in 0..N*N {
            let x=26.+(p%N) as f32*c; let y=26.+(p/N) as f32*c;
            let bg=if self.win.contains(&p){Color::from_rgb8(24,93,70)}else if self.danger.contains(&p){Color::from_rgb8(125,45,54)}else if hover==Some(p)&&self.legal.contains(&p){Color::from_rgb8(65,96,112)}else if self.light{Color::from_rgb8(235,241,247)}else{Color::from_rgb8(24,38,54)};
            let rect=Path::rectangle(Point::new(x+1.5,y+1.5),Size::new(c-3.,c-3.)); f.fill(&rect,bg);
            let accent=self.last==Some(p)||self.hint==Some(p);
            if accent { f.stroke(&rect,Stroke::default().with_color(Color::from_rgb8(251,191,36)).with_width(2.)); }
            let center=Point::new(x+c/2.,y+c/2.); let d=c*0.26;
            let color=if self.b[p]==1{if self.light{Color::from_rgb8(13,148,136)}else{Color::from_rgb8(45,212,191)}}else{if self.light{Color::from_rgb8(190,24,65)}else{Color::from_rgb8(251,113,133)}};
            let stroke=Stroke::default().with_color(color).with_width((c*0.095).max(1.5));
            match self.b[p]{1=>{f.stroke(&Path::line(Point::new(center.x-d,center.y-d),Point::new(center.x+d,center.y+d)),stroke);f.stroke(&Path::line(Point::new(center.x+d,center.y-d),Point::new(center.x-d,center.y+d)),stroke);},2=>f.stroke(&Path::circle(center,d),stroke),_=>{if self.hint==Some(p){f.fill(&Path::circle(center,c*0.09),Color::from_rgb8(251,191,36));}}}
        }
        if let Some((from,to))=self.recommendation.filter(|(a,b)|a!=b&&*a<N*N&&*b<N*N){
            let point=|p:usize|Point::new(26.+(p%N) as f32*c+c/2.,26.+(p/N) as f32*c+c/2.);
            let a=point(from);let b=point(to);let dx=b.x-a.x;let dy=b.y-a.y;let len=(dx*dx+dy*dy).sqrt();let ux=dx/len;let uy=dy/len;let d=c*0.25;
            let stroke=Stroke::default().with_color(Color::from_rgb8(34,197,94)).with_width(2.5);
            f.stroke(&Path::line(a,b),stroke);for sign in [-1.,1.]{f.stroke(&Path::line(b,Point::new(b.x-d*ux+sign*d*uy*0.6,b.y-d*uy-sign*d*ux*0.6)),stroke);}
        }
        if let Some((p,rating))=self.rating.filter(|(p,_)|*p<N*N) {
            let (symbol,color)=rating.badge();let radius=(c*0.22).max(3.0);
            let center=Point::new(26.+(p%N) as f32*c+c-radius,26.+(p/N) as f32*c+radius);
            f.fill(&Path::circle(center,radius),color);
            f.fill_text(canvas::Text{content:symbol.into(),position:center,color:Color::WHITE,size:iced::Pixels((radius*1.2).max(5.0)),horizontal_alignment:iced::alignment::Horizontal::Center,vertical_alignment:iced::alignment::Vertical::Center,..Default::default()});
        }
        vec![f.into_geometry()]
    }
    fn update(&self,_:&mut (),event:canvas::Event,bounds:Rectangle,cursor:mouse::Cursor)->(canvas::event::Status,Option<Msg>){
        if let canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))=event {let c=(bounds.width.min(bounds.height)-26.).max(1.)/N as f32;if let Some(p)=cursor.position_in(bounds).and_then(|p|hit(p,c)).filter(|p|self.legal.contains(p)){return (canvas::event::Status::Captured,Some(Msg::Play(p)));}}
        (canvas::event::Status::Ignored,None)
    }
    fn mouse_interaction(&self,_:&(),bounds:Rectangle,cursor:mouse::Cursor)->mouse::Interaction{let c=(bounds.width.min(bounds.height)-26.).max(1.)/N as f32;if cursor.position_in(bounds).and_then(|p|hit(p,c)).is_some_and(|p|self.legal.contains(&p)){mouse::Interaction::Pointer}else{mouse::Interaction::default()}}
}
fn hit(p:Point,c:f32)->Option<usize>{if p.x<26.||p.y<26.||p.x>=26.+N as f32*c||p.y>=26.+N as f32*c{return None}Some(((p.y-26.)/c) as usize*N+((p.x-26.)/c) as usize)}
pub(super) fn view(game:&Game,b:Board,last:Option<usize>,cell:f32)->Element<'_,Msg>{let live=game.replay.is_none();let legal=if live&&!game.busy&&!game.done&&game.is_human_turn()&&!game.choosing(){(0..N*N).filter(|&p|engine::legal_for(&b,p,game.turn(),game.rule,game.no_center)).collect()}else{vec![]};let danger=if live&&game.heat{(0..N*N).filter(|&p|b[p]==0&&engine::danger(&b,p,3-game.turn(),game.rule)).collect()}else{vec![]};let recommendation=game.replay.and_then(|(id,n)|game.deep.as_ref().filter(|(i,_)|*i==id).and_then(|(_,r)|r.rows.get(n)).and_then(Option::as_ref).map(|m|(m.pos,m.best)));let rating=game.replay.and_then(|(id,n)|n.checked_sub(1).and_then(|i|game.analysis.as_ref().filter(|(k,_)|*k==id).and_then(|(_,a)|a.rows.get(i))).map(|m|(m.pos,m.rating)));let size=26.+N as f32*cell;Canvas::new(BoardView{b,last,hint:if live{game.hint}else{None},win:if live{game.line.clone()}else{vec![]},danger,legal,light:game.light,recommendation,rating}).width(size).height(size).into()}
#[cfg(test)]mod tests{use super::*;#[test]fn hit_edges(){assert_eq!(hit(Point::new(26.,26.),20.),Some(0));assert_eq!(hit(Point::new(325.,325.),20.),Some(224));assert_eq!(hit(Point::new(326.,26.),20.),None);}}
