//! One bounded tick, suitable for an operator-managed systemd timer.
#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use seaf_coding_agent::{
        release,
        scheduler::{self, Policy, Scheduler, MAX_TICK_SECONDS},
    };
    use std::{fs, path::Path, time::Duration};
    let a: Vec<String> = std::env::args().skip(1).collect();
    let v=match(a.first().map(String::as_str),a.len()){
        (Some("init"),3)=>{
            let p:Policy=serde_json::from_slice(&release::read_metadata(Path::new(&a[2]))?)?;
            Scheduler::init(Path::new(&a[1]),p)?.status()?
        }
        (Some("stop"),2)=>{
            scheduler::emergency_stop(&fs::canonicalize(&a[1])?)?;
            serde_json::json!({"emergency_stop":true,"in_flight_cancelled":false})
        }
        (Some("status"),2)=>Scheduler::open(&fs::canonicalize(&a[1])?)?.status()?,
        (Some("tick"),2)=>{
            let mut s=Scheduler::open(&fs::canonicalize(&a[1])?)?;
            let rt=tokio::runtime::Builder::new_current_thread().enable_all().build()?;
            rt.block_on(async {tokio::time::timeout(Duration::from_secs(MAX_TICK_SECONDS),s.tick()).await})??
        }
        _=>return Err("usage: evolution_scheduler init NEW_ROOT POLICY_JSON | status ROOT | tick ROOT | stop ROOT".into())
    };
    println!("{}", serde_json::to_string_pretty(&v)?);
    if v["faulted"] == true || !v["pending"].is_null() {
        std::process::exit(2);
    }
    Ok(())
}
#[cfg(not(target_os = "linux"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Err("continuous evolution scheduler requires Linux".into())
}
