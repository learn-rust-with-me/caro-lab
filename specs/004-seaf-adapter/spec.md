# SEAF v0.4.0 — reusable application adapter

- Introduce workspace library seaf-core without external dependencies.
- Define ApplicationAdapter, CandidateGenerator, Evaluator, MemoryStore, PolicyEngine.
- Extract paired scoring and bounded training/holdout orchestration.
- Integrate Caro's real experiment runner and preserve its evidence and audit semantics.
- Demonstrate an actual second text-normalization adapter using separate synthetic fixtures.
- Reject invalid candidates, overlapping case identities, inadequate budgets, incomplete evaluator or store results; return review proposals only.
- Keep existing production engine, GUI, and dependency versions unchanged.
- Require exact-head Windows/Linux locked CI; no merge or production update.
