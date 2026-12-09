//! Managed artifact slots, never launches or overwrites a live application.
#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use seaf_coding_agent::{
        release,
        rollback::{Policy, Store, Update},
    };
    use std::path::Path;
    let a: Vec<String> = std::env::args().skip(1).collect();
    let result=match(a.first().map(String::as_str),a.len()){
        (Some("init"),4)=>{
            let policy:Policy=serde_json::from_slice(&release::read_metadata(Path::new(&a[2]))?)?;
            Store::init(Path::new(&a[1]),policy,Path::new(&a[3]))?.status()
        }
        (Some("status"),2)=>Store::open(Path::new(&a[1]))?.status(),
        (Some("reconcile"),2)=>Store::open(Path::new(&a[1]))?.reconcile()?,
        (Some("resolve"),2)=>Store::open(Path::new(&a[1]))?.resolve()?,
        (Some("abort"),3)=>Store::open(Path::new(&a[1]))?.abort(&a[2])?,
        (Some("health"),4)=>{
            let raw=release::read_metadata(Path::new(&a[2]))?;
            let sig=release::read_metadata(Path::new(&a[3]))?;
            Store::open(Path::new(&a[1]))?.health(std::str::from_utf8(&raw)?,std::str::from_utf8(&sig)?.trim())?
        }
        (Some("ticket"),9)|(Some("begin"),10)=>{
            let mut s=Store::open(Path::new(&a[1]))?;
            let manifest=release::read_metadata(Path::new(&a[2]))?;
            let sig=release::read_metadata(Path::new(&a[3]))?;
            let quality=release::read_metadata(Path::new(&a[5]))?;
            let acceptance=release::read_metadata(Path::new(&a[6]))?;
            let ci=release::read_metadata(Path::new(&a[7]))?;
            let i=Update{manifest:&manifest,signature_hex:std::str::from_utf8(&sig)?.trim(),artifact:Path::new(&a[4]),
                quality_report:&quality,acceptance_evidence:&acceptance,ci_evidence:&ci,window_seconds:a[8].parse()?};
            if a[0]=="ticket"{s.ticket(&i)?}else{s.begin(&i,&a[9])?}
        }
        _=>return Err("usage: rollback_manager init NEW_STORE POLICY INITIAL_ARTIFACT | status STORE | reconcile STORE | resolve STORE | abort STORE TRIAL_HEAD | health STORE HEALTH_JSON SIGNATURE | ticket STORE MANIFEST SIGNATURE ARTIFACT QUALITY ACCEPTANCE CI WINDOW_SECONDS | begin [same arguments] TICKET_SHA".into())
    };
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
#[cfg(not(target_os = "linux"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Err("managed rollback store requires Linux local filesystem".into())
}
