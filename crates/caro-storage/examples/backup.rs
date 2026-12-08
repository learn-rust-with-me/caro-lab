//! Offline backup, protected by the same exclusive lock as the desktop app.
use std::{fs,io,path::Path};
fn copy_tree(src:&Path,dst:&Path)->io::Result<()> {
    fs::create_dir(dst)?;
    for entry in fs::read_dir(src)? {
        let e=entry?; let name=e.file_name();
        if name==".caro.lock" {continue;}
        let t=e.file_type()?; let target=dst.join(name);
        if t.is_dir(){copy_tree(&e.path(),&target)?;}
        else if t.is_file(){fs::copy(e.path(),target)?;}
        else {return Err(io::Error::new(io::ErrorKind::InvalidData,"Unsupported file type in backup"));}
    }
    Ok(())
}
fn main()->io::Result<()> {
    let mut args=std::env::args_os().skip(1);
    let dest=std::path::PathBuf::from(args.next().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"Provide new backup directory outside data/"))?);
    let src=std::env::current_dir()?.join("data");
    let _lock=caro_storage::lock_project(&src)?;
    let parent=dest.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new(".")).canonicalize()?;
    let dest=parent.join(dest.file_name().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"Invalid destination"))?);
    if dest.starts_with(src.canonicalize()?) {return Err(io::Error::new(io::ErrorKind::InvalidInput,"Backup must be outside data/"));}
    copy_tree(&src,&dest)?;
    println!("Backup copied to {}",dest.display()); Ok(())
}
