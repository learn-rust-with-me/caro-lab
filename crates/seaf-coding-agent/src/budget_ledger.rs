//! Persistent host-owned reservation ledger for Evolution CLI phases.
//! Estimated usage only; never a provider-enforced billing limit.
use crate::{sandbox, snapshot::hash};
use seaf_ai_provider::Budget;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const MAX_EVENTS: usize = 2049;
const MAX_EVENT_BYTES: usize = 4096;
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
fn check(b: bool, s: &'static str) -> Result<()> {
    if b {
        Ok(())
    } else {
        Err(Error::Invalid(s))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Units {
    pub calls: u64,
    pub tokens: u64,
    pub micro_usd: u64,
}
impl Units {
    const ZERO: Self = Self {
        calls: 0,
        tokens: 0,
        micro_usd: 0,
    };
    fn of(b: &Budget) -> Self {
        let r = b.remaining();
        Self {
            calls: r.calls,
            tokens: r.tokens,
            micro_usd: r.micro_usd,
        }
    }
    fn valid_limit(self) -> bool {
        self.calls > 0 && self.tokens > 0
    }
    fn sub(self, other: Self) -> Option<Self> {
        Some(Self {
            calls: self.calls.checked_sub(other.calls)?,
            tokens: self.tokens.checked_sub(other.tokens)?,
            micro_usd: self.micro_usd.checked_sub(other.micro_usd)?,
        })
    }
    fn add(self, other: Self) -> Option<Self> {
        Some(Self {
            calls: self.calls.checked_add(other.calls)?,
            tokens: self.tokens.checked_add(other.tokens)?,
            micro_usd: self.micro_usd.checked_add(other.micro_usd)?,
        })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pending {
    scope: String,
    hold: Units,
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Change {
    Init { limit: Units },
    Reserve { scope: String, hold: Units },
    Settle { refund: Units, uncertain: bool },
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    schema: u32,
    seq: usize,
    previous_sha256: Option<String>,
    change: Change,
}
fn event_path(root: &Path, i: usize) -> PathBuf {
    root.join(format!("event-{i:04}.json"))
}
fn scope_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_:".contains(&b))
}
fn sync_directory(p: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        File::open(p)?.sync_all()?;
    }
    #[cfg(not(unix))]
    {
        let _ = p;
    }
    Ok(())
}
fn read_event(p: &Path) -> Result<(Event, String)> {
    let m = fs::symlink_metadata(p)?;
    check(
        m.is_file() && m.len() <= MAX_EVENT_BYTES as u64,
        "event_file",
    )?;
    let f = File::open(p)?;
    check(f.metadata()?.is_file(), "event_not_regular")?;
    let mut s = String::new();
    f.take(MAX_EVENT_BYTES as u64 + 1).read_to_string(&mut s)?;
    check(s.len() <= MAX_EVENT_BYTES, "event_size")?;
    Ok((serde_json::from_str(&s)?, hash(&s)))
}
fn write_event(root: &Path, event: &Event) -> Result<String> {
    let text = serde_json::to_string(event)?;
    check(text.len() <= MAX_EVENT_BYTES, "event_size")?;
    let mut o = OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let mut f = o.open(event_path(root, event.seq))?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    sync_directory(root)?;
    Ok(hash(&text))
}
pub struct Ledger {
    root: PathBuf,
    limit: Units,
    remaining: Units,
    pending: Option<Pending>,
    frozen: bool,
    next: usize,
    head: String,
}
impl Ledger {
    /// A new ledger is an explicit operator budget allocation, not an automatic
    /// refill. Never replace an existing ledger or reset it after unknown usage.
    pub fn create(root: &Path, limit: Units) -> Result<Self> {
        check(limit.valid_limit(), "invalid_limit")?;
        let parent = fs::canonicalize(
            root.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        )?;
        let root = parent.join(root.file_name().ok_or(Error::Invalid("ledger_path"))?);
        sandbox::private_dir(&root).map_err(|_| Error::Invalid("create_ledger_directory"))?;
        sync_directory(&parent)?;
        let e = Event {
            schema: 1,
            seq: 0,
            previous_sha256: None,
            change: Change::Init { limit },
        };
        write_event(&root, &e)?;
        Self::open(&root)
    }

    pub fn open(root: &Path) -> Result<Self> {
        check(fs::symlink_metadata(root)?.is_dir(), "ledger_directory")?;
        let root = fs::canonicalize(root)?;
        let mut count = 0;
        for item in fs::read_dir(&root)? {
            let item = item?;
            count += 1;
            check(count <= MAX_EVENTS, "event_limit")?;
            let name = item
                .file_name()
                .into_string()
                .map_err(|_| Error::Invalid("event_name"))?;
            let i = name
                .strip_prefix("event-")
                .and_then(|s| s.strip_suffix(".json"))
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or(Error::Invalid("unexpected_ledger_file"))?;
            check(
                i < MAX_EVENTS && name == format!("event-{i:04}.json"),
                "event_name",
            )?;
        }
        check(count > 0, "empty_ledger")?;
        let mut l = Self {
            root,
            limit: Units::ZERO,
            remaining: Units::ZERO,
            pending: None,
            frozen: false,
            next: 0,
            head: String::new(),
        };
        for i in 0..count {
            let (e, sha) = read_event(&event_path(&l.root, i))?;
            let prev = if i == 0 { None } else { Some(l.head.as_str()) };
            check(
                e.schema == 1 && e.seq == i && e.previous_sha256.as_deref() == prev,
                "event_chain",
            )?;
            match e.change {
                Change::Init { limit } => {
                    check(i == 0 && limit.valid_limit(), "init_event")?;
                    l.limit = limit;
                    l.remaining = limit;
                }
                Change::Reserve { scope, hold } => {
                    check(
                        i > 0
                            && !l.frozen
                            && l.pending.is_none()
                            && scope_ok(&scope)
                            && hold.valid_limit(),
                        "reserve_event",
                    )?;
                    l.remaining = l
                        .remaining
                        .sub(hold)
                        .ok_or(Error::Invalid("budget_exhausted"))?;
                    l.pending = Some(Pending { scope, hold });
                }
                Change::Settle { refund, uncertain } => {
                    let p = l
                        .pending
                        .take()
                        .ok_or(Error::Invalid("settle_without_reservation"))?;
                    check(
                        i > 0
                            && !l.frozen
                            && p.hold.sub(refund).is_some()
                            && (!uncertain || refund == Units::ZERO),
                        "settle_event",
                    )?;
                    l.remaining = l
                        .remaining
                        .add(refund)
                        .ok_or(Error::Invalid("refund_overflow"))?;
                    check(l.limit.sub(l.remaining).is_some(), "refund_limit")?;
                    l.frozen = uncertain;
                }
            }
            l.head = sha;
            l.next = i + 1;
        }
        Ok(l)
    }

    pub fn status(&self) -> Value {
        json!({"schema":"seaf-budget-ledger/1","limit":self.limit,"remaining":self.remaining,
            "pending":self.pending,"frozen":self.frozen,"can_reserve":self.pending.is_none()&&!self.frozen&&self.remaining.valid_limit()&&self.next+1<MAX_EVENTS,
            "event_count":self.next,"head_sha256":self.head,"billing_cap_guaranteed":false})
    }

    /// Exactly one phase reservation across processes using this directory.
    /// create_new is the exclusive intent gate. Reserve both journal slots.
    pub fn reserve(&self, scope: &str, budget: Budget) -> Result<Reservation> {
        let hold = Units::of(&budget);
        check(
            scope_ok(scope) && hold.valid_limit() && !budget.blocked(),
            "invalid_reservation",
        )?;
        check(
            !self.frozen && self.pending.is_none() && self.next + 1 < MAX_EVENTS,
            "ledger_blocked",
        )?;
        check(self.remaining.sub(hold).is_some(), "budget_exhausted")?;
        let event = Event {
            schema: 1,
            seq: self.next,
            previous_sha256: Some(self.head.clone()),
            change: Change::Reserve {
                scope: scope.into(),
                hold,
            },
        };
        let head = write_event(&self.root, &event)?;
        Ok(Reservation {
            root: self.root.clone(),
            head,
            hold,
            budget,
        })
    }
}

/// A dropped/cancelled reservation is deliberately not refunded. The durable
/// pending event blocks the entire ledger; reconcile out of band.
pub struct Reservation {
    root: PathBuf,
    head: String,
    hold: Units,
    budget: Budget,
}
impl Reservation {
    pub fn budget_mut(&mut self) -> &mut Budget {
        &mut self.budget
    }
    pub fn finish(self) -> Result<Value> {
        let l = Ledger::open(&self.root)?;
        check(
            l.head == self.head
                && !l.frozen
                && l.pending.as_ref().is_some_and(|p| p.hold == self.hold),
            "reservation_changed",
        )?;
        let remaining = Units::of(&self.budget);
        check(self.hold.sub(remaining).is_some(), "invalid_remaining")?;
        // An uncertain request freezes the entire ledger and retains the
        // entire phase hold. No best-effort guess about the amount billed.
        let uncertain = self.budget.blocked();
        let refund = if uncertain { Units::ZERO } else { remaining };
        let event = Event {
            schema: 1,
            seq: l.next,
            previous_sha256: Some(l.head),
            change: Change::Settle { refund, uncertain },
        };
        write_event(&self.root, &event)?;
        Ok(Ledger::open(&self.root)?.status())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::TempDir;
    use seaf_ai_provider::{
        AiProvider, Error as ProviderError, Kind, MockProvider, Price, ProviderFuture, Request,
        Route, Router, Task,
    };
    fn limit() -> Units {
        Units {
            calls: 8,
            tokens: 30_000,
            micro_usd: 10_000,
        }
    }
    fn budget() -> Budget {
        Budget::new(4, 10_000, 5_000)
    }
    fn request() -> Request {
        Request {
            task: Task::Analyze,
            context: "synthetic test".into(),
            allow_external: false,
            input_token_allowance: 2048,
            max_output_tokens: 256,
        }
    }
    fn rt() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    }
    fn router(p: Box<dyn AiProvider>) -> Router {
        Router::new(vec![Route {
            task: Task::Analyze,
            provider: p,
            price: Price {
                input_per_million: 1_000_000,
                output_per_million: 1_000_000,
            },
        }])
        .unwrap()
    }
    struct Fail;
    impl AiProvider for Fail {
        fn kind(&self) -> Kind {
            Kind::Mock
        }
        fn complete<'a>(&'a self, _: &'a Request) -> ProviderFuture<'a> {
            Box::pin(async { Err(ProviderError::Transport) })
        }
    }
    #[test]
    fn known_usage_refunds_and_persists_across_sessions() {
        let d = TempDir::new();
        let root = d.0.join("ledger");
        let l = Ledger::create(&root, limit()).unwrap();
        let mut a = l.reserve("prepare:session-a", budget()).unwrap();
        let out = rt()
            .block_on(router(Box::new(MockProvider)).suggest(&request(), a.budget_mut()))
            .unwrap();
        let s = a.finish().unwrap();
        assert_eq!(s["remaining"]["calls"], 7);
        assert_eq!(
            s["remaining"]["tokens"],
            30_000 - out.usage.input - out.usage.output
        );
        assert_eq!(
            s["remaining"]["micro_usd"],
            10_000 - out.estimated_micro_usd
        );
        let l = Ledger::open(&root).unwrap();
        let a = l.reserve("implement:session-b", budget()).unwrap();
        assert_eq!(a.finish().unwrap()["remaining"], s["remaining"]);
    }
    #[test]
    fn abandoned_and_concurrent_reservations_fail_closed() {
        let d = TempDir::new();
        let root = d.0.join("ledger");
        let l = Ledger::create(&root, limit()).unwrap();
        let stale = Ledger::open(&root).unwrap();
        let a = l.reserve("phase:a", budget()).unwrap();
        assert!(stale.reserve("phase:b", budget()).is_err());
        drop(a);
        let l = Ledger::open(&root).unwrap();
        assert_eq!(l.status()["remaining"]["calls"], 4);
        assert!(l.reserve("phase:c", budget()).is_err());
        assert_eq!(l.status()["can_reserve"], false);
    }
    #[test]
    fn uncertain_usage_retains_full_hold_and_freezes() {
        let d = TempDir::new();
        let root = d.0.join("ledger");
        let l = Ledger::create(&root, limit()).unwrap();
        let mut a = l.reserve("phase:a", budget()).unwrap();
        assert!(rt()
            .block_on(router(Box::new(Fail)).suggest(&request(), a.budget_mut()))
            .is_err());
        let s = a.finish().unwrap();
        assert_eq!(s["remaining"]["calls"], 4);
        assert_eq!(s["remaining"]["micro_usd"], 5000);
        assert_eq!(s["frozen"], true);
        assert!(Ledger::open(&root)
            .unwrap()
            .reserve("phase:b", budget())
            .is_err());
    }
    #[test]
    fn exhausted_or_corrupt_ledger_is_not_reset() {
        let d = TempDir::new();
        let root = d.0.join("ledger");
        let l = Ledger::create(&root, limit()).unwrap();
        assert!(l.reserve("too-large", Budget::new(9, 100, 0)).is_err());
        assert!(Ledger::create(&root, limit()).is_err());
        let a = l.reserve("phase:a", budget()).unwrap();
        a.finish().unwrap();
        fs::write(event_path(&root, 1), "{}").unwrap();
        assert!(Ledger::open(&root).is_err());
    }
}
