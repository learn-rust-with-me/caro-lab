# V14.38 hosted technical acceptance — 2026-12-09

Accepted source: `4dc7679ae3085a21ef737166ebe839e590df0a11`; [CI run 48233719011](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011), attempt 1, completed success (last update 05:27:07 UTC / 12:27:07 ICT).
Canonical Cargo.lock SHA-256: `0421ff15b6a94fe828d8c8aff0c70de522e172aee17ad1b858f8f4cd519c4ea9`.

Evidence reviewed from GitHub job status, printed JSON, strict-gate logs and artifact metadata; archive bytes have not been independently downloaded in this review. Artifact digest values are GitHub-reported digests, not locally recomputed. This records acceptance of the exact source above, not of any later commit.

## Gates

12 success, 0 failed/cancelled, 5 intentionally skipped V14.37-only jobs. Required groups resolve, verify (both OSes), strict_source, dependency-audit, secret-scan, v14_38_benchmarks (both OSes), v14_38_engine_stress (all three profiles) and hosted aggregate succeeded. Both verify logs report AUTOMATED_PASS after format/check/test/Clippy and extended synthetic-storage/parallel regression. The Windows log also reports the engine/selfplay benchmark steps. The dedicated Expert benchmark on both OSes ran five Python validator tests and validated six rows.

## Measured Expert position benchmark

| OS | Fixture | Legacy ms | Expert ms | Completed depth | Nodes | Proof nodes | Tactical nodes | Proven win | Table bytes | Entries |
|---|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|
| Ubuntu | 0 | 45 | 5480 | 9 | 200000 | 26 | 143907 | false | 6291456 | 30904 |
| Windows | 0 | 43 | 5412 | 9 | 200000 | 26 | 143907 | false | 6291456 | 30904 |
| Ubuntu | 1 | 23 | 0 | 0 | 2 | 2 | 0 | true | 0 | 0 |
| Windows | 1 | 23 | 0 | 0 | 2 | 2 | 0 | true | 0 | 0 |
| Ubuntu | 2 | 0 | 0 | 0 | 0 | 0 | 0 | false | 0 | 0 |
| Windows | 2 | 0 | 0 | 0 | 0 | 0 | 0 | false | 0 | 0 |

Zero milliseconds is rounded measurement, not literally zero work. Maximum achieved main depth was 9 on these fixtures, not the configured 13. Position 1 was positively proven by the bounded solver. No W/D/L or Elo comparison. Node and table limits passed; 6 MiB slot payload is not whole-process memory.

## Actual engine stress (legacy deterministic batch engine)

| Games | Requested workers | Completed | Seconds | Games/min | RSS sampled peak bytes | Available sampled min bytes | CPU process peak % | CPU system peak % |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 100 | 1 | 100 | 36.7092925 | 163.44635353568856 | 14282752 | 14589243392 | 25.098039215686274 | 26.848249027237355 |
| 100 | 2 | 100 | 41.0159651 | 146.28450130020224 | 20611072 | 14749753344 | 50.78125 | 51.953125 |
| 1000 | 2 | 1000 | 265.1676354 | 226.27195777301864 | 24006656 | 14537895936 | 51.953125 | 90.9090909090909 |

All profiles passed isolated-data, completed-count, dataset audit and sampled soft memory checks. Workers means requested cap, not measured constant concurrency. Hosted Windows RAM 17174360064 bytes; Ubuntu 16760311808 bytes. Neither is target 8 GiB evidence. These independent runs are not a controlled speedup comparison.

## Optimized desktop smoke

| OS | Version | Binary bytes | SHA-256 |
|---|---|---:|---|
| Windows | 0.14.37 | 18683392 | `0f08bd9ae3d234a8f113c15b59df940a63d0dbeb547014f4be5886921d5cfeaa` |
| Ubuntu | 0.14.37 | 27744448 | `b7eccf4402e5665bf46aa96f19561796eabd69410d3f5b7108eb129f5a197c8c` |

Both CLI --version checks passed. No GUI launch, package-byte verification, or downloaded binaries from this run; the benchmark artifacts contain reports, not executables.

## Evidence links

| Evidence | Job | Artifact |
|---|---|---|
| Hosted aggregate | [148071388058](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/job/148071388058) | [16252192653](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/artifacts/16252192653) |
| Strict source | [148063700240](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/job/148063700240) | [16252190259](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/artifacts/16252190259) |
| Windows strict | [148063700277](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/job/148063700277) | [16252026596](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/artifacts/16252026596) |
| Ubuntu strict | [148063700324](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/job/148063700324) | [16252091481](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/artifacts/16252091481) |
| Windows benchmark | [148068081051](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/job/148068081051) | [16250849437](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/artifacts/16250849437) |
| Ubuntu benchmark | [148068081009](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/job/148068081009) | [16250874139](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/artifacts/16250874139) |
| 100 / 1 | [148068081156](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/job/148068081156) | [16251323447](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/artifacts/16251323447) |
| 100 / 2 | [148068081017](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/job/148068081017) | [16252146820](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/artifacts/16252146820) |
| 1000 / 2 | [148068081102](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/job/148068081102) | [16252054192](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/artifacts/16252054192) |
| Resolved lock | Resolve | [16250847189](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011/artifacts/16250847189) |

Artifacts were not expired at review; strict/lock evidence expires 2026-12-23, benchmark/stress/hosted evidence expires 2027-01-08. Preserve the exact SHA with downloaded reports.

## Decision

Hosted technical PASS for the accepted source. Actual 8 GiB GUI, pressure recovery and shutdown UAT, paired-color strength validation, optional 10000-game endurance, versioned RC, package verification and release approval remain open. No waiver granted. Next step: build unsigned pre-RC portable test packages from the new exact commit; independently verify bytes and CLI smoke, then run manual UAT. Version remains 0.14.37; no merge/publication.
