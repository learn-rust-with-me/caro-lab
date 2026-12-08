//! Export audited, completed board-result self-play matches.
use std::{io, path::PathBuf};
fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let usage = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Usage: dataset_export DATA_DIR NEW_EXPORT_DIR",
        )
    };
    let root = PathBuf::from(args.next().ok_or_else(usage)?);
    let dest = PathBuf::from(args.next().ok_or_else(usage)?);
    if args.next().is_some() {
        return Err(usage());
    }
    let s = caro_storage::dataset_export::export(&root, &dest)?;
    println!(
        "Export complete: matches={} moves={} excluded_non_board={}",
        s.matches, s.moves, s.excluded_matches
    );
    Ok(())
}
