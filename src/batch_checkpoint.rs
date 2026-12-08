use std::{path::PathBuf, sync::OnceLock};

pub fn root() -> PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        if cfg!(test) {
            return std::env::temp_dir().join(format!("caro-ui-tests-{}", caro_selfplay::id()));
        }
        caro_storage::runtime_paths::data_dir().unwrap_or_else(|e| {
            eprintln!("Cannot resolve CARO LAB data directory: {e}");
            std::process::exit(1);
        })
    })
    .clone()
}

pub fn pending() -> bool {
    caro_selfplay::pending(&root())
}
