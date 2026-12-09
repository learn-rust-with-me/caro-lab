//! Offline review of an externally signed release. No installer or signer.
use seaf_coding_agent::release::{self, Inputs};
use std::path::Path;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 9 {
        return Err("usage: release_verify STATE MANIFEST SIGNATURE_HEX_FILE PINNED_PUBLIC_KEY_HEX INSTALLED_ARTIFACT NEXT_ARTIFACT QUALITY_REPORT ACCEPTANCE_EVIDENCE CI_EVIDENCE".into());
    }
    let state = release::read_metadata(Path::new(&a[0]))?;
    let manifest = release::read_metadata(Path::new(&a[1]))?;
    let sig = release::read_metadata(Path::new(&a[2]))?;
    let quality = release::read_metadata(Path::new(&a[6]))?;
    let acceptance = release::read_metadata(Path::new(&a[7]))?;
    let ci = release::read_metadata(Path::new(&a[8]))?;
    let r = release::verify(Inputs {
        state: &state,
        manifest: &manifest,
        signature_hex: std::str::from_utf8(&sig)?.trim(),
        public_key_hex: &a[3],
        installed_artifact: Path::new(&a[4]),
        next_artifact: Path::new(&a[5]),
        quality_report: &quality,
        acceptance_evidence: &acceptance,
        ci_evidence: &ci,
    })?;
    println!("{}", serde_json::to_string_pretty(&r)?);
    Ok(())
}
