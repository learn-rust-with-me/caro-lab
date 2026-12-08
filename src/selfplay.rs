use crate::engine::Rule;
use serde_json::Value;
use std::sync::{Arc,atomic::AtomicBool};
pub use caro_selfplay::id;
pub fn append(kind:&str,v:&Value)->std::io::Result<()>{let path=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/selfplay").join(chrono::Local::now().format("%Y-%m-%d").to_string());crate::storage::append_jsonl(&path.join(format!("{kind}.jsonl")),v)}
pub fn batch(count:u32,r:Rule,nc:bool,cancel:Arc<AtomicBool>,progress:Arc<Progress>,resume:bool)->(Vec<Value>,String){
 let result=caro_selfplay::run_batch(&crate::batch_checkpoint::root(),count,r,nc,&cancel,&progress.0,resume);
 let msg=match result{Ok(true)=>"Self-play completed; journal archived.".into(),Ok(false)=>"Self-play paused; checkpoint saved. Resume to continue.".into(),Err(e)=>format!("Self-play error: {e}. Journal retained for recovery.")};
 (crate::load(),msg)
}
#[derive(Default)]
pub struct Progress(caro_selfplay::Progress, Option<std::time::Instant>);
impl Progress {
 pub fn new(total:u32)->Self{Self(caro_selfplay::Progress::new(total),Some(std::time::Instant::now()))}
 pub fn view(&self)->iced::Element<'_,crate::Msg>{use iced::widget::{column,text,progress_bar};let s=self.0.snapshot();let elapsed=self.1.map(|t|t.elapsed().as_secs_f64()).unwrap_or(0.0);column![text(format!("{} / {} completed",s.completed,s.total)),progress_bar(0.0..=s.total.max(1) as f32,s.completed as f32),text(format!("Match {} | Ply {} | Duplicates {} | Workers {}",s.current,s.ply,s.duplicates,caro_selfplay::workers())),text(format!("Elapsed {:.0}s | New games / min {:.1}",elapsed, if elapsed>0.0 {s.completed.saturating_sub(s.recovered) as f64*60.0/elapsed}else{0.0}))].spacing(12).into()}
}
