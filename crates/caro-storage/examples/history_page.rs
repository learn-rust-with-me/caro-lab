use std::{io, path::PathBuf};
fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(args.next().unwrap_or_else(|| "data".into()));
    let before = args
        .next()
        .map(|v| v.parse::<i64>().map_err(io::Error::other))
        .transpose()?;
    let _lock = caro_storage::lock_project(&root)?;
    let catalog = caro_storage::history_index::HistoryIndex::rebuild(
        &root.join("checkpoints/history-catalog.sqlite"),
        &root.join("history"),
    )?;
    eprintln!("total={}", catalog.count()?);
    let page = catalog.page(before, 50)?;
    for (seq, v) in &page {
        println!("{}", serde_json::json!({"cursor":seq,"record":v}));
    }
    if let Some((seq, _)) = page.last() {
        eprintln!("next_cursor={seq}");
    }
    Ok(())
}
