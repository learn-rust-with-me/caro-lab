mod parallel;
pub use parallel::workers;
use caro_engine::{Rule,N};
use serde_json::json;
use std::sync::{atomic::{AtomicBool,Ordering,AtomicU64}};
pub fn id()->String{static SEQ:AtomicU64=AtomicU64::new(0);format!("{}-{}-{}",chrono::Local::now().timestamp_nanos_opt().unwrap_or_default(),std::process::id(),SEQ.fetch_add(1,Ordering::Relaxed))}
/// Caller must hold the project data lock for the entire batch.
pub fn run_batch(root:&std::path::Path,count:u32,r:Rule,nc:bool,cancel:&AtomicBool,progress:&Progress,resume:bool)->std::io::Result<bool>{
 use crate::journal::{Journal,Projection};
 let journal=Journal::open(root,count,r,nc,resume)?;
 let invalid=||std::io::Error::new(std::io::ErrorKind::InvalidData,"Invalid batch journal");
 let count=journal.header["count"].as_u64().ok_or_else(invalid)? as u32;
 let seed=journal.header["seed"].as_u64().ok_or_else(invalid)?;
 let r=match journal.header["rule"].as_str(){Some("Free")=>Rule::Free,Some("Blocked")=>Rule::Blocked,Some("Exact")=>Rule::Exact,Some("Renju")=>Rule::Renju,_=>return Err(invalid())};
 let nc=journal.header["nc"].as_bool().ok_or_else(invalid)?;
 let run=journal.header["run"].as_str().ok_or_else(invalid)?.to_owned();
 progress.total.store(count,Ordering::Relaxed);
 progress.duplicates.store(0,Ordering::Relaxed);
 progress.completed.store(0,Ordering::Relaxed);
 progress.current.store(0,Ordering::Relaxed);
 progress.ply.store(0,Ordering::Relaxed);
 let mut projection=Projection::new(root);
 let mut seen:std::collections::HashSet<String>=storage::load(&root.join("history")).iter().filter(|v|v["mode"]=="BotvBot"&&v["batch_run"].as_str()!=Some(run.as_str())).filter_map(|v|v["canonical_key"].as_str().map(str::to_owned)).collect();
 let mut index=0u32;let mut moves=Vec::new();let mut b=[0;N*N];let mut winner=0u8;
 for event in journal.events()? {
  let e=event?;
  let v=&e["record"];if index>=count||v["match_id"].as_str()!=Some(format!("{run}-{index}").as_str()){return Err(invalid())}
  match e["kind"].as_str(){
   Some("move")=>{let side=(moves.len()%2+1)as u8;let p=v["pos"].as_u64().filter(|&p|p<(N*N)as u64).ok_or_else(invalid)? as usize;if winner!=0||v["ply"].as_u64()!=Some(moves.len()as u64+1)||v["side"].as_u64()!=Some(side as u64)||!engine::legal_for(&b,p,side,r,nc){return Err(invalid())}b[p]=side;moves.push(p);if engine::win(&b,p,side,r){winner=side;}},
   Some("match")=>{if v["moves"]!=json!(moves)||v["winner"]!=json!(winner)||v["batch_index"]!=json!(index){return Err(invalid())}if v["reason"]=="board"&&!crate::storage::valid_record(v){return Err(invalid())}if v["reason"]!="board"&&v["reason"]!="no_legal_move"{return Err(invalid())}if v["reason"]=="no_legal_move"&&(winner!=0|| (0..N*N).any(|p|engine::legal_for(&b,p,(moves.len()%2+1)as u8,r,nc))){return Err(invalid())}if let Some(k)=v["canonical_key"].as_str(){seen.insert(k.into());}if v["duplicate"]==true{progress.duplicates.fetch_add(1,Ordering::Relaxed);}index+=1;moves.clear();b=[0;N*N];winner=0;},_=>return Err(invalid())}
  projection.apply(&e)?;
 }
 progress.recovered.store(index,Ordering::Relaxed);
 progress.completed.store(index,Ordering::Relaxed);
 let workers=parallel::workers();
 let pool=if workers>1 {Some(parallel::Pool::new(seed,workers,r,nc)?)} else {None};
 let mut ready=std::collections::VecDeque::new();
 while index<count {
  if cancel.load(Ordering::Relaxed){return Ok(false)}
  let match_id=format!("{run}-{index}");let plan=crate::diversity::Plan::new(seed,index as u64,r,nc);
  progress.current.store(index+1,Ordering::Relaxed);progress.ply.store(moves.len() as u32,Ordering::Relaxed);
  // Resume a partially committed game sequentially. Fresh games may be computed in bounded waves.
  if workers>1 && moves.is_empty() && ready.is_empty() {
   ready.extend(pool.as_ref().expect("pool configured").wave(index,workers.min((count-index) as usize),cancel)?);
   if cancel.load(Ordering::Relaxed){return Ok(false)}
  }
  let precomputed=ready.pop_front().flatten();
  let mut reason="board";
  while winner==0&&moves.len()<N*N {
   if cancel.load(Ordering::Relaxed){return Ok(false)}
   let ply=moves.len();let side=(ply%2+1)as u8;let start=std::time::Instant::now();
   let chosen=match &precomputed {Some(game)=>game.moves.get(ply).copied(),None=>plan.choose_controlled(b,side,r,nc,ply,Some(&engine::SearchControl{cancel,deadline:None})).map(|p|(p,start.elapsed().as_millis() as u64))};
   if cancel.load(Ordering::Relaxed){return Ok(false)}
   let Some((p,elapsed_ms))=chosen else {if (0..N*N).any(|p|engine::legal_for(&b,p,side,r,nc)){return Err(invalid())}reason="no_legal_move";break};
   if !engine::legal_for(&b,p,side,r,nc){return Err(invalid())}
   if cancel.load(Ordering::Relaxed){return Ok(false)}
   let date=chrono::Local::now().format("%Y-%m-%d").to_string();
   let event=json!({"kind":"move","date":date,"record":{"match_id":match_id,"batch_run":run,"mode":"batch","ply":ply+1,"side":side,"pos":p,"coord":crate::coord(p),"elapsed_ms":elapsed_ms,"level":3,"rule":format!("{r:?}"),"no_center":nc,"plan":plan.metadata(),"source":if ply<plan.opening.len(){"book"}else{"search"}}});
   journal.push(&event)?;projection.apply(&event)?;b[p]=side;moves.push(p);progress.ply.store(moves.len()as u32,Ordering::Relaxed);if engine::win(&b,p,side,r){winner=side;}
  }
  let key=format!("{r:?}:{nc}:{}",crate::diversity::canonical(&moves));let duplicate=reason=="board"&&!seen.insert(key.clone());let date=chrono::Local::now().format("%Y-%m-%d").to_string();
  let event=json!({"kind":"match","date":date,"record":{"schema_version":1,"match_id":match_id,"batch_run":run,"date":date,"mode":"BotvBot","level":3,"rule":format!("{r:?}"),"no_center":nc,"winner":winner,"reason":reason,"moves":moves,"plan":plan.metadata(),"batch_seed":seed,"batch_index":index,"canonical_key":key,"duplicate":duplicate}});
  journal.push(&event)?;projection.apply(&event)?;if duplicate{progress.duplicates.fetch_add(1,Ordering::Relaxed);}index+=1;progress.completed.store(index,Ordering::Relaxed);moves.clear();b=[0;N*N];winner=0;
 }
 journal.finish()?;Ok(true)
}

#[derive(Default)]
pub struct Progress { recovered:std::sync::atomic::AtomicU32, total:std::sync::atomic::AtomicU32, current:std::sync::atomic::AtomicU32, ply:std::sync::atomic::AtomicU32, completed:std::sync::atomic::AtomicU32, duplicates:std::sync::atomic::AtomicU32 }
impl Progress {
 pub fn new(total:u32)->Self{Self{total:std::sync::atomic::AtomicU32::new(total),..Default::default()}}
 pub fn snapshot(&self)->Snapshot{Snapshot{recovered:self.recovered.load(Ordering::Relaxed),total:self.total.load(Ordering::Relaxed),current:self.current.load(Ordering::Relaxed),ply:self.ply.load(Ordering::Relaxed),completed:self.completed.load(Ordering::Relaxed),duplicates:self.duplicates.load(Ordering::Relaxed)}}
}
#[derive(Debug,Clone,Copy)]
pub struct Snapshot{pub recovered:u32,pub total:u32,pub current:u32,pub ply:u32,pub completed:u32,pub duplicates:u32}
mod journal;
pub use journal::pending;
use caro_engine as engine;
use caro_engine::diversity;
use caro_storage as storage;
fn coord(p:usize)->String{format!("{}{}",(b'A'+(p%N)as u8)as char,p/N+1)}
