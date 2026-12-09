//! Explicit host-owned shared budget ledger.
use seaf_coding_agent::budget_ledger::{Ledger, Units};
use std::path::Path;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let l = match (a.first().map(String::as_str), a.len()) {
        (Some("init"), 5) => Ledger::create(
            Path::new(&a[1]),
            Units {
                calls: a[2].parse()?,
                tokens: a[3].parse()?,
                micro_usd: a[4].parse()?,
            },
        )?,
        (Some("status"), 2) => Ledger::open(Path::new(&a[1]))?,
        _ => {
            return Err(
                "usage: budget_ledger init NEW_DIR CALLS TOKENS MICRO_USD | status DIR".into(),
            )
        }
    };
    println!("{}", serde_json::to_string_pretty(&l.status())?);
    Ok(())
}
