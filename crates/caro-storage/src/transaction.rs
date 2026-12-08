//! Single-writer, replayable history commit. Caller holds project lock.
use super::{append,valid_record};
use serde_json::Value;
use std::{fs,io::{self,BufRead,BufReader,Write},path::Path};
fn invalid(msg:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,msg)}
fn target(root:&Path,v:&Value)->io::Result<std::path::PathBuf>{
    let date=v["date"].as_str().ok_or_else(||invalid("Missing date"))?;
    let b=date.as_bytes();
    if b.len()!=10 || b[4]!=b'-'||b[7]!=b'-'||b.iter().enumerate().any(|(i,c)|i!=4&&i!=7&&!c.is_ascii_digit()){return Err(invalid("Invalid date"));}
    if !valid_record(v)||v["match_id"].as_str().filter(|s|!s.is_empty()).is_none(){return Err(invalid("Invalid match"));}
    Ok(root.join("history").join(format!("{date}.jsonl")))
}
fn project(root:&Path,v:&Value)->io::Result<()> {
    let path=target(root,v)?;
    match fs::File::open(&path){
        Ok(f)=>for line in BufReader::new(f).split(b'\n'){
            let line=line?;
            if let Ok(old)=serde_json::from_slice::<Value>(&line){
                if old["match_id"]==v["match_id"] {
                    if &old==v {fs::OpenOptions::new().write(true).open(&path)?.sync_all()?;return Ok(())} else {return Err(invalid("Conflicting match ID"))}
                }
            }
        },
        Err(e) if e.kind()==io::ErrorKind::NotFound=>{},Err(e)=>return Err(e),
    }
    append(&path,v)
}
pub fn recover_history(root:&Path)->io::Result<()> {
    let pending=root.join("history-pending.json");
    let bytes=match fs::read(&pending){Ok(b)=>b,Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(()),Err(e)=>return Err(e)};
    let v:Value=serde_json::from_slice(&bytes).map_err(io::Error::other)?;
    project(root,&v)?;
    fs::remove_file(pending)
}
pub fn commit_history(root:&Path,v:&Value)->io::Result<()> {
    target(root,v)?;
    fs::create_dir_all(root)?;
    recover_history(root)?;
    let tmp=root.join("history-pending.tmp");
    let pending=root.join("history-pending.json");
    let mut f=fs::OpenOptions::new().create(true).truncate(true).write(true).open(&tmp)?;
    serde_json::to_writer(&mut f,v).map_err(io::Error::other)?;
    f.sync_all()?;drop(f);fs::rename(tmp,pending)?;
    recover_history(root)
}
#[cfg(test)] mod tests{
 use super::*;
 #[test]fn replay_is_idempotent(){let d=std::env::temp_dir().join(crate::test_id());fs::create_dir_all(&d).unwrap();let v=serde_json::json!({"date":"2026-12-08","match_id":"a","schema_version":1,"rule":"Free","winner":1,"reason":"board","moves":[0,30,1,32,2,34,3,36,4]});commit_history(&d,&v).unwrap();fs::write(d.join("history-pending.json"),serde_json::to_vec(&v).unwrap()).unwrap();recover_history(&d).unwrap();assert_eq!(crate::load(&d.join("history")).len(),1);assert_eq!(fs::read_to_string(target(&d,&v).unwrap()).unwrap().lines().count(),1);fs::remove_dir_all(d).unwrap();}
}
