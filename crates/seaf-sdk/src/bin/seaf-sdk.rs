//! Unified SDK entry point for registration, numeric observations and review.
use seaf_sdk::{read_metadata, Hub};
use std::path::Path;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let result=match(a.first().map(String::as_str),a.len()){
        (Some("--version"),1)=>{println!("seaf-sdk {}",seaf_sdk::VERSION);return Ok(());}
        (Some("init"),3)=>Hub::init(Path::new(&a[1]),&read_metadata(Path::new(&a[2]))?)?.status()?,
        (Some("status"),2)=>Hub::open(Path::new(&a[1]))?.status()?,
        (Some("observe"),3)=>Hub::open(Path::new(&a[1]))?.observe(&read_metadata(Path::new(&a[2]))?)?,
        (Some("ticket"),5)=>serde_json::to_value(Hub::open(Path::new(&a[1]))?.ticket(&a[2],&a[3],Path::new(&a[4]))?)?,
        (Some("session"),6)=>serde_json::to_value(Hub::open(Path::new(&a[1]))?.create_session(&a[2],&a[3],Path::new(&a[4]),&a[5])?)?,
        _=>return Err("usage: seaf-sdk --version | init NEW_HUB REGISTRY | status HUB | observe HUB OBSERVATION | ticket HUB APP SAMPLE EXPORT | session HUB APP SAMPLE EXPORT REVIEWED_TICKET_SHA".into())
    };
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
