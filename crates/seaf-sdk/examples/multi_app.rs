//! Synthetic policy-selection demo only. No repository or AI access.
use seaf_sdk::{Observation, Registry};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let r = Registry::parse(include_bytes!("fixtures/registry.json"))?;
    for raw in [
        include_bytes!("fixtures/caro-observation.json").as_slice(),
        include_bytes!("fixtures/translator-observation.json").as_slice(),
    ] {
        let o = Observation::parse(raw, &r)?;
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "application":o.application,"selection":r.select(&o)?,
                "synthetic":true,"source_revision_verified":false,"ai_called":false,"release_eligible":false
            }))?
        );
    }
    Ok(())
}
