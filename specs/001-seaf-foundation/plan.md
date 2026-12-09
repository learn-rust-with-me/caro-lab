# Implementation plan

Use the existing caro-engine example target so the stable workspace dependencies and committed Cargo.lock remain unchanged. Extract an engine-independent evaluation module and an explicit Caro adapter; keep experiment data outside source control. The operator starts each bounded experiment and reviews the report. Future adapters can share the evaluator; extraction to a standalone Rust crate is deferred until a second application proves the interface.

## Quality
Existing workspace CI runs cargo check/test/clippy --locked --workspace --all-targets. Add focused tests for balanced colors, gate failures, sign-tail statistic, bounded profiles, legal deterministic disjoint openings, basic tactics, real level-one paired play and create-new evidence. A level-one smoke run is not evidence for strength improvement. Run level-three experiments on a controlled machine after CI; record exact source and independently verify replay, compare latency, add an external opponent and a reserved tactical suite before promotion.

## Security
No autonomous execution of generated code. No tokens, networking, shell, updater or source mutation. GitHub review and protected release workflow remain external controls. The operator-supplied source SHA is provenance, not attestation. A local report is not tamper-proof.
