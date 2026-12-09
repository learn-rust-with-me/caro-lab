//! Linux rootless Podman match adapter. Run in a dedicated disposable VM.
//! Trust host, Podman, image and artifact provenance; no host execution.
use super::{run, Player, RunLimits, Worker};
use crate::{
    quality::{self, check, sha256, Binding, Error, Result},
    sandbox::{self, podman, Config},
};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{json, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::Stdio,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const MAX_BINARY: usize = 64 * 1024 * 1024;
const PREFLIGHT: &str = r#"
set -eu
mem="$1"
[ "$(id -u)" -ne 0 ]
grep -Eq '^NoNewPrivs:[[:space:]]+1$' /proc/self/status
grep -Eq '^CapEff:[[:space:]]+0000000000000000$' /proc/self/status
grep -Eq '^Seccomp:[[:space:]]+2$' /proc/self/status
read -r m < /sys/fs/cgroup/memory.max
read -r swap < /sys/fs/cgroup/memory.swap.max
read -r p < /sys/fs/cgroup/pids.max
read -r quota period < /sys/fs/cgroup/cpu.max
[ "$m" -gt 0 ] && [ "$m" -le "$mem" ] || exit 90
[ "$swap" -ge 0 ] && [ "$swap" -le 67108864 ] || exit 90
[ "$p" -gt 0 ] && [ "$p" -le 64 ] || exit 90
[ "$quota" -gt 0 ] && [ "$period" -gt 0 ] && [ "$quota" -le "$period" ] || exit 90
awk '$2=="/" && $4 ~ /(^|,)ro(,|$)/ {ok=1} END {exit !ok}' /proc/mounts
awk '$2=="/input" && $4 ~ /(^|,)ro(,|$)/ {ok=1} END {exit !ok}' /proc/mounts
for nic in /sys/class/net/*; do
  [ ! -e "$nic" ] || [ "$nic" = /sys/class/net/lo ] || exit 91
done
cp /input/worker /work/worker
chmod 500 /work/worker
exec /work/worker
"#;
fn map<T>(r: sandbox::Result<T>) -> Result<T> {
    r.map_err(|_| Error::Invalid("sandbox_runtime_error"))
}
fn new_file(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}
fn save(path: &Path, v: &Value) -> Result<()> {
    let mut f = new_file(path)?;
    f.write_all(&serde_json::to_vec(v)?)?;
    f.sync_all()?;
    File::open(path.parent().ok_or(Error::Invalid("output_parent"))?)?.sync_all()?;
    Ok(())
}
fn stage(source: &Path, dest: &Path, expected: &str) -> Result<String> {
    let m = fs::symlink_metadata(source)?;
    check(m.is_file() && m.len() <= MAX_BINARY as u64, "worker_file")?;
    let f = File::open(source)?;
    check(f.metadata()?.is_file(), "worker_not_regular")?;
    let mut b = Vec::new();
    f.take(MAX_BINARY as u64 + 1).read_to_end(&mut b)?;
    check(
        b.len() <= MAX_BINARY && b.starts_with(b"\x7fELF") && sha256(&b) == expected,
        "worker_hash_or_format",
    )?;
    map(sandbox::private_dir(dest))?;
    let mut f = new_file(&dest.join("worker"))?;
    f.write_all(&b)?;
    f.sync_all()?;
    Ok(sha256(&b))
}
fn name() -> Result<String> {
    let mut b = [0u8; 16];
    SystemRandom::new()
        .fill(&mut b)
        .map_err(|_| Error::Invalid("randomness"))?;
    Ok(format!(
        "seaf-match-{}",
        b.iter().map(|x| format!("{x:02x}")).collect::<String>()
    ))
}
fn args(image: &str, input: &Path, name: &str, memory: u32, seconds: u64) -> Result<Vec<String>> {
    let path = input.to_str().ok_or(Error::Invalid("worker_mount_path"))?;
    check(
        path.starts_with('/')
            && path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/._- ".contains(&b)),
        "worker_mount_path",
    )?;
    let mem = u64::from(memory) * 1_048_576;
    let mut a: Vec<String> = [
        "run",
        "--rm",
        "--interactive",
        "--pull=never",
        "--network=none",
        "--userns=keep-id",
        "--read-only",
        "--read-only-tmpfs=false",
        "--cap-drop=all",
        "--security-opt=no-new-privileges",
        "--cgroups=enabled",
        "--cgroupns=private",
        "--pid=private",
        "--ipc=private",
        "--uts=private",
        "--http-proxy=false",
        "--env-host=false",
        "--image-volume=ignore",
        "--no-healthcheck",
        "--systemd=false",
        "--log-driver=none",
        "--ulimit=core=0:0",
        "--ulimit=nofile=256:256",
        "--cpus=1",
        "--pids-limit=64",
        "--env=HOME=/work",
        "--env=PATH=/usr/bin:/bin",
        "--env=TMPDIR=/tmp",
        "--workdir=/work",
        "--entrypoint=/bin/sh",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    a.extend([
        format!("--name={name}"),
        format!("--timeout={seconds}"),
        format!("--memory={mem}"),
        format!("--memory-swap={}", mem + 67_108_864),
        "--tmpfs=/work:rw,exec,nodev,nosuid,size=128m,mode=1777,notmpcopyup".into(),
        "--tmpfs=/tmp:rw,noexec,nodev,nosuid,size=16m,mode=1777,notmpcopyup".into(),
        format!("--volume={path}:/input:ro,nodev,nosuid,noexec"),
        image
            .strip_prefix("sha256:")
            .ok_or(Error::Invalid("image_id"))?
            .to_owned(),
        "-c".into(),
        PREFLIGHT.into(),
        "seaf".into(),
        mem.to_string(),
    ]);
    Ok(a)
}
struct PodmanWorker {
    image: String,
    paths: [PathBuf; 2],
    root: PathBuf,
    memory: u32,
    seconds: u64,
    index: u64,
    prefix: String,
}
impl Worker for PodmanWorker {
    fn next(&mut self, player: Player, request: &[u8], deadline: Instant) -> Result<Vec<u8>> {
        check(
            request.len() <= 4096 && Instant::now() < deadline,
            "worker_request",
        )?;
        let i = usize::from(player == Player::Candidate);
        let name = format!("{}-{}", self.prefix, self.index);
        self.index += 1;
        let remaining = deadline.saturating_duration_since(Instant::now()).as_secs();
        let seconds = self.seconds.min(remaining);
        check(seconds > 0, "benchmark_deadline")?;
        let argv = args(&self.image, &self.paths[i], &name, self.memory, seconds)?;
        // One durable active-name record for crash investigation per request.
        // Completed records are removed only after exact-name cleanup.
        let active = self.root.join("active.json");
        save(
            &active,
            &json!({"container":name,"request":self.index,"player":i}),
        )?;
        let mut cmd = podman::command();
        cmd.args(argv)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = cmd.spawn()?;
        let mut stdin = child.stdin.take().expect("piped stdin");
        let input = request.to_vec();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(stdin.write_all(&input));
        });
        let stdout = child.stdout.take().expect("piped stdout");
        let (otx, orx) = mpsc::channel();
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let result = stdout.take(257).read_to_end(&mut bytes).map(|_| bytes);
            let _ = otx.send(result);
        });
        let limit = deadline.min(Instant::now() + Duration::from_secs(seconds + 5));
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break Some(s),
                Ok(None) if Instant::now() < limit => thread::sleep(Duration::from_millis(20)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
            }
        };
        let mut cleanup = podman::command();
        cleanup
            .args(["rm", "--force", "--ignore", &name])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let cleaned = map(podman::wait(&mut cleanup, 30))?.is_some_and(|s| s.success());
        check(cleaned, "worker_cleanup_failed")?;
        fs::remove_file(active)?;
        File::open(&self.root)?.sync_all()?;
        check(
            status.is_some_and(|s| s.success()),
            "worker_failed_or_timeout",
        )?;
        rx.recv_timeout(Duration::from_secs(1))
            .map_err(|_| Error::Invalid("worker_input_timeout"))??;
        let bytes = orx
            .recv_timeout(Duration::from_secs(1))
            .map_err(|_| Error::Invalid("worker_output_timeout"))??;
        check(bytes.len() <= 256, "worker_output_limit")?;
        Ok(bytes)
    }
}
pub struct Inputs<'a> {
    pub suite: &'a Path,
    pub suite_sha: &'a str,
    pub binding: &'a Path,
    pub baseline: &'a Path,
    pub baseline_sha: &'a str,
    pub candidate: &'a Path,
    pub candidate_sha: &'a str,
    pub image: &'a str,
    pub output: &'a Path,
    pub memory: u32,
    pub seconds_per_move: u64,
    pub total_seconds: u64,
    pub max_requests: u64,
}
/// Explicitly selected binary hashes and suite are mandatory. The evaluator
/// operator must separately establish binary-to-source provenance.
pub fn execute(i: Inputs<'_>) -> Result<Value> {
    let suite = quality::read_bounded(i.suite)?;
    let binding: Binding = serde_json::from_slice(&quality::read_bounded(i.binding)?)?;
    binding.validate()?;
    super::super::parse_suite(&suite, i.suite_sha)?;
    check(
        i.baseline_sha != i.candidate_sha
            && super::super::hex(i.baseline_sha, 64)
            && super::super::hex(i.candidate_sha, 64),
        "worker_hashes",
    )?;
    let cfg = Config {
        image_id: i.image.into(),
        package: "caro-engine".into(),
        cpus: 1,
        memory_mib: i.memory,
        pids: 64,
        seconds: 30,
    };
    map(cfg.validate())?;
    check(
        (5..=120).contains(&i.seconds_per_move)
            && (60..=86_400).contains(&i.total_seconds)
            && (64..=60_000).contains(&i.max_requests),
        "benchmark_limits",
    )?;
    map(sandbox::private_dir(i.output))?;
    let root = fs::canonicalize(i.output)?;
    let paths = [root.join("baseline"), root.join("candidate")];
    let hashes = [
        stage(i.baseline, &paths[0], i.baseline_sha)?,
        stage(i.candidate, &paths[1], i.candidate_sha)?,
    ];
    let prefix = name()?;
    // Validate mount syntax before running any candidate.
    args(i.image, &paths[0], &prefix, i.memory, i.seconds_per_move)?;
    args(i.image, &paths[1], &prefix, i.memory, i.seconds_per_move)?;
    save(
        &root.join("manifest.json"),
        &json!({"schema":"seaf-match-run/1","binding":binding,
        "suite_sha256":i.suite_sha,"image_id":i.image,"worker_sha256":hashes,"container_prefix":prefix,
        "memory_mib":i.memory,"seconds_per_move":i.seconds_per_move,"total_seconds":i.total_seconds,
        "max_requests":i.max_requests,"binary_provenance_verified":false,"release_eligible":false}),
    )?;
    map(podman::preflight(&root))?;
    let mut worker = PodmanWorker {
        image: i.image.into(),
        paths,
        root: root.clone(),
        memory: i.memory,
        seconds: i.seconds_per_move,
        index: 0,
        prefix,
    };
    let mut journal = new_file(&root.join("pairs.jsonl"))?;
    let limits = RunLimits {
        deadline: Instant::now() + Duration::from_secs(i.total_seconds),
        max_requests: i.max_requests,
    };
    let result = run(
        &mut worker,
        &suite,
        i.suite_sha,
        &binding,
        hashes,
        limits,
        |index, pair| {
            serde_json::to_writer(&mut journal, &json!({"index":index,"pair":pair}))?;
            journal.write_all(b"\n")?;
            journal.sync_all()?;
            Ok(())
        },
    )?;
    save(&root.join("matches.json"), &result)?;
    save(
        &root.join("COMPLETE"),
        &json!({"matches_sha256":sha256(&fs::read(root.join("matches.json"))?),"release_eligible":false}),
    )?;
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_arguments() {
        let a = args(
            &format!("sha256:{}", "a".repeat(64)),
            Path::new("/tmp/worker"),
            "seaf-test",
            512,
            15,
        )
        .unwrap();
        for x in [
            "--network=none",
            "--pull=never",
            "--read-only",
            "--cap-drop=all",
            "--cpus=1",
            "--pids-limit=64",
            "--volume=/tmp/worker:/input:ro,nodev,nosuid,noexec",
        ] {
            assert!(a.iter().any(|v| v == x));
        }
        assert!(!a.iter().any(|x| x == "--privileged"));
        assert!(args("sha256:x", Path::new("/tmp/x:/host"), "n", 512, 15).is_err());
    }
}
