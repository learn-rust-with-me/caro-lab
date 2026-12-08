pub use caro_core::{Board, Rule, N, legal, legal_for, win, winning_line};
use caro_core::{at,DIR};
pub mod diversity;
fn score(b:&Board,p:usize,s:u8,r:Rule)->i64 {let(x,y)=((p%N)as i32,(p/N)as i32);DIR.iter().map(|&(dx,dy)|{let(mut n,mut open,mut blocked)=(1,0,0);for sign in [-1,1]{let mut k=1;while at(b,x+dx*k*sign,y+dy*k*sign)==Some(s){n+=1;k+=1;}match at(b,x+dx*k*sign,y+dy*k*sign){Some(0)=>open+=1,Some(v) if v==3-s=>blocked+=1,_=>{}}}if ((r==Rule::Free||(r==Rule::Renju&&s==2))&&n>=5)||((r==Rule::Exact||r==Rule::Renju)&&n==5)||(r==Rule::Blocked&&n==5&&blocked<2){return 10_000_000}match(n,open){(4,2)=>200_000,(4,1)=>20_000,(3,2)=>8_000,(3,1)=>500,(2,2)=>200,(2,1)=>30,(1,2)=>10,_=>0}}).sum()}
use crate::diversity::{Profile,PROFILES,mix};
fn candidates(b:&Board,s:u8,limit:usize,r:Rule,nc:bool,profile:Profile,seed:u64)->Vec<usize>{let mut v:Vec<_>=(0..N*N).filter(|&p|legal_for(b,p,s,r,nc)).map(|p|{let a=score(b,p,s,r);let d=score(b,p,3-s,r);let center=14-((p%N).abs_diff(7)+(p/N).abs_diff(7))as i64;(p,a*11*profile.attack+d*10*profile.defense+center*100)}).collect();v.sort_unstable_by_key(|&(p,v)|(std::cmp::Reverse(v),mix(seed^p as u64),p));v.into_iter().take(limit).map(|(p,_)|p).collect()}
fn eval(b:&Board,s:u8,r:Rule,profile:Profile,seed:u64)->i64{let a=candidates(b,s,2,r,false,profile,seed).iter().map(|&p|score(b,p,s,r)).sum::<i64>();let d=candidates(b,3-s,2,r,false,profile,seed).iter().map(|&p|score(b,p,3-s,r)).sum::<i64>();(a*profile.attack-d*profile.defense)/100}
// Root-perspective minimax keeps asymmetric evaluation consistent at every depth.
// A table is scoped to one root, rule, profile and seed. Full board verification
// prevents a hash collision from changing the result.
#[derive(Clone,Copy)] enum Bound { Exact, Lower, Upper }
struct Entry { board:Board, side:u8, depth:u8, value:i64, bound:Bound, best:usize }
fn zobrist(b:&Board,s:u8)->u64 { b.iter().enumerate().filter(|(_,v)|**v!=0).fold(mix(1000+s as u64),|h,(p,v)|h^mix((p*3+*v as usize) as u64)) }
struct Search { table:std::collections::HashMap<u64,Entry>, nodes:u64, limit:u64, root:u8, width:usize, r:Rule, profile:Profile, seed:u64 }
impl Search {
fn visit(&mut self,b:&mut Board,s:u8,depth:u8,mut alpha:i64,mut beta:i64)->Option<i64>{
 if self.nodes>=self.limit{return None} self.nodes+=1;
 if b.iter().all(|&v|v!=0){return Some(0)}
 if depth==0{return Some(eval(b,self.root,self.r,self.profile,self.seed).clamp(-40_000_000,40_000_000))}
 let (a0,b0)=(alpha,beta);let key=zobrist(b,s);let mut preferred=None;
 if let Some(e)=self.table.get(&key).filter(|e|e.board==*b&&e.side==s){preferred=Some(e.best);if e.depth==depth{match e.bound{Bound::Exact=>return Some(e.value),Bound::Lower if e.value>=beta=>return Some(e.value),Bound::Upper if e.value<=alpha=>return Some(e.value),_=>{}}}}
 let mut moves=candidates(b,s,self.width,self.r,false,self.profile,self.seed);
 if let Some(i)=preferred.and_then(|p|moves.iter().position(|&q|q==p)){moves.swap(0,i)}
 if moves.is_empty(){return Some(0)} let maximizing=s==self.root;let mut best=if maximizing{-100_000_000}else{100_000_000};let mut best_move=moves[0];
 for p in moves{b[p]=s;let value=if win(b,p,s,self.r){Some(if maximizing{50_000_000+depth as i64}else{-50_000_000-depth as i64})}else{self.visit(b,3-s,depth-1,alpha,beta)};b[p]=0;let v=value?;if (maximizing&&v>best)||(!maximizing&&v<best){best=v;best_move=p}if maximizing{alpha=alpha.max(v)}else{beta=beta.min(v)}if alpha>=beta{break}}
 let bound=if best<=a0{Bound::Upper}else if best>=b0{Bound::Lower}else{Bound::Exact};
 if self.table.len()<32_768{self.table.insert(key,Entry{board:*b,side:s,depth,value:best,bound,best:best_move});}Some(best)
}}
pub fn choose(b:Board,s:u8,level:u8,r:Rule,nc:bool)->Option<usize>{choose_profile(b,s,level,r,nc,PROFILES[0],0)}
pub fn choose_profile(mut b:Board,s:u8,level:u8,r:Rule,nc:bool,profile:Profile,seed:u64)->Option<usize>{if !(1..=2).contains(&s){return None}for side in [s,3-s]{let mut wins=vec![];for p in 0..N*N{if !legal_for(&b,p,s,r,nc)||!legal_for(&b,p,side,r,nc){continue}b[p]=side;let w=win(&b,p,side,r);b[p]=0;if w{wins.push(p)}}if let Some(p)=wins.into_iter().min_by_key(|&p|mix(seed^p as u64)){return Some(p)}}let moves=candidates(&b,s,if level==3{12}else{8},r,nc,profile,seed);if level==1||b.iter().all(|&v|v==0){return moves.first().copied()}let max_depth=if level==3{4}else{1};let mut best=moves.first().copied();let mut search=Search{table:Default::default(),nodes:0,limit:if level==3{30_000}else{2_000},root:s,width:if level==3{6}else{5},r,profile,seed};for depth in 1..=max_depth{let mut candidate=None;let mut value=-100_000_000;let mut complete=true;for &p in &moves{b[p]=s;let v=if win(&b,p,s,r){Some(50_000_000)}else{search.visit(&mut b,3-s,depth,-100_000_000,100_000_000)};b[p]=0;let Some(v)=v else{complete=false;break};if v>value{value=v;candidate=Some(p)}}if !complete{break}best=candidate.or(best)}best}
#[cfg(test)]mod tests{use super::*;#[test]fn blocked(){let mut b=[0;N*N];b[0]=2;b[6]=2;for p in 1..6{b[p]=1}assert!(!win(&b,3,1,Rule::Blocked));assert!(win(&b,3,1,Rule::Free));b[6]=0;assert!(win(&b,3,1,Rule::Blocked));}#[test]fn overline(){let mut b=[0;N*N];for p in 0..6{b[p]=1}assert!(win(&b,5,1,Rule::Free));assert!(!win(&b,5,1,Rule::Blocked));}#[test]fn opening(){let b=[0;N*N];assert_ne!(choose(b,1,3,Rule::Free,true),Some(N*N/2));assert!(!legal(&b,N*N/2,true));}#[test]fn blocks(){let mut b=[0;N*N];for p in 0..4{b[p]=1}assert_eq!(choose(b,2,3,Rule::Free,false),Some(4));}}

pub fn danger(b:&Board,p:usize,s:u8,r:Rule)->bool{if !legal_for(b,p,s,r,false){return false}let mut c=*b;c[p]=s;win(&c,p,s,r)||score(b,p,s,r)>=20_000}
#[cfg(test)]mod p1_tests{use super::*;#[test]fn exact_overline(){let mut b=[0;N*N];for p in 0..6{b[p]=1}assert!(!win(&b,5,1,Rule::Exact));}#[test]fn renju_overline(){let mut b=[0;N*N];for p in [0,1,2,4,5]{b[p]=1}assert!(!legal_for(&b,3,1,Rule::Renju,false));assert!(legal_for(&b,3,2,Rule::Renju,false));}#[test]fn heat(){let mut b=[0;N*N];for p in 1..5{b[p]=2}assert!(danger(&b,5,2,Rule::Free));}}

/// Local ordering score, not a probability or deep-search evaluation.
pub fn review_score(b:&Board,p:usize,s:u8,r:Rule)->i64 {
    11*score(b,p,s,r)+10*score(b,p,3-s,r)+14-((p%N).abs_diff(7)+(p/N).abs_diff(7)) as i64
}

pub fn review_attack(b:&Board,p:usize,s:u8,r:Rule)->i64{score(b,p,s,r)}

#[cfg(test)] mod v14_tests { use super::*;
#[test] fn hash_side_and_cell(){let mut b=[0;N*N];let h=zobrist(&b,1);assert_ne!(h,zobrist(&b,2));b[112]=1;assert_ne!(h,zobrist(&b,1));b[112]=0;assert_eq!(h,zobrist(&b,1));}
#[test] fn blocked_both_ends(){let mut b=[0;N*N];b[0]=2;b[6]=2;for p in 1..6{b[p]=1}assert!(!win(&b,3,1,Rule::Blocked));assert!(win(&b,3,1,Rule::Free));}
#[test] fn bot_blocks(){let mut b=[0;N*N];b[0]=1;for p in 1..5{b[p]=2}assert_eq!(choose(b,1,3,Rule::Free,false),Some(5));}
#[test] fn invalid_side(){assert!(!legal_for(&[0;N*N],0,255,Rule::Free,false));}
#[test] fn cancelled_budget_restores_board(){let mut b=[0;N*N];let before=b;let mut s=Search{table:Default::default(),nodes:0,limit:1,root:1,width:6,r:Rule::Free,profile:PROFILES[0],seed:0};assert!(s.visit(&mut b,1,2,-100_000_000,100_000_000).is_none());assert_eq!(b,before);}
}
