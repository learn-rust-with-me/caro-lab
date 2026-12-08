//! Create, verify or restore a manifest-backed offline backup.
use caro_storage::backup::{create_backup, restore_backup, verify_backup, BackupStats};
use std::{ffi::OsString, io, path::PathBuf};
fn usage() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput,
        "Usage: backup DEST | backup --backup DATA DEST | backup --verify BACKUP | backup --restore BACKUP NEW_DATA")
}
fn main() -> io::Result<()> {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let s: BackupStats = match args.as_slice() {
        [cmd, src, dest] if cmd == "--backup" => {
            create_backup(&PathBuf::from(src), &PathBuf::from(dest))?
        }
        [cmd, src] if cmd == "--verify" => verify_backup(&PathBuf::from(src))?,
        [cmd, src, dest] if cmd == "--restore" => {
            restore_backup(&PathBuf::from(src), &PathBuf::from(dest))?
        }
        [dest] if !dest.to_string_lossy().starts_with('-') => create_backup(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data"),
            &PathBuf::from(dest),
        )?,
        _ => return Err(usage()),
    };
    println!(
        "Complete: files={} directories={} bytes={}",
        s.files, s.directories, s.bytes
    );
    Ok(())
}
