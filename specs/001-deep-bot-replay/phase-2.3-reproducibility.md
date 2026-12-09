# Phase 2.3 — Cache optimization and reproducible ablation

## Problem
Wall-clock matches vary between runners and prior VCT ablation scored 49%, then 50%. This is not proof of improved strength. Maintain the current interactive path while improving deterministic experiment quality and tactical cache cost.

## Requirements
- Preserve cache equality for every board/rule after a placement; a five-cell pattern sees four cells, but contiguous-run scoring must retain distant influence across uniform occupied bridges.
- No runtime dependency or schema change. Interactive deadlines unchanged.
- Compare VCT vs VCF-only at equal 8000-node caps with no wall cutoff, 50 opening pairs and both colors; five repeat pairs must reproduce game trace and stable telemetry. Also keep existing 150ms tournaments and 8-second depth sample. Report separately (nodes are not CPU-time equivalent).
- Include moves in CSV, validate unique/in-range moves and ply count; exact wall overrun measurement. Keep strict gate and manual UAT pending until evidence.

## Acceptance
Differential cache tests, deterministic repeated pair checks, locked workspace CI, strict source, 300 games, no fabricated strength gains. Continue general VCT/PNS only after review.
