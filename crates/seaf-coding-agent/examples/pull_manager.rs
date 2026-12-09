#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use seaf_coding_agent::pull_manager::{self, GitHub, Inputs};
    use std::path::Path;
    let a: Vec<String> = std::env::args().skip(1).collect();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let api = GitHub::from_env()?;
    let v=match(a.first().map(String::as_str),a.len()){
        (Some("status"),3)=>rt.block_on(api.status(a[1].parse()?,&a[2]))?,
        (Some("ticket"),12)|(Some("create"),14)=>{
            let i=Inputs{session:Path::new(&a[1]),export:Path::new(&a[2]),repo:Path::new(&a[3]),slug:&a[4],
                commit:&a[5],base:&a[6],suite:Path::new(&a[7]),suite_sha:&a[8],evidence:Path::new(&a[9]),
                signature:Path::new(&a[10]),key:&a[11]};
            if a[0]=="ticket"{rt.block_on(pull_manager::ticket(&api,&i))?}
            else{rt.block_on(pull_manager::create(&api,&i,&a[12],Path::new(&a[13])))?}
        }
        _=>return Err("usage: pull_manager status PR SHA | ticket SESSION EXPORT BARE_REPO SLUG COMMIT BASE SUITE SUITE_SHA EVIDENCE SIGNATURE KEY | create [same arguments] TICKET_SHA NEW_OUTPUT".into())
    };
    println!("{}", serde_json::to_string_pretty(&v)?);
    Ok(())
}
#[cfg(not(target_os = "linux"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Err("PR manager requires Linux".into())
}
