use std::path::PathBuf;
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")
}
pub fn pending() -> bool {
    caro_selfplay::pending(&root())
}
