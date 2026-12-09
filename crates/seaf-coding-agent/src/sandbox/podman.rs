//! Linux-only local rootless Podman executor. All candidate commands are
//! constant host-owned scripts, never strings selected by the model.
use super::{Config, Error, Result, Step, StepResult};
use std::{
    fs::{self, File},
    path::Path,
    process::{Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

const PODMAN: &str = "/usr/bin/podman";
const SCRIPT: &str = r#"
set -eu
step="$1"
pkg="$2"
cpus="$3"
mem="$4"
pids="$5"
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
[ "$p" -gt 0 ] && [ "$p" -le "$pids" ] || exit 90
[ "$quota" -gt 0 ] && [ "$period" -gt 0 ] && [ "$quota" -le "$((cpus * period))" ] || exit 90
awk '$2=="/" && $4 ~ /(^|,)ro(,|$)/ {ok=1} END {exit !ok}' /proc/mounts
awk '$2=="/input" && $4 ~ /(^|,)ro(,|$)/ {ok=1} END {exit !ok}' /proc/mounts
for nic in /sys/class/net/*; do
  [ ! -e "$nic" ] || [ "$nic" = /sys/class/net/lo ] || exit 91
done
mkdir -p /work/project /work/home /work/cargo-home /work/target
cp -R /input/. /work/project/
cp -R /opt/seaf/cargo-home/. /work/cargo-home/
# Never execute generated commands, and never run a Cargo process on the host.
case "$step" in
  scan)
    cd /work
    cargo audit --no-fetch --no-yanked --db /opt/seaf/advisory-db --file /work/project/Cargo.lock
    cd /work/project
    cargo deny --locked --offline check --config /opt/seaf/deny.toml
    cd /work
    gitleaks dir /work/project --config /opt/seaf/gitleaks.toml --gitleaks-ignore-path /opt/seaf/gitleaksignore --ignore-gitleaks-allow --redact=100 --no-banner
    ;;
  build)
    cd /work/project
    cargo build --locked --offline -p "$pkg" --all-targets -j "$cpus"
    ;;
  test)
    cd /work/project
    cargo test --locked --offline -p "$pkg" --all-targets -j "$cpus" -- --test-threads=1
    ;;
  *) exit 92 ;;
esac
"#;

pub(crate) fn command() -> Command {
    let mut cmd = Command::new(PODMAN);
    cmd.env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LANG", "C")
        .current_dir("/")
        .arg("--remote=false")
        .stdin(Stdio::null());
    // Host runtime variables only; no provider credentials, proxy or arbitrary
    // container config overrides are passed from the launching process.
    for key in ["HOME", "XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS"] {
        if let Some(value) = std::env::var_os(key) {
            cmd.env(key, value);
        }
    }
    cmd
}

pub(crate) fn wait(cmd: &mut Command, seconds: u64) -> Result<Option<ExitStatus>> {
    let mut child = cmd.spawn()?;
    let deadline = Instant::now() + Duration::from_secs(seconds);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(Some(status)),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(100)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Ok(None);
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e.into());
            }
        }
    }
}

pub(crate) fn preflight(root: &Path) -> Result<()> {
    let path = root.join("runtime-info.txt");
    let f = File::options().write(true).create_new(true).open(&path)?;
    let mut cmd = command();
    cmd.args([
        "info",
        "--format",
        "{{.Host.Security.Rootless}} {{.Host.CgroupVersion}}",
    ])
    .stdout(Stdio::from(f))
    .stderr(Stdio::null());
    if !wait(&mut cmd, 30)?.is_some_and(|s| s.success()) {
        return Err(Error::Invalid("podman_info_failed"));
    }
    if fs::metadata(&path)?.len() > 256 || fs::read_to_string(path)?.trim() != "true v2" {
        return Err(Error::Invalid("rootless_cgroup_v2_required"));
    }
    Ok(())
}

fn args(config: &Config, input: &Path, name: &str, step: Step) -> Result<Vec<String>> {
    let input = input.to_str().ok_or(Error::Invalid("mount_path"))?;
    if !input.starts_with('/')
        || !input
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/._- ".contains(&b))
    {
        return Err(Error::Invalid("mount_path"));
    }
    let mem = u64::from(config.memory_mib) * 1_048_576;
    let fixed = [
        "run",
        "--rm",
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
        "--ulimit=nofile=1024:1024",
        "--env=HOME=/work/home",
        "--env=CARGO_HOME=/work/cargo-home",
        "--env=CARGO_TARGET_DIR=/work/target",
        "--env=CARGO_NET_OFFLINE=true",
        "--env=RUSTUP_HOME=/opt/seaf/rustup",
        "--env=TMPDIR=/tmp",
        "--env=PATH=/opt/seaf/bin:/usr/local/bin:/usr/bin:/bin",
        "--workdir=/work",
        "--entrypoint=/bin/sh",
    ];
    let mut args: Vec<String> = fixed.into_iter().map(str::to_owned).collect();
    args.extend([
        format!("--name={name}"),
        format!("--cpus={}", config.cpus),
        format!("--memory={mem}"),
        format!("--memory-swap={}", mem + 67_108_864),
        format!("--pids-limit={}", config.pids),
        format!("--timeout={}", config.seconds),
        format!(
            "--tmpfs=/work:rw,exec,nodev,nosuid,size={}m,mode=1777,notmpcopyup",
            config.memory_mib
        ),
        "--tmpfs=/tmp:rw,noexec,nodev,nosuid,size=64m,mode=1777,notmpcopyup".into(),
        format!("--volume={input}:/input:ro,nodev,nosuid,noexec"),
        config
            .image_id
            .strip_prefix("sha256:")
            .ok_or(Error::Invalid("image_id"))?
            .to_owned(),
        "-c".into(),
        SCRIPT.into(),
        "seaf".into(),
        step.name().into(),
        config.package.clone(),
        config.cpus.to_string(),
        mem.to_string(),
        config.pids.to_string(),
    ]);
    Ok(args)
}

pub(crate) fn execute(config: &Config, input: &Path, name: &str, step: Step) -> Result<StepResult> {
    let argv = args(config, input, name, step)?;
    let started = Instant::now();
    let mut cmd = command();
    // Do not relay untrusted terminal escapes, secret-like output, or
    // unbounded logs to the host. The report records actual process status.
    cmd.args(argv).stdout(Stdio::null()).stderr(Stdio::null());
    let result = wait(&mut cmd, config.seconds + 30);
    // Even after --rm, explicitly remove only this randomly named container.
    let mut cleanup = command();
    cleanup
        .args(["rm", "--force", "--ignore", name])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let clean = wait(&mut cleanup, 30).is_ok_and(|s| s.is_some_and(|s| s.success()));
    let status = result?;
    Ok(StepResult {
        step: step.name(),
        exit_code: status.as_ref().and_then(ExitStatus::code),
        timed_out: status.is_none(),
        cleanup_confirmed: clean,
        success: status.is_some_and(|s| s.success()) && clean,
        elapsed_ms: started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_isolation_and_no_network_or_writable_bind() {
        let c = Config {
            image_id: format!("sha256:{}", "a".repeat(64)),
            package: "caro-engine".into(),
            cpus: 2,
            memory_mib: 2048,
            pids: 128,
            seconds: 60,
        };
        let a = args(&c, Path::new("/tmp/seaf/baseline"), "seaf-test", Step::Test).unwrap();
        for x in [
            "--network=none",
            "--pull=never",
            "--userns=keep-id",
            "--read-only",
            "--cap-drop=all",
            "--security-opt=no-new-privileges",
            "--timeout=60",
            "--volume=/tmp/seaf/baseline:/input:ro,nodev,nosuid,noexec",
        ] {
            assert!(a.iter().any(|s| s == x), "{x}");
        }
        assert!(!a.iter().any(|s| s == "--privileged"));
        assert!(args(&c, Path::new("/tmp/a:/host"), "seaf-test", Step::Test).is_err());
        assert!(SCRIPT.contains("cargo test --locked --offline"));
        assert!(SCRIPT.contains("memory.max"));
        assert_eq!(SCRIPT.matches("|| exit 90").count(), 4);
    }
}
