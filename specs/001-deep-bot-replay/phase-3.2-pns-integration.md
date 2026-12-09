# Phase 3.2 — Opt-in PNS playing-engine ablation

## Requirements
Keep the existing Expert as default. Introduce an experimental API for PNS and an explicit process environment opt-in for interactive level 3 only. VCF and VCT keep priority. If they do not prove a win, finish two normal selective root iterations before attempting PNS at most once, only for Free/Exact, depth >=5 and a plausible tactical candidate. PNS does not run during unfinished Swap2 openings or in self-play. Unknown must preserve the last completed legal fallback and continue remaining search budget. Only a legal, independently certified move can be selected.

## Budget
PNS allocations <= min(8192, remaining shared node budget / 5); skip when below 512. Charge allocations against global node limit, but keep certificate checks separately capped (1M by default). Local wall deadline <= min(250ms, remaining time / 8); skip when under 2ms; inherit cancellation. The deadline is cooperative, not a hard real-time guarantee. Node-only tests have no clock deadline. Report attempts, certified depth, allocated nodes and successful verification checks separately.

## Evaluation
Keep the prior 300-game regressions. Add 100 paired games each at shared 300ms and 40000 nodes against current Expert, rotating Free/Exact (the supported rules). Repeat five node-only opening pairs. Equal node counts are accounting units, not equal CPU cost. Record complete move traces and measured timing. Require tests, independent certificates, strict source and no-regression/strength evidence before default promotion; parity is not evidence of improvement. No UI rating, schema or dependency changes.

## Opt-in
PowerShell: `$env:CARO_EXPERT_PNS = "1"; cargo run --locked --release -p caro-lab`.
Bash: `CARO_EXPERT_PNS=1 cargo run --locked --release -p caro-lab`.
Unset the variable to restore the default Expert. No new settings schema.
