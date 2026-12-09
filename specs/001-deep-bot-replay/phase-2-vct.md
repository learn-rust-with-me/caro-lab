# Phase 2 — VCT proof and ablation

## Specification
Add a bounded, conservative subset of Victory by Continuous Threat to interactive expert search. After VCF, consider up to four plausible double-three moves and verify a five-ply fork: after root attack, for every legal defender reply there must be a legal continuation producing two distinct winning cells, with no immediate enemy counter-win. Fail closed on missing witness, timeout, node cap or cancellation. A failure to prove is unknown and falls back to iterative alpha-beta.

Scope Free and Exact only: the fork witness reduction relies on opponent stones not changing an attacker's winning line except by occupying a planned cell. Blocked and Renju are explicitly excluded from this optimization. This is not a general VCT solver or Proof Number Search.

## Plan
- Keep existing VCF and alpha-beta behavior accessible through a VCF-only ablation API.
- Record threat_depth separately; max 2500 extra nodes within existing global node cap and local time budget at most 100 ms or one eighth of remaining deadline.
- Verify cross double-three, counter-four, unsupported rules, exhaustion, and depth cap.
- Re-run same 50 opening pairs for legacy and VCF-only opponents; report strength and proof counts separately.
- Preserve history schema and legacy self-play engine. Strict gate and manual GUI UAT remain release requirements.

## Acceptance
A positive proof covers every legal first defender response and guarantees at least two valid winning cells after the next attack while eliminating every immediate enemy counter-win. The second defender cannot occupy both. No guaranteed claim about shorter/longer VCT or strength without evidence. Baseline target: no regression against legacy (previous observed 72%); compare directly with ablation, record exact commit and time.
