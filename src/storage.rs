//! Daily JSONL history validation. Invalid records stay on disk for recovery.
use crate::{analysis,engine::{self,N}};
use serde_json::Value;
use std::{io::{self,Read,Seek,SeekFrom,Write},path::Path};

pub fn valid_record(v:&Value)->bool {
    if v.get("schema_version").is_some_and(|x|x.as_u64()!=Some(1)){return false;}
    let Some(r)=analysis::rule(v) else{return false};
    let Some(moves)=v["moves"].as_array() else{return false};
    let Some(winner)=v["winner"].as_u64().filter(|&w|w<=2) else{return false};
    if moves.len()>N*N{return false;}
    let nc=v["no_center"].as_bool().unwrap_or(false);
    let mut b=[0;N*N];let mut won=0;
    for (i,m) in moves.iter().enumerate(){let s=(i%2+1)as u8;let Some(p)=m.as_u64().and_then(|p|usize::try_from(p).ok()).filter(|&p|engine::legal_for(&b,p,s,r,nc))else{return false};
        if won!=0{return false;}b[p]=s;if engine::win(&b,p,s,r){won=s as u64;}}
    match v["reason"].as_str(){Some("board")=>if won!=0{winner==won}else{winner==0&&moves.len()==N*N},Some("timeout")=>won==0&&winner!=0,Some("cancelled"|"no_legal_move")=>false,_=>v.get("schema_version").is_none()&&(won==0||won==winner)}
}

pub fn load(dir:&Path)->Vec<Value>{
    let mut files:Vec<_>=std::fs::read_dir(dir).into_iter().flatten().filter_map(Result::ok).map(|e|e.path()).filter(|p|p.extension().and_then(|e|e.to_str())==Some("jsonl")).collect();files.sort();
    let mut out=Vec::new();let mut seen=std::collections::HashSet::new();
    for p in files{match std::fs::read_to_string(&p){Ok(content)=>for (i,line) in content.lines().enumerate(){if line.trim().is_empty(){continue;}match serde_json::from_str::<Value>(line){Ok(v) if valid_record(&v)=>{if let Some(id)=v["match_id"].as_str().filter(|s|!s.is_empty()){if !seen.insert(id.to_owned()){eprintln!("Duplicate match ID: {}:{}",p.display(),i+1);continue;}}out.push(v);},_=>eprintln!("Invalid history record preserved: {}:{}",p.display(),i+1)}},Err(e)=>eprintln!("History read {}: {e}",p.display())}}
    out
}
/// Exclusive project-wide lock. Keep the returned file open for the process lifetime.
/// Never delete the lock file: another process could be holding its inode.
pub fn lock_project(dir:&Path)->io::Result<std::fs::File>{
    std::fs::create_dir_all(dir)?;
    let file=std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(dir.join(".caro.lock"))?;
    fs2::FileExt::try_lock_exclusive(&file)?;
    Ok(file)
}
/// Single application writer; repair missing final newline without modifying old bytes.
pub fn append(path:&Path,v:&Value)->io::Result<()> {
    if !valid_record(v){return Err(io::Error::new(io::ErrorKind::InvalidData,"Invalid completed match"));}
    append_jsonl(path,v)
}
/// Also used for self-play move and incomplete-match logs.
pub fn append_jsonl(path:&Path,v:&Value)->io::Result<()> {
    if let Some(parent)=path.parent(){std::fs::create_dir_all(parent)?;}
    let mut f=std::fs::OpenOptions::new().create(true).read(true).append(true).open(path)?;
    let len=f.metadata()?.len();let mut bytes=Vec::new();
    if len>0{f.seek(SeekFrom::End(-1))?;let mut last=[0];f.read_exact(&mut last)?;if last[0]!=b'\n'{bytes.push(b'\n');}}
    serde_json::to_writer(&mut bytes,v).map_err(io::Error::other)?;bytes.push(b'\n');f.write_all(&bytes)?;f.sync_data()
}
#[cfg(test)]mod tests{use super::*;use serde_json::json;
fn valid()->Value{json!({"schema_version":1,"rule":"Free","winner":1,"reason":"board","moves":[0,30,1,32,2,34,3,36,4],"match_id":"a"})}
#[test]fn validates_terminal(){let mut v=valid();assert!(valid_record(&v));v["winner"]=json!(2);assert!(!valid_record(&v));v["winner"]=json!(1);v["moves"].as_array_mut().unwrap().push(json!(37));assert!(!valid_record(&v));}
#[test]fn preserves_corrupt_tail_and_deduplicates(){let d=std::env::temp_dir().join(crate::selfplay::id());std::fs::create_dir_all(&d).unwrap();let p=d.join("2026-12-08.jsonl");std::fs::write(&p,b"{broken").unwrap();append(&p,&valid()).unwrap();append(&p,&valid()).unwrap();assert_eq!(load(&d).len(),1);assert!(std::fs::read_to_string(&p).unwrap().starts_with("{broken\n"));std::fs::remove_dir_all(d).unwrap();}
}

#[cfg(test)] mod lock_tests {use super::*;
#[test] fn exclusive_lock_released_on_close(){let d=std::env::temp_dir().join(crate::selfplay::id());let a=lock_project(&d).unwrap();assert!(lock_project(&d).is_err());drop(a);let b=lock_project(&d).unwrap();drop(b);std::fs::remove_dir_all(d).unwrap();}
}

#[cfg(test)] mod integration_tests {use super::*;use serde_json::json;
#[test] fn engine_history_review_roundtrip(){let d=std::env::temp_dir().join(crate::selfplay::id());let p=d.join("2026-12-08.jsonl");let moves=[0,30,1,32,2,34,3,36,4];let mut b=[0;N*N];for (i,&pos) in moves.iter().enumerate(){let side=(i%2+1)as u8;assert!(engine::legal_for(&b,pos,side,engine::Rule::Free,false));b[pos]=side;assert_eq!(engine::win(&b,pos,side,engine::Rule::Free),i==8);}let v=json!({"schema_version":1,"rule":"Free","reason":"board","winner":1,"match_id":"integration","moves":moves});append(&p,&v).unwrap();let loaded=load(&d);assert_eq!(loaded,vec![v]);let review=crate::deep_review::run(&loaded[0],&std::sync::atomic::AtomicBool::new(false),1);assert_eq!(review.rows.len(),moves.len());assert!(review.warning.is_empty());std::fs::remove_dir_all(d).unwrap();}
#[test] fn selfplay_repairs_partial_line(){let d=std::env::temp_dir().join(crate::selfplay::id());std::fs::create_dir_all(&d).unwrap();let p=d.join("moves.jsonl");std::fs::write(&p,b"{broken").unwrap();append_jsonl(&p,&json!({"ply":1})).unwrap();assert_eq!(std::fs::read_to_string(&p).unwrap(),"{broken\n{\"ply\":1}\n");std::fs::remove_dir_all(d).unwrap();}
}
