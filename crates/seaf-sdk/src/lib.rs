//! SEAF SDK v0.18 — typed multi-application observation and review handoff.
//! Trusted host policy and local filesystem; no automatic implementation,
//! signing, deployment, remote mutation or arbitrary plugin execution.
#![forbid(unsafe_code)]

pub use seaf_ai_provider as providers;
#[cfg(target_os = "linux")]
pub use seaf_coding_agent::scheduler;
pub use seaf_coding_agent::{budget_ledger, evolution, sandbox, spec};
pub use seaf_core as experiment;

mod hub;
mod registry;
pub use hub::{read_metadata, Hub, Receipt, Ticket, TicketBody};
pub use registry::{Application, Direction, Measurement, Observation, Registry, Rule, Selection};

use ring::digest::{digest, SHA256};
use std::{fmt, io};
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Json(serde_json::Error),
    Invalid(&'static str),
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_METADATA: usize = 128 * 1024;
fn check(ok: bool, reason: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(reason))
    }
}
fn sha(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut s = String::with_capacity(64);
    for b in digest(&SHA256, bytes).as_ref() {
        write!(&mut s, "{b:02x}").expect("String write");
    }
    s
}
fn hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 48
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
