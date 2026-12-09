//! Operator-only Git review ticket and local experimental commit.
#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use seaf_coding_agent::git_manager;
    use std::path::Path;
    let a: Vec<_> = std::env::args().skip(1).collect();
    let result=match(a.first().map(String::as_str),a.len()){
        (Some("ticket"),5)=>git_manager::ticket(Path::new(&a[1]),Path::new(&a[2]),Path::new(&a[3]),&a[4])?,
        (Some("commit"),7)=>git_manager::commit(Path::new(&a[1]),Path::new(&a[2]),Path::new(&a[3]),&a[4],&a[5],Path::new(&a[6]))?,
        _=>return Err("usage: git_manager ticket SESSION EXPORT TRUSTED_BARE_REPO SLUG | commit SESSION EXPORT TRUSTED_BARE_REPO SLUG REVIEWED_TICKET_SHA NEW_OUTPUT".into())
    };
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
#[cfg(not(target_os = "linux"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Err("local Git review manager currently requires Linux".into())
}
