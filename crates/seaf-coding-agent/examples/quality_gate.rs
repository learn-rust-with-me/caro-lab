//! Independent signed quality evidence check. No benchmark execution here.
use seaf_coding_agent::quality;
use std::path::Path;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn main() -> Result<()> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    match(a.first().map(String::as_str),a.len()){
        (Some("suite-check"),2)=>{
            println!("{}",serde_json::to_string_pretty(&quality::inspect_suite(&quality::read_bounded(Path::new(&a[1]))?)?)?);
        }
        #[cfg(target_os="linux")]
        (Some("binding"),6)=>{
            let b=seaf_coding_agent::git_manager::quality_binding(Path::new(&a[1]),Path::new(&a[2]),
                Path::new(&a[3]),&a[4],&a[5])?;
            println!("{}",serde_json::to_string_pretty(&b)?);
        }
        #[cfg(target_os="linux")]
        (Some("evaluate"),11)=>{
            let b=seaf_coding_agent::git_manager::quality_binding(Path::new(&a[1]),Path::new(&a[2]),
                Path::new(&a[3]),&a[4],&a[5])?;
            let suite=quality::read_bounded(Path::new(&a[6]))?;
            let evidence=quality::read_bounded(Path::new(&a[8]))?;
            let sig=quality::read_bounded(Path::new(&a[9]))?;
            let report=quality::evaluate(&b,&suite,&a[7],&evidence,std::str::from_utf8(&sig)?.trim(),&a[10])?;
            let passed=report.blockers.is_empty();
            println!("{}",serde_json::to_string_pretty(&report)?);
            if !passed{std::process::exit(2);}
        }
        _=>return Err("usage: quality_gate suite-check SUITE | binding SESSION EXPORT BARE_REPO SLUG CANDIDATE_COMMIT | evaluate SESSION EXPORT BARE_REPO SLUG CANDIDATE_COMMIT SUITE REVIEWED_SUITE_SHA EVIDENCE SIGNATURE_HEX_FILE PINNED_PUBLIC_KEY_HEX (binding/evaluate require Linux)".into())
    }
    Ok(())
}
