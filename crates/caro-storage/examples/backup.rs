//! Offline backup and restore to a NEW directory, never overwrite live data.
use std::{fs,io,path::{Path,PathBuf}};
fn invalid(msg:&str)->io::Error {io::Error::new(io::ErrorKind::InvalidInput,msg)}
fn copy_tree(src:&Path,dst:&Path)->io::Result<()> {
    for entry in fs::read_dir(src)? {
        let e=entry?; let name=e.file_name();
        if name==".caro.lock" {continue;}
        let t=e.file_type()?; let target=dst.join(name);
        if t.is_dir(){fs::create_dir(&target)?;copy_tree(&e.path(),&target)?;}
        else if t.is_file(){fs::copy(e.path(),&target)?;fs::OpenOptions::new().write(true).open(target)?.sync_all()?;}
        else {return Err(invalid("Unsupported file type in backup"));}
    }
    Ok(())
}
fn copy_new(src:&Path,dest:&Path)->io::Result<PathBuf> {
    let src=src.canonicalize()?;
    let parent=dest.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new(".")).canonicalize()?;
    let dest=parent.join(dest.file_name().ok_or_else(||invalid("Invalid destination"))?);
    if dest.starts_with(&src) || dest.exists() {return Err(invalid("Destination must be new and outside source"));}
    let staging=parent.join(format!(".caro-copy-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    fs::create_dir(&staging)?;
    let result=(||{copy_tree(&src,&staging)?;if dest.exists(){return Err(invalid("Destination appeared during copy"));}fs::rename(&staging,&dest)?;Ok(dest)})();
    if result.is_err(){let _=fs::remove_dir_all(&staging);}result
}
fn main()->io::Result<()> {
    let mut args=std::env::args_os().skip(1);
    let first=args.next().ok_or_else(||invalid("Usage: backup DEST | backup --restore SOURCE NEW_DEST"))?;
    let (src,dest)=if first=="--restore" {
        (PathBuf::from(args.next().ok_or_else(||invalid("Missing backup source"))?),PathBuf::from(args.next().ok_or_else(||invalid("Missing new destination"))?))
    }else{(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data"),PathBuf::from(first))};
    if args.next().is_some(){return Err(invalid("Unexpected argument"));}
    if !src.is_dir(){return Err(invalid("Source directory does not exist"));}
    let _lock=caro_storage::lock_project(&src)?;
    let path=copy_new(&src,&dest)?;
    println!("Copy completed: {}",path.display()); Ok(())
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn copies_without_overwriting_or_copying_lock() {
        let root=std::env::temp_dir().join(format!("caro-backup-test-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(root.join("src/history")).unwrap();
        fs::write(root.join("src/history/test.jsonl"),b"test\n").unwrap();
        fs::write(root.join("src/.caro.lock"),b"").unwrap();
        let dest=root.join("backup");copy_new(&root.join("src"),&dest).unwrap();
        assert_eq!(fs::read(dest.join("history/test.jsonl")).unwrap(),b"test\n");
        assert!(!dest.join(".caro.lock").exists());
        assert!(copy_new(&root.join("src"),&dest).is_err());
        assert!(copy_new(&root.join("src"),&root.join("src/nested")).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
