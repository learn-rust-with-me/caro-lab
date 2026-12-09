# Standalone SEAF SDK Cargo Workspace

Template only; no new GitHub repository is created by the phase-18 branch.
Choose a reviewed full commit SHA containing the SDK (not an AI-generated
candidate or a moving branch). On Linux, from the Caro Lab repository,
export the following tracked files into a fresh directory outside it.

    SEAF_COMMIT=REPLACE_WITH_REVIEWED_40_HEX_COMMIT
    DEST="$HOME/seaf-sdk-standalone"
    mkdir "$DEST"
    git archive --format=tar "$SEAF_COMMIT" Cargo.lock \
      crates/seaf-core crates/seaf-ai-provider crates/seaf-coding-agent \
      crates/seaf-sdk deploy/seaf-sdk-workspace docs/SEAF-SDK.md \
      > "$DEST/source.tar"
    tar -xf "$DEST/source.tar" -C "$DEST"
    cp "$DEST/deploy/seaf-sdk-workspace/Cargo.toml" "$DEST/Cargo.toml"
    mv "$DEST/Cargo.lock" "$DEST/Cargo.lock.parent"
    cp "$DEST/Cargo.lock.parent" "$DEST/Cargo.lock"
    cd "$DEST"

Execute each command only if the preceding one succeeds. Source archive
must come from the explicitly trusted repository and commit. Preserve
source.tar and Cargo.lock.parent as extraction evidence. The parent
lockfile contains unrelated Caro/Iced packages; it is not a final
standalone lockfile. In a trusted build environment with existing cached
dependencies, reconcile it using Cargo, then review the actual lock diff:

    cargo check --offline --workspace --all-targets
    diff -u Cargo.lock.parent Cargo.lock
    cargo test --locked --offline --workspace --all-targets
    cargo run --locked --offline -p seaf-sdk --example multi_app

The diff command may exit 1 for differences; inspect them. If dependencies
are missing, use the approved registry/network process and review
resolution/security before continuing; do not bypass locked CI. Preserve
the actual generated lockfile and its SHA-256, verify security/audit and
run Linux/Windows acceptance in the extracted workspace. Never assume
the extracted dependency graph or tests pass simply because parent CI
passes. The template requires Rust >=1.89 (dependency MSRV may be higher;
use the reviewed parent CI toolchain).

The workspace is headless, with reusable SDK API and domain-specific
implementation remnants in seaf-coding-agent. Further modularization,
separate repository setup, independent CI/CD/security, licensing, versioning,
documentation, and actual integration/acceptance are needed before
publishing. No GUI code, Caro engine source or AI Book Translator source
is required by these four Cargo manifests.
