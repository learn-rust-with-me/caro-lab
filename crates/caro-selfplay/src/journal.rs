//! Append-only self-play write-ahead journal. One active batch per project.
use serde_json::{json, Value};
use std::{fs, io::{self,BufRead,BufReader}, path::{Path,PathBuf}};
use crate::engine::Rule;
fn invalid(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
fn active(root:&Path)->PathBuf{root.join("checkpoints/selfplay-active.jsonl")}
fn records(path:&Path)->io::Result<impl Iterator<Item=io::Result<Value>>> {
    let file=fs::File::open(path)?;
    Ok(BufReader::new(file).split(b'\n').filter_map(|line|match line {
        Ok(line) if line.iter().all(|b|b.is_ascii_whitespace())=>None,
        Ok(line)=>Some(serde_json::from_slice(&line).map_err(|_|invalid("Corrupt journal record"))),
        Err(e)=>Some(Err(e)),
    }))
}
pub fn pending(root:&Path)->bool{active(root).exists()}
/// Validate every record before truncating a torn tail. Keep a full on-disk backup.
fn repair(path:&Path)->io::Result<()> {
    let mut reader=BufReader::new(fs::File::open(path)?);
    let mut offset=0u64;let mut line=Vec::new();
    loop {line.clear();let n=reader.read_until(b'\n',&mut line)?;if n==0{break}
        if !line.iter().all(|b|b.is_ascii_whitespace()) && serde_json::from_slice::<Value>(&line).is_err(){
            if line.ends_with(b"\n") || offset==0{return Err(invalid("Corrupt journal record"))}
            drop(reader);fs::copy(path,path.with_extension("torn.bak"))?;
            let file=fs::OpenOptions::new().write(true).open(path)?;file.set_len(offset)?;file.sync_all()?;return Ok(())
        }
        offset+=n as u64;
    }Ok(())
}
pub struct Journal{pub header:Value,path:PathBuf}
impl Journal{
 pub fn open(root:&Path,count:u32,r:Rule,nc:bool,resume:bool)->io::Result<Self>{
    let path=active(root);
    if resume {if !path.exists(){return Err(invalid("No recoverable batch"))} repair(&path)?;} else {
       if path.exists(){return Err(invalid("Resume the existing batch first"))} if !(1..=10000).contains(&count){return Err(invalid("Invalid batch count"))}
       let seed=std::env::var("CARO_SELFPLAY_SEED").ok().and_then(|s|s.parse::<u64>().ok()).unwrap_or_else(crate::diversity::fresh_seed);
       let h=json!({"kind":"header","version":1,"engine":caro_engine::VERSION_FOR_CHECKPOINT,"run":crate::id(),"count":count,"seed":seed,"rule":format!("{r:?}"),"nc":nc});
       crate::storage::append_jsonl(&path,&h)?;
    }
    let header=records(&path)?.next().ok_or_else(||invalid("Missing header"))??;
    if header["kind"]!="header"||header["version"]!=1||header["engine"]!=caro_engine::VERSION_FOR_CHECKPOINT||header["count"].as_u64().filter(|n|(1..=10000).contains(n)).is_none()||header["seed"].as_u64().is_none(){return Err(invalid("Incompatible checkpoint"))}
    Ok(Self{header,path})
 }
 pub fn events(&self)->io::Result<impl Iterator<Item=io::Result<Value>>>{Ok(records(&self.path)?.skip(1))}
 pub fn push(&self,event:&Value)->io::Result<()>{crate::storage::append_jsonl(&self.path,event)}
 pub fn finish(self)->io::Result<()>{let run=self.header["run"].as_str().ok_or_else(||invalid("Missing run ID"))?;if !run.chars().all(|c|c.is_ascii_digit()||c=='-'){return Err(invalid("Invalid run ID"))}fs::rename(&self.path,self.path.with_file_name(format!("selfplay-{run}.jsonl")))}
}
/// Idempotent projection of journal events into daily JSONL files.
pub struct Projection{root:PathBuf,seen:caro_storage::disk_index::DiskIndex, loaded:std::collections::HashSet<PathBuf>}
impl Projection{
 pub fn new(root:&Path)->io::Result<Self>{Ok(Self{root:root.into(),seen:caro_storage::disk_index::DiskIndex::open(&root.join("checkpoints/projection-scratch.sqlite"))?,loaded:Default::default()})}
 fn write(&mut self,path:PathBuf,v:&Value,key:String,history:bool)->io::Result<()>{
   let scope=path.to_str().ok_or_else(||invalid("Non-UTF8 projection path"))?;
   if !self.loaded.contains(&path){
     match fs::File::open(&path){Ok(f)=>{for line in BufReader::new(f).split(b'\n'){let line=line?;if let Ok(v)=serde_json::from_slice::<Value>(&line){if let Some(k)=event_key(&v){self.seen.insert(scope,&k)?;}}}},Err(e) if e.kind()==io::ErrorKind::NotFound=>{},Err(e)=>return Err(e)}
     self.loaded.insert(path.clone());
   }
   if !self.seen.contains(scope,&key)?{if history{crate::storage::append(&path,v)?}else{crate::storage::append_jsonl(&path,v)?}self.seen.insert(scope,&key)?;}else{fs::OpenOptions::new().write(true).open(&path)?.sync_data()?;}Ok(())
 }
 pub fn apply(&mut self,e:&Value)->io::Result<()>{let v=&e["record"];let date=e["date"].as_str().filter(|s|chrono::NaiveDate::parse_from_str(s,"%Y-%m-%d").is_ok()).ok_or_else(||invalid("Invalid journal date"))?;let key=event_key(v).ok_or_else(||invalid("Missing event key"))?;
 match e["kind"].as_str(){Some("move")=>self.write(self.root.join("selfplay").join(date).join("moves.jsonl"),v,key,false),Some("match")=>{self.write(self.root.join("selfplay").join(date).join("matches.jsonl"),v,key.clone(),false)?;if v["reason"]=="board"{self.write(self.root.join("history").join(format!("{date}.jsonl")),v,key,true)?}Ok(())},_=>Err(invalid("Unknown journal event"))}
 }
}
fn event_key(v:&Value)->Option<String>{let id=v["match_id"].as_str()?;Some(format!("{}:{}",id,v["ply"].as_u64().map(|x|x.to_string()).unwrap_or_else(||"match".into())))}
#[cfg(test)]mod tests{use super::*;#[test]fn projection_is_idempotent(){let root=std::env::temp_dir().join(crate::id());let e=json!({"kind":"move","date":"2026-12-08","record":{"match_id":"a","ply":1}});Projection::new(&root).unwrap().apply(&e).unwrap();Projection::new(&root).unwrap().apply(&e).unwrap();assert_eq!(records(&root.join("selfplay/2026-12-08/moves.jsonl")).unwrap().count(),1);fs::remove_dir_all(root).unwrap();}}

#[cfg(test)]
mod recovery_tests {
 use super::*;
 #[test] fn torn_tail_repaired_without_losing_valid_records() {
  let dir=std::env::temp_dir().join(crate::id());fs::create_dir_all(&dir).unwrap();
  let path=dir.join("journal.jsonl");let original=b"{\"a\":1}\n{\"b\":2}\n{broken";
  fs::write(&path,original).unwrap();repair(&path).unwrap();
  assert_eq!(records(&path).unwrap().collect::<io::Result<Vec<_>>>().unwrap().len(),2);
  assert_eq!(fs::read(path.with_extension("torn.bak")).unwrap().as_slice(),original);
  fs::remove_dir_all(dir).unwrap();
 }
 #[test] fn complete_corrupt_line_is_not_discarded() {
  let dir=std::env::temp_dir().join(crate::id());fs::create_dir_all(&dir).unwrap();
  let path=dir.join("journal.jsonl");let original=b"{}\n{broken\n{}\n";
  fs::write(&path,original).unwrap();assert!(repair(&path).is_err());
  assert_eq!(fs::read(&path).unwrap().as_slice(),original);fs::remove_dir_all(dir).unwrap();
 }
}
