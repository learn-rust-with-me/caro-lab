//! Shared unit-test-only subprocess harness. Never compiled into the application.
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};

const OWNED: &str = ".caro-crash-test-owned";
const READY: &str = "crash-ready";
pub(crate) struct Temp(pub(crate) PathBuf);
impl Temp {
    pub(crate) fn new() -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let d = std::env::temp_dir().join(format!(
            "caro-resilience-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&d).unwrap();
        fs::write(d.join(OWNED), b"test-only\n").unwrap();
        Self(d.canonicalize().unwrap())
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("Crash test evidence retained: {}", self.0.display());
        } else if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("Crash test cleanup {}: {e}", self.0.display());
        }
    }
}
pub(crate) fn child_case() -> Option<(PathBuf, String)> {
    let root = PathBuf::from(std::env::var_os("CARO_TEST_CRASH_DIR")?);
    let scenario = std::env::var("CARO_TEST_CRASH_SCENARIO").expect("missing child scenario");
    assert_eq!(
        root.parent(),
        Some(std::env::temp_dir().canonicalize().unwrap().as_path())
    );
    assert!(root
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("caro-resilience-"));
    assert_eq!(fs::read(root.join(OWNED)).unwrap(), b"test-only\n");
    Some((root, scenario))
}
pub(crate) fn hit(point: &str) {
    if std::env::var("CARO_TEST_CRASH_POINT").ok().as_deref() != Some(point) {
        return;
    }
    let (root, _) = child_case().expect("crash hook requires owned test root");
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(root.join(READY))
        .unwrap();
    f.write_all(point.as_bytes()).unwrap();
    f.sync_all().unwrap();
    drop(f);
    // Parent terminates us without unwinding. Avoid a forever-orphaned child.
    std::thread::sleep(Duration::from_secs(60));
    panic!("Crash-test parent did not terminate child");
}
struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
pub(crate) fn kill_at(root: &Path, test: &str, scenario: &str, point: &str) {
    assert!(!root.join(READY).exists());
    let mut child = ChildGuard(
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test, "--nocapture", "--test-threads=1"])
            .env("CARO_TEST_CRASH_DIR", root)
            .env("CARO_TEST_CRASH_SCENARIO", scenario)
            .env("CARO_TEST_CRASH_POINT", point)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap(),
    );
    let start = Instant::now();
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            panic!("Child exited before {point}: {status}");
        }
        if fs::read(root.join(READY)).ok().as_deref() == Some(point.as_bytes()) {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "Timed out waiting for {point}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    child.0.kill().expect("terminate test child");
    assert!(
        !child.0.wait().unwrap().success(),
        "Child must not exit normally"
    );
}

/// Serialize subprocess-based parent cases in the same test binary. Child
/// entrypoints do not acquire this guard. Prevent overlapping process launches
/// while another crash fixture is closing its own project lock.
pub(crate) fn parent_case_guard() -> MutexGuard<'static, ()> {
    static PARENT_CASE: Mutex<()> = Mutex::new(());
    PARENT_CASE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Only test fixtures with a known closed/killed writer use this bounded
/// retry. A transient OS lock conflict is not a data-integrity failure;
/// persistent lock conflicts and every other error still fail the test.
/// Production lock_project remains nonblocking and unchanged.
pub(crate) fn after_release<T>(mut operation: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let start = Instant::now();
    let mut retries = 0;
    loop {
        match operation() {
            Err(e)
                if e.kind() == io::ErrorKind::WouldBlock
                    && start.elapsed() < Duration::from_secs(2) =>
            {
                retries += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            result => {
                if retries != 0 {
                    eprintln!("CRASH_LOCK_RETRIES {retries}");
                }
                return result;
            }
        }
    }
}

#[test]
fn after_release_retries_only_transient_lock_conflicts() {
    let mut attempts = 0;
    let result = after_release(|| {
        attempts += 1;
        if attempts == 1 {
            Err(io::Error::from(io::ErrorKind::WouldBlock))
        } else {
            Ok(42)
        }
    });
    assert_eq!(result.unwrap(), 42);
    assert_eq!(attempts, 2);

    let mut attempts = 0;
    let result = after_release(|| {
        attempts += 1;
        Err::<(), _>(io::Error::from(io::ErrorKind::InvalidData))
    });
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
    assert_eq!(attempts, 1);
}
