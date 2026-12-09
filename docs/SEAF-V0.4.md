# SEAF v0.4.0 — Universal Application Adapter

This phase extracts a dependency-free Rust library, seaf-core, from the Caro
experiment code. The Caro example now calls its generic runner directly; the
production engine, rules, search algorithms, data history, and GUI remain unchanged.

## Architecture
- ApplicationAdapter: candidate validity and domain-defined stable case identity.
- CandidateGenerator: bounded, deterministic proposal list given only the champion.
- Evaluator: screen and paired measurements, returning domain-specific evidence.
- MemoryStore: record each completed trial and finalize the report; errors abort.
- PolicyEngine: independent holdout review blockers. No merge, promotion, or deploy API.

The runner validates nonempty splits, unique case identities, unique candidates,
and worst-case budget before executing evaluation. It trains on all screened
candidates, selects a single strictly better-than-neutral candidate in stable
order, and evaluates only that candidate on holdout. The evaluator and storage
implementations are trusted code. This is not a process sandbox or proof of
independent provenance. The runner's cap is paired trials, not time or RAM.

## Commands

```sh
cargo test --locked -p seaf-core --all-targets
cargo run --locked -p seaf-core --example text_normalizer
cargo test --locked -p caro-engine --example seaf
cargo run --locked --release -p caro-engine --example seaf -- registry init seaf-registry $(git rev-parse HEAD)
cargo run --locked --release -p caro-engine --example seaf -- registry learn seaf-registry 100 1 1 2 4 48 120 3
```

Text normalization uses deterministic synthetic fixtures to compare trimming,
whitespace collapse, and uppercasing. It proves a non-game adapter can reuse
the core interfaces; it does not measure translation quality or certify a
production improvement. The library has no external dependencies, AI providers,
or network access.

## Compatibility and evidence
The old Caro policy ID, report schema, paired journal field names, candidate order,
seed calculation, and audit rules remain unchanged. Caro's existing registry still
replays evidence and performs stronger final-board isolation before registered runs.
Use a new registry for a changed source revision as previously documented.
Caro's dev-dependency avoids linking SEAF into the production binary.
Cargo.lock adds only the local seaf-core package and the local dev-dependency edge;
the existing registry package versions/checksums are preserved. This local graph
edit requires confirmation by the real Cargo metadata --locked and workspace CI.

## Remaining
Verify exact v0.3 and v0.4 CI, then run independent level-three evaluation.
A future external application should supply an independently curated evaluator,
stable case identity, durable memory store, version-specific provenance, and
application-specific quality/resource policy. AI Book Translator is not changed.
No automatic deployment or general code-modification agent is implemented.
