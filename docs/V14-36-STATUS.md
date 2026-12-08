# V14.36 Build Stabilization — evidence candidate

Base: V14.35. No engine, rules, database schema, checkpoint format or dependency range changes. The application package is now 0.14.36; the title derives from Cargo metadata. Existing engine crate version is intentionally unchanged so stored opening metadata remains compatible.

## Implemented
- `rust-toolchain.toml`: pin Rust 1.100.1 with rustfmt and Clippy. This is a proposed build baseline, not a measured compatibility certification. See https://blog.rust-lang.org/releases/1.100.1.
- Cross-platform quality gate scripts with per-step logs, exit status, toolchain information, lockfile snapshot and optional separate engine/self-play benchmark CSV outputs. Default strict mode requires a lockfile, formatting and warning-free Clippy. Baseline mode reports formatting debt as WARN; it never reports strict acceptance. Both modes require successful locked metadata, build check, tests and Clippy execution.
- `--bootstrap` / `-Bootstrap` explicitly generates an initial missing lockfile, in baseline mode only. Existing lockfiles are not overwritten by the gate. No fabricated Cargo.lock is included.
- GitHub Actions uses one resolution artifact for Windows Server 2022 and Ubuntu 24.04; read-only permissions, no persisted checkout credentials, timeouts, artifacts on failures. Push/PR runs baseline; manually select strict and extended in workflow_dispatch. CI has not been executed here.
- `tests/production_smoke.rs`: isolated engine win, history commit and replay, catalog, review shape, paired openings, plan metadata and cancelled controlled search. Tests use temporary directories, not live data. A zero analysis budget checks replay shape only, not analysis accuracy.
- Root `reports/` and `data/benchmarks/` ignored; Cargo.lock remains trackable.

## Run on Windows (PowerShell, project root)

If no lockfile exists:
```
rustup toolchain install 1.100.1 --profile minimal --component rustfmt --component clippy
powershell -ExecutionPolicy Bypass -File scripts/quality-gate.ps1 -Baseline -Bootstrap
```
If upgrading with an existing V14.35 lockfile, refresh workspace package versions first (`cargo update --workspace`), review the lockfile diff, then run the baseline without Bootstrap. Keep the reviewed Cargo.lock in version control. Do not delete a working lockfile to resolve compiler errors.

When baseline build/test pass, run `cargo fmt --all`, address Clippy warnings and run:
```
powershell -ExecutionPolicy Bypass -File scripts/quality-gate.ps1 -Extended
```
Linux equivalents: `bash scripts/quality-gate.sh --baseline --bootstrap` then `bash scripts/quality-gate.sh --extended`. Linux needs native GUI development libraries (see CI). Logs are in `reports/quality-gate/<run>/` unless `CARO_GATE_REPORT_DIR` overrides the path. Extended runs also include the expensive parallel regression, engine benchmark and isolated self-play benchmark (2 games per worker configuration). This is not the 100-game production stress test. A passing non-extended strict gate skips benchmark steps; it does not establish performance acceptance.

## Status / blockers
- Actual Rust build, lockfile generation, rustfmt, Clippy, integration tests and benchmarks: **not executed**; container lacks Rust/Cargo and cannot resolve static.rust-lang.org. No build errors are claimed resolved.
- Bash gate control flow is tested with mock commands, not real compiler output. PowerShell is not installed; Windows script syntax/runtime remains unverified. CI YAML was parsed, not executed.
- Project license choice requires owner approval. Third-party license review and SBOM remain pending. Do not treat the existing asset license as the license for the whole project.
- Existing source has formatting debt. Strict release gate is intentionally blocked until actual formatting and lint remediation, real test results, lockfile review and manual acceptance.
- Next: finish V14.36 on a Rust-enabled machine, then V14.37 storage transactions, cross-log reconciliation and recovery tests. No production approval yet.
