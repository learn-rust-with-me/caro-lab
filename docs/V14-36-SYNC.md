# V14.36 source synchronization hotfix

This is a cumulative source overlay of the published V14.36 full archive. It includes every project source, asset, workspace manifest, CI workflow and test from that archive, excluding the data directory and local build/runtime files. No Rust implementation is changed relative to the V14.36 full archive.

The reported E0583/E0425/E0609/E0560/E0599 errors are consistent with applying the incremental V14.36 patch to an older base or not committing all required files. The four affected files are included.

Back up or commit your local changes, then extract this ZIP into the project root (where Cargo.toml already exists). Review the diff before committing. Do not delete your existing data or Cargo.lock. If Cargo.lock is absent, use the CI workspace-lock artifact or generate it with Cargo. Run cargo fmt --all and cargo check --locked --workspace --all-targets; rerun CI in baseline mode.

Validation: original archive CRC, four required file/API checks, simulation of V14.30 + incremental V14.36 patch then cumulative overlay, TOML parsing and workspace member paths. Rust compilation/tests not run in this environment. No live GitHub repository was inspected or modified.
