//! Read-only audit of daily history and self-play projections; scratch index lives in temp.
use caro_storage::{disk_index::DiskIndex, valid_record};
use serde_json::Value;
use std::{fs,io::{self,BufRead,BufReader,Read},path::{Path,PathBuf}};
const MAX_LINE:u64=1024*1024;
#[derive(Default,Debug)]
struct Counts { valid:u64, invalid:u64, duplicates:u64 }
fn scan(path:&Path, kind:&str, index:&DiskIndex, c:&mut Counts)->io::Result<()> {
    let mut reader=BufReader::new(fs::File::open(path)?);
    let mut line=Vec::new(); let mut n=0u64;
    loop {
        line.clear(); let bytes=(&mut reader).take(MAX_LINE+1).read_until(b'\n',&mut line)?;
        if bytes==0 {break;} n+=1;
        if bytes as u64>MAX_LINE {return Err(io::Error::new(io::ErrorKind::InvalidData,format!("Oversized line: {}:{}",path.display(),n)));}
        if line.iter().all(|x|x.is_ascii_whitespace()){continue;}
        let parsed=serde_json::from_slice::<Value>(&line);
        let valid=parsed.ok().filter(|v| {
            if v["match_id"].as_str().filter(|s|!s.is_empty()).is_none(){return false;}
            match kind {
                "moves"=>v["ply"].as_u64().is_some_and(|p|(1..=225).contains(&p)&&v["side"].as_u64()==Some((p-1)%2+1))&&v["pos"].as_u64().is_some_and(|p|p<225),
                "matches" if v["reason"]=="no_legal_move"=>no_legal_move(v),
                _=>valid_record(v),
            }
        });
        if let Some(v)=valid {
            let key=if kind=="moves"{format!("{}:{}",v["match_id"].as_str().unwrap(),v["ply"])}else{v["match_id"].as_str().unwrap().to_owned()};
            if index.insert(kind,&key)? {c.valid+=1;}else{c.duplicates+=1;eprintln!("Duplicate {kind}: {}:{}",path.display(),n);}
        }else{c.invalid+=1;eprintln!("Invalid {kind}: {}:{}",path.display(),n);}
    }
    Ok(())
}
fn no_legal_move(v:&Value)->bool {
    let Some(rule)=caro_core::parse_rule(v["rule"].as_str().unwrap_or(""))else{return false};
    let Some(moves)=v["moves"].as_array()else{return false};
    if v["winner"].as_u64()!=Some(0)||moves.len()>=225{return false;}
    let nc=v["no_center"].as_bool().unwrap_or(false);let mut b=[0;225];
    for (i,m) in moves.iter().enumerate(){let s=(i%2+1) as u8;let Some(p)=m.as_u64().filter(|&p|p<225)else{return false};let p=p as usize;if !caro_core::legal_for(&b,p,s,rule,nc){return false;}b[p]=s;if caro_core::win(&b,p,s,rule){return false;}}
    !(0..225).any(|p|caro_core::legal_for(&b,p,(moves.len()%2+1)as u8,rule,nc))
}
fn entries(dir:&Path)->io::Result<Vec<PathBuf>>{
    match fs::read_dir(dir){Ok(e)=>e.map(|x|x.map(|x|x.path())).collect(),Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(vec![]),Err(e)=>Err(e)}
}
fn main()->io::Result<()> {
    let root=std::env::args_os().nth(1).map(PathBuf::from).ok_or_else(||io::Error::other("Usage: dataset_audit <data directory>"))?;
    if !root.is_dir(){return Err(io::Error::other("Data directory does not exist"));}
    let _lock=caro_storage::lock_project(&root)?;
    let scratch=std::env::temp_dir().join(format!("caro-audit-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    fs::create_dir(&scratch)?;
    let result=(||->io::Result<()> {
        let index=DiskIndex::open(&scratch.join("audit.sqlite"))?;
        let mut counts=[Counts::default(),Counts::default(),Counts::default()];
        for p in entries(&root.join("history"))? {if p.extension().and_then(|s|s.to_str())==Some("jsonl"){scan(&p,"history",&index,&mut counts[0])?;}}
        for d in entries(&root.join("selfplay"))? {if !d.is_dir(){continue;} for (i,k) in [(1,"moves"),(2,"matches")] {let p=d.join(format!("{k}.jsonl"));match fs::metadata(&p){Ok(_) => scan(&p,k,&index,&mut counts[i])?,Err(e) if e.kind()==io::ErrorKind::NotFound=>{},Err(e)=>return Err(e)}}}
        index.flush()?;
        for (kind,c) in ["history","moves","matches"].iter().zip(counts.iter()){println!("{kind}: valid={} invalid={} duplicate={}",c.valid,c.invalid,c.duplicates);}
        if counts.iter().any(|c|c.invalid>0||c.duplicates>0){return Err(io::Error::other("Dataset contains invalid or duplicate records; source files retained"));}
        Ok(())
    })();
    let cleanup=fs::remove_dir_all(&scratch);result.and(cleanup)
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn rejects_invalid_and_duplicate_moves(){
  let d=std::env::temp_dir().join(format!("caro-audit-test-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&d).unwrap();
  let p=d.join("moves.jsonl");fs::write(&p,"{\"match_id\":\"a\",\"ply\":1,\"side\":1,\"pos\":112}\n{\"match_id\":\"a\",\"ply\":1,\"side\":1,\"pos\":112}\n{\"match_id\":\"a\",\"ply\":2,\"side\":1,\"pos\":225}\n").unwrap();
  {let index=DiskIndex::open(&d.join("audit.sqlite")).unwrap();let mut c=Counts::default();scan(&p,"moves",&index,&mut c).unwrap();assert_eq!((c.valid,c.invalid,c.duplicates),(1,1,1));}
  fs::remove_dir_all(d).unwrap();
 }
}
