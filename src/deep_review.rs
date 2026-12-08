//! Bounded, deterministic review search. Scores are engine units, not probabilities.
use crate::{analysis, engine, ui, coord, mark, Msg};
use crate::engine::{Board, Rule, N};
use iced::{widget::{container, scrollable, text}, Color, Element, Length};
use serde_json::Value;
use std::{sync::atomic::{AtomicBool,Ordering},time::{Instant,Duration}};
const MATE:i64=50_000_000;
#[derive(Debug,Clone,serde::Serialize,serde::Deserialize)]pub struct ReviewMove{pub pos:usize,pub side:u8,pub best:usize,pub actual:i64,pub optimal:i64,pub depth:u8,pub pv:Vec<usize>,pub nodes:u64}
#[derive(Debug,Clone,Default,serde::Serialize,serde::Deserialize)]pub struct Review{pub rows:Vec<Option<ReviewMove>>,pub warning:String}
// Exact entries only: no cutoff bound is reused as a PV or exact score.
// Include ply because mate scores depend on distance from the root.
type ReviewKey=(Board,u8,u8,u8);
struct Search<'a>{end:Instant,cancel:&'a AtomicBool,nodes:u64,r:Rule,nc:bool,table:std::collections::HashMap<ReviewKey,(i64,Vec<usize>)>}
impl Search<'_>{
 fn check(&self)->Result<(),()>{if self.cancel.load(Ordering::Relaxed)||Instant::now()>=self.end{Err(())}else{Ok(())}}
 fn moves(&self,b:&Board,s:u8,width:usize)->Result<Vec<usize>,()>{let mut all=vec![];let mut wins=vec![];let mut threats=vec![];for p in 0..N*N{self.check()?;if engine::legal_for(b,p,s,self.r,self.nc){let mut c=*b;c[p]=s;if engine::win(&c,p,s,self.r){wins.push(p)}all.push((p,engine::review_score(b,p,s,self.r)));}if engine::legal_for(b,p,3-s,self.r,self.nc){let mut c=*b;c[p]=3-s;if engine::win(&c,p,3-s,self.r){threats.push(p)}}}if !wins.is_empty(){return Ok(wins)}all.sort_unstable_by_key(|&(p,v)|(std::cmp::Reverse(v),p));let mut out:Vec<_>=all.iter().take(width).map(|&(p,_)|p).collect();for p in threats{if all.iter().any(|&(q,_)|q==p)&&!out.contains(&p){out.push(p)}}Ok(out)}
 fn leaf(&self,b:&Board,s:u8)->Result<i64,()>{let mut a=0;let mut d=0;for p in 0..N*N{self.check()?;if engine::legal_for(b,p,s,self.r,false){a=a.max(engine::review_attack(b,p,s,self.r));}if engine::legal_for(b,p,3-s,self.r,false){d=d.max(engine::review_attack(b,p,3-s,self.r));}}Ok((a-d).clamp(-MATE/2,MATE/2))}
 fn node(&mut self,b:&Board,s:u8,depth:u8,ply:u8,mut alpha:i64,beta:i64)->Result<(i64,Vec<usize>),()>{self.check()?;self.nodes+=1;if b.iter().all(|&x|x!=0){return Ok((0,vec![]))}if depth==0{return Ok((self.leaf(b,s)?,vec![]))}let key=(*b,s,depth,ply);if let Some(entry)=self.table.get(&key){return Ok(entry.clone())}let a0=alpha;let ms=self.moves(b,s,8)?;if ms.is_empty(){return Ok((0,vec![]))}let mut best=-MATE*2;let mut pv=vec![];for p in ms{let (v,line)=self.branch(b,s,p,depth,ply,alpha,beta)?;if v>best{best=v;pv=line}alpha=alpha.max(v);if alpha>=beta{break}}if best>a0&&best<beta&&self.table.len()<8192{self.table.insert(key,(best,pv.clone()));}Ok((best,pv))}
 fn branch(&mut self,b:&Board,s:u8,p:usize,depth:u8,ply:u8,alpha:i64,beta:i64)->Result<(i64,Vec<usize>),()>{self.check()?;let mut c=*b;c[p]=s;if engine::win(&c,p,s,self.r){return Ok((MATE-ply as i64,vec![p]))}let (v,line)=self.node(&c,3-s,depth-1,ply+1,-beta,-alpha)?;let mut pv=vec![p];pv.extend(line);Ok((-v,pv))}
}
fn position(b:&Board,s:u8,p:usize,r:Rule,nc:bool,cancel:&AtomicBool,budget:Duration)->Option<ReviewMove>{let mut search=Search{end:Instant::now()+budget,cancel,nodes:0,r,nc,table:Default::default()};let mut candidates=search.moves(b,s,12).ok()?;if !candidates.contains(&p){candidates.push(p)}let mut result=None;for depth in 1..=5{let run=(||->Result<ReviewMove,()>{let mut optimal=-MATE*2;let mut actual=0;let mut best=p;let mut pv=vec![];for &q in &candidates{let (score,line)=search.branch(b,s,q,depth,0,-MATE*2,MATE*2)?;if q==p{actual=score}if score>optimal{optimal=score;best=q;pv=line}}Ok(ReviewMove{pos:p,side:s,best,actual,optimal,depth,pv,nodes:search.nodes})})();match run{Ok(row)=>result=Some(row),Err(_)=>break}}result}
pub fn run(v:&Value,cancel:&AtomicBool,budget_ms:u64)->Review{let mut out=Review::default();let Some(r)=analysis::rule(v)else{out.warning="Unknown rule".into();return out};let Some(moves)=v["moves"].as_array()else{out.warning="Missing moves".into();return out};let nc=v["no_center"].as_bool().unwrap_or(false);let mut b=[0;N*N];for(i,m)in moves.iter().enumerate(){if cancel.load(Ordering::Relaxed){out.warning="Cancelled".into();break}let s=(i%2+1)as u8;let Some(p)=m.as_u64().and_then(|x|usize::try_from(x).ok()).filter(|&p|engine::legal_for(&b,p,s,r,nc))else{out.warning=format!("Invalid move {}",i+1);break};out.rows.push(position(&b,s,p,r,nc,cancel,Duration::from_millis(budget_ms)));b[p]=s;if engine::win(&b,p,s,r){if i+1<moves.len(){out.warning="Moves after terminal position".into()}break}}out}
impl ReviewMove{pub fn loss(&self)->i64{self.optimal-self.actual}pub fn x_score(&self)->i64{if self.side==1{self.actual}else{-self.actual}}pub fn critical(&self)->bool{self.loss()>=20_000}}
#[cfg(test)]mod tests{use super::*;use serde_json::json;#[test]fn winning_move(){let mut b=[0;N*N];for p in 0..4{b[p]=1}let m=position(&b,1,4,Rule::Free,false,&AtomicBool::new(false),Duration::from_secs(2)).unwrap();assert_eq!(m.best,4);assert_eq!(m.actual,MATE);assert_eq!(m.loss(),0)}#[test]fn cancelled(){let r=run(&json!({"rule":"Free","moves":[0]}),&AtomicBool::new(true),100);assert!(r.rows.is_empty())}#[test]fn invalid(){let r=run(&json!({"rule":"Free","moves":[0,0]}),&AtomicBool::new(false),10);assert_eq!(r.rows.len(),1);assert!(!r.warning.is_empty())}}
pub fn view<'a>(id:usize,r:&'a Review,selected:usize,guess:Option<usize>,light:bool)->Element<'a,Msg>{
 let mut rows=iced::widget::column![].spacing(6);for(i,m)in r.rows.iter().enumerate(){if let Some(m)=m{rows=rows.push(ui::control(&format!("{:03} {} {} | loss {} | d{}{}",i+1,mark(m.side),coord(m.pos),m.loss(),m.depth,if m.critical(){" | Critical"}else{""}),selected==i).on_press(Msg::ReviewSelect(i)));}else{rows=rows.push(text(format!("{:03} | budget exhausted",i+1)).size(12));}}
 let samples=r.rows.iter().enumerate().filter_map(|(i,m)|m.as_ref().map(|m|ui::chart::Sample{label:format!("Ply {} | depth {}",i+1,m.depth),value:m.x_score() as f64,id:Some(i)})).collect();
 let mut detail=iced::widget::column![text("Advanced Game Review").size(24),text("X positive / O negative. Engine units, not win probability." ).size(13),ui::chart::line(samples,Msg::ReviewSelect),text(&r.warning).size(12)].spacing(8);
 if let Some(Some(m))=r.rows.get(selected){let pv=m.pv.iter().map(|&p|coord(p)).collect::<Vec<_>>().join(" → ");let advantage=(m.x_score() as f64/20_000.).tanh();let x=(50.+50.*advantage) as f32;let mut bar=iced::widget::row![].height(12);if x>0.01{bar=bar.push(container(text("")).width(Length::FillPortion((x*10.) as u16+1)).height(12).style(|_|iced::widget::container::Style{background:Some(Color::from_rgb8(13,148,136).into()),..Default::default()}));}if x<99.99{bar=bar.push(container(text("")).width(Length::FillPortion(((100.-x)*10.) as u16+1)).height(12).style(|_|iced::widget::container::Style{background:Some(Color::from_rgb8(225,75,108).into()),..Default::default()}));}
 detail=detail.push(text(format!("{} {} | actual {} | best {} ({}) | depth {} | nodes {}",mark(m.side),coord(m.pos),m.actual,coord(m.best),m.optimal,m.depth,m.nodes))).push(bar).push(text(format!("PV: {pv}"))).push(ui::control("Replay before move",false).on_press(Msg::InspectPly(id,selected)));
 if m.critical(){detail=detail.push(text("Guided practice: choose the recommended move").size(16));let mut opts=vec![m.pos,m.best];opts.sort_unstable();opts.dedup();let mut buttons=iced::widget::row![].spacing(8);for p in opts{buttons=buttons.push(ui::control(&coord(p),guess==Some(p)).on_press(Msg::ReviewGuess(p)));}detail=detail.push(buttons);if let Some(p)=guess{detail=detail.push(text(if p==m.best{"Matches search recommendation"}else{"Try the alternative"}));}}
 }
 let _=light;
 iced::widget::column![iced::widget::row![ui::control("Close review",false).on_press(Msg::CloseAnalysis),ui::control("Tactical ratings",false).on_press(Msg::Inspect(id))].spacing(8),iced::widget::row![scrollable(detail).width(Length::Fill).height(Length::Fill),scrollable(rows).width(260).height(Length::Fill)].spacing(12)].spacing(10).into()
}

// Cache is keyed by the complete input, schema and search budget, verified on read.
pub fn cached_run(v:&Value,cancel:&AtomicBool,budget_ms:u64)->Review {
 let key=serde_json::json!({"schema":2,"engine":env!("CARGO_PKG_VERSION"),"budget_ms":budget_ms,"match":v});
 let id=v["match_id"].as_str().filter(|s|!s.is_empty()&&s.len()<128&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_'));
 let path=id.map(|id|std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/analysis").join(format!("{id}.json")));
 if !cancel.load(Ordering::Relaxed){if let Some(path)=&path{if let Ok(bytes)=std::fs::read(path){if let Ok(value)=serde_json::from_slice::<Value>(&bytes){if value["key"]==key{if let Ok(review)=serde_json::from_value::<Review>(value["review"].clone()){if valid_cache(v,&review){return review}}}}}}}
 let review=run(v,cancel,budget_ms);
 if !cancel.load(Ordering::Relaxed)&&review.warning.is_empty()&&review.rows.iter().all(Option::is_some){if let Some(path)=path{let result=(||->std::io::Result<()>{std::fs::create_dir_all(path.parent().unwrap())?;let tmp=path.with_extension(format!("{}.tmp",crate::selfplay::id()));let bytes=serde_json::to_vec(&serde_json::json!({"key":key,"review":review})).map_err(std::io::Error::other)?;std::fs::write(&tmp,bytes)?;if path.exists(){if let Err(e)=std::fs::remove_file(&path){let _=std::fs::remove_file(&tmp);return Err(e)}}if let Err(e)=std::fs::rename(&tmp,&path){let _=std::fs::remove_file(tmp);return Err(e)}Ok(())})();if let Err(e)=result{eprintln!("Review cache: {e}")}}}review
}

#[cfg(test)] mod table_tests {use super::*;
#[test] fn exact_entry_reused(){let mut b=[0;N*N];b[112]=1;let cancel=AtomicBool::new(false);let mut s=Search{end:Instant::now()+Duration::from_secs(10),cancel:&cancel,nodes:0,r:Rule::Free,nc:false,table:Default::default()};let first=s.node(&b,2,1,0,-MATE*2,MATE*2).unwrap();assert_eq!(s.table.len(),1);let n=s.nodes;assert_eq!(s.node(&b,2,1,0,-MATE*2,MATE*2).unwrap(),first);assert_eq!(s.nodes,n+1);cancel.store(true,Ordering::Relaxed);assert!(s.node(&b,2,1,0,-MATE*2,MATE*2).is_err());}
}

// Cache files are disposable, but malformed entries must not reach UI indexing.
fn valid_cache(v:&Value,review:&Review)->bool{
 let Some(moves)=v["moves"].as_array()else{return false};
 if !review.warning.is_empty()||review.rows.len()!=moves.len(){return false}
 review.rows.iter().enumerate().all(|(i,row)|row.as_ref().is_some_and(|m|{
 m.pos<N*N&&moves[i].as_u64()==Some(m.pos as u64)&&m.best<N*N&&m.side==(i%2+1)as u8&&(1..=5).contains(&m.depth)&&m.pv.first()==Some(&m.best)&&m.pv.iter().all(|&p|p<N*N)&&(-MATE..=MATE).contains(&m.actual)&&(-MATE..=MATE).contains(&m.optimal)&&m.actual<=m.optimal
 }))
}
