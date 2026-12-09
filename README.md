# CARO LAB — V14.37 (0.14.37)

**Current status:** RC1 automated acceptance passed 12/12 jobs in run 48041305674. Version 0.14.37 is prepared for final exact-version CI, not yet published. Personal Windows target-machine UAT is waived by the project owner; hosted Windows/Linux checks remain required. See the release gate record for limitations.

- [Final acceptance checklist](docs/V14-37-FINAL-ACCEPTANCE.md)
- [Draft V14.37 release notes and upgrade instructions](docs/V14-37-RELEASE-NOTES.md)
- [Phase 4 maintenance and export](docs/V14-37-STORAGE-PHASE-4.md)
- [Phase 5 crash/stress tests](docs/V14-37-STORAGE-PHASE-5.md)
- [Portable binaries and checksum verification](docs/V14-37-PORTABLE-RELEASE.md)
- [Windows UAT, real engine stress, and migration rehearsal](docs/V14-37-WINDOWS-UAT.md)

The sections below retain earlier milestone history; their old version, implementation and verification statements are historical, not the current acceptance status.

## Historical P1 preview

Rust + Iced 0.13. Run `cargo run --release` from project. Test `cargo test`; check `cargo clippy --all-targets`. Source has not been compiled in the delivery environment.

## Features
- PvP/PvE, 3 difficulty levels, square board, replay, offline hints, optional ChatGPT coach.
- Clock: off / 5 / 10 minutes per participant; timeout recorded; undo only in untimed non-Swap2 games. Replay of archived games disabled during active timed games.
- Heatmap: red marks opponent immediate wins or high heuristic threats (not exhaustive proof).
- Training Elo starts at 1200, K=32; bot baseline 1000/1400/1800 assumed, not calibrated. Last 16 ratings shown as bars. PvP stats remain by X/O.
- Swap2: first participant places X/O/X, second chooses color or adds O/X, then first chooses color; O moves next. Exact-five rules. Bot chooses color heuristically and does not choose add-pair option itself. The person choosing first/second is the opening participant, not necessarily final color.
- Renju beta: X overline and directional double-three/double-four detection, O >=5; not full RIF adjudication or tournament opening. False positives/negatives possible. Forbidden moves are prevented rather than adjudicated as losses.

## History
`data/history/YYYY-MM-DD.jsonl` in the project, local date at completion. All completed games (including timeouts) stored; unfinished games are not persisted. Runtime data now defaults to the portable executable's adjacent `data` directory; conventional Cargo `target/debug` and `target/release` layouts retain workspace `data`. Set absolute `CARO_DATA_DIR` to select a copied/restored data directory. JSONL files are ignored by Git. Old LOCALAPPDATA history is not migrated automatically. Replay reads all daily files in date order.

## Coach
Set OPENAI_API_KEY and optionally OPENAI_MODEL in environment. No key is required offline. Network/API usage billed separately.

## P2
See `docs/P2-ROADMAP.md`. Planned only, not implemented. No guarantee of unbeatable bot.

## V4 — Self-play
- Bot × Bot quan sát: hai bot cấp 3, mỗi lượt hiển thị trên bàn cờ; tạm dừng, tiếp tục, dừng.
- Không quan sát: chọn chế độ rồi chọn 1/10/100 ván; worker CPU chạy tuần tự, không render bàn cờ. Dừng có hiệu lực sau phép tìm kiếm hiện tại.
- data/selfplay/YYYY-MM-DD/moves.jsonl: ghi từng nước; matches.jsonl: kết quả batch, kể cả ván dừng. Ván hoàn thành cũng được lưu vào data/history để replay. Không tính Elo người chơi.
- Hai bot dùng cùng engine xác định, nên ván lặp có thể giống nhau; chưa phải huấn luyện tự cải thiện. Swap2 và đồng hồ bị tắt khi vào self-play. Renju vẫn beta.
- Chưa kiểm thử biên dịch trong môi trường tạo bản ZIP.

## V5 - Diverse self-play
Both watch and batch use level 3 search after a legal three-ply experimental opening. Eight book templates, rotations/reflections and offsets vary starting positions. Batch pairs share an opening and seed, swapping attack/defense profiles. Profiles change evaluation and candidate ordering; equal scores use seeded ordering. Set CARO_SELFPLAY_SEED to an unsigned integer for repeatable batch plans. Watch generates a fresh seed. Logs retain plan metadata, actual moves and a symmetry-normalized sequence key. Duplicate completed games are marked, not deleted; filter duplicate=true out of training exports. Existing V4 records without keys are not included in duplicate detection. No claim of optimal openings, stronger profiles, or autonomous training. Renju remains experimental. Run cargo test and cargo check locally before use.

## V6 UI Studio
Four navigation pages; headless mode hides board. Design tokens in src/ui.rs and design-system/MASTER.md. Engine modules unchanged. Build and visual QA pending.

## V8 UI refinement
- Responsive board cell sizing; compact right panel below 1320 px.
- Board widget extracted into `src/board_view.rs`.
- Toolbar height, log scrollbar padding, batch button availability updated.
- Engine and persistence unchanged. Canvas migration remains pending.
- Build/runtime verification pending (Rust toolchain unavailable in authoring environment).

## V9 UI upgrade
Canvas board, live batch progress, light/dark toggle, keyboard shortcuts (Ctrl+N new game, Ctrl+Z undo, Escape live), Elo range controls and partial English navigation. See docs/UI-ROADMAP.md for scope and pending items. No Cargo toolchain available in the preparation environment; compile and UI verification remain required. Existing daily JSONL paths are unchanged. Copy data/history and data/selfplay from your previous project if migrating.

## V10

Independent workspace crate `iced-design-framework`, local SVG icons and tooltips, interactive Elo line chart, per-match tactical audit. See [V10 changes](docs/V10-CHANGES.md) for validation commands and limitations.

## V11 Move Ratings
Ten original vector badges inspired by common game review notation; see `crates/iced-design-framework/assets/ratings/`. Open History / Analysis to review each ply, tooltip and counts for X/O. Tactical checks take precedence over recorded opening book and local ordering score. Heuristic thresholds 90/70/40 percent are experimental, not calibrated. No live board badge or deep search rating yet. Existing history is read without migration. Renju remains experimental. Build and tests have not been run in this environment.

## V12 Advanced Game Review
See [V12 review documentation](docs/V12-REVIEW.md). Open History > Deep review.

## V13 UI refinement
See [V13 UI notes](docs/V13-UI.md). Existing history can be copied from the previous project data directory.

## V14
See [V14 status](docs/V14-STATUS.md) for implemented changes, outstanding work and verification commands.

## V14.1 continuation

- Automatically checkpoint unfinished PvP/PvE games after moves and state changes, plus every five seconds when clock state changes. Startup restores a valid checkpoint and restarts bot computation if needed. Offline elapsed time is not charged. No self-play checkpoint/resume yet.
- Daily history loader validates rules, move ranges, duplicates, terminal state, and explicit schema version. Invalid records are reported to stderr and retained on disk. Old records without schema/reason are accepted on a best-effort basis. Duplicate match IDs are omitted from analytics.
- Tactical replay draws a compact rating badge for the most recently replayed move after opening Tactical analysis and selecting a move. Deep review still provides the existing recommendation arrow. Canvas uses colored symbols, not SVG rendering.
- See docs/V14-1-STATUS.md for limitations and acceptance checks.

## V14.2
See [V14.2 status](docs/V14-2-STATUS.md). Project data lock, durable self-play JSONL, exact-only review table and regression tests. Source not compile-verified.

## V14.3
See [V14.3 status](docs/V14-3-STATUS.md). Independent caro-core and caro-engine crates, experimental Renju improvements, shared Swap2 phase helpers. Build and tests are not verified in the packaging environment.

## V14.4 — resumable batch self-play

Open Self-play, choose headless mode and start a batch. Stop pauses the batch at the next safe boundary; select **Khôi phục Self-play** to resume, including after restarting the app. An unfinished batch prevents starting a new batch. Checkpoints live in `data/checkpoints/selfplay-active.jsonl`; do not delete the active journal. Completed journals are archived in the same directory. Move and match records continue to be projected into daily JSONL files. Back up the entire `data/` directory before upgrading. This release has not been compiled in the authoring environment.

## V14.5
See [V14.5 changes and verification](docs/V14-5-STATUS.md). New independent storage/review crates, UI preference persistence, paginated history and component showcase. Run `cargo run -p caro-engine --example benchmark --release` to measure engine latency locally. Source changes are not compile-verified in the packaging environment.

## V14.6
Incremental search hashing, streamed projection indexing, cross-platform CI and Windows quality gate. See [status](docs/V14-6-STATUS.md). Run `powershell -ExecutionPolicy Bypass -File scripts/quality-gate.ps1` from the project folder.

## V14.7
Incremental attack-score cache and partial top-K ordering. See [status](docs/V14-7-STATUS.md). Run the quality gate before relying on checkpoint compatibility.

## V14.8
Self-play now lives in `caro-selfplay` with streaming journal recovery. See [status](docs/V14-8-STATUS.md).

## V14.9

Bounded parallel self-play (opt-in). See [status](docs/V14-9-STATUS.md).

## V14.10
Persistent bounded self-play worker pool; see [status](docs/V14-10-STATUS.md).

## V14 consolidation candidate (0.14.16)
See [status and remaining acceptance work](docs/V14-16-STATUS.md). This is an unverified candidate, not a completed release. Search cancellation, self-play throughput display and an offline backup command have been added. Run `cargo run -p caro-storage --example backup -- ../caro-backup` from the project root with the desktop closed.

## V14.17 stabilization candidate
See `docs/V14-17-STATUS.md`. Select worker count in Self-play before starting a batch. Previous preferences without a worker count remain readable. Run `bash scripts/quality-gate.sh` on Linux or `powershell -ExecutionPolicy Bypass -File scripts/quality-gate.ps1` on Windows. Backup and offline restore commands are in the status document. This candidate still requires acceptance testing.

## V14.18
See docs/V14-18-STATUS.md for changes and compatibility limits.

## V14.19
Bounded continuous self-play scheduling and history replay durability. See [status](docs/V14-19-STATUS.md). Not a verified final release.

## V14.20 - 8 GiB RAM profile
Default 1, maximum 2 self-play workers. Cooperative memory-pressure stop at 2 GiB process working set/RSS or below 1.5 GiB available system RAM. Checkpoint retained where already created. Windows/Linux monitoring; no hard memory quota. See [status](docs/V14-20-STATUS.md).

## V14.21 - disk-backed self-play indexes
SQLite scratch indexes replace batch canonical keys, history scan match IDs and projection keys. JSONL is authoritative; indexes are rebuilt each batch/resume. Bundled SQLite requires a C compiler during build. No GUI history pagination changes. See docs/V14-21-STATUS.md.

## V14.22 low-memory tools

Close the desktop app before running the history catalog:

```sh
cargo run -p caro-storage --example history_page --release -- data
cargo run -p caro-storage --example history_page --release -- data 123
cargo run -p caro-selfplay --example benchmark --release -- 2
```

Replace 123 with the previous next_cursor; use only against unchanged history. GUI history remains in-memory. See docs/V14-22-STATUS.md for limitations.

## V14.23 bounded GUI history
History and Analytics refresh the disposable SQLite catalog when dirty; History pages contain 50 records. Elo summary uses the full validated catalog and keeps only 64 recent chart records. Refresh after data changes using History > Lam moi. Large rebuilds are synchronous. Benchmark CSV includes sampled peak RSS. See docs/V14-23-STATUS.md.

## V14.24 asynchronous history refresh
History catalog rebuild and summary run in a blocking worker outside Iced update. A revision guard rejects results if new history was committed while reading. Only one refresh is active; batch self-play and deep review cannot start during it. Read failures propagate and roll back the catalog rebuild. JSONL remains authoritative. This release does not yet implement incremental catalog updates. See docs/V14-24-STATUS.md.

## V14.25 incremental history catalog
The GUI refresh tracks file lengths, modification times and newline boundaries in SQLite. For normal append-only daily history it validates only appended records. Older-file changes, truncation, deletion and incomplete tails force a rebuild when detected. JSONL remains authoritative. External edits that preserve metadata or rewrite a prefix while extending the newest file are not supported by the incremental assumption; close the app and remove `data/checkpoints/gui-history.sqlite` to force a full rebuild after external edits. Summary/Elo still scans the catalog. See docs/V14-25-STATUS.md.

## V14.26 incremental summary
History summary and Elo are cached in SQLite with a sequence cursor. Full catalog rebuild clears the cache. The GUI retains the existing 50-row page and 64-point chart. See docs/V14-26-STATUS.md.

### V14.27: Live Move Evaluation

In the match arena, use **Live: bật/tắt** in the move log. Hover the rating icon for an explanation. Optional **Biểu đồ** and **Mũi tên** show the heuristic score trend and alternative to the last move. Timed matches are rated after completion; self-play is excluded. See `docs/V14-27-STATUS.md` for limitations and testing status.

## V14.28 Studio UI

New dark navy/teal interface, active-turn cards, grid and human move rating improvements, and a dedicated Self-play dashboard. See [V14.28 UI notes](docs/V14-28-UI.md). Use **Không quan sát → số ván → Bắt đầu** for batch mode. Batch pause is Stop and Resume via the existing journal; watched mode opens the board immediately.

### V14.29 Board rendering hotfix
Single-pass opaque grid, shared integer logical cell geometry, inset highlights, compact rating badges and move log. See docs/V14-29-UI.md.

## V14.30
Bot x Bot observation is available directly in the match arena. See docs/V14-30-UI.md.

## V14.31
Watched-session counters, persistent observation speed and explicit start. See docs/V14-31-UI.md.

## V14.35 consolidated candidate
See [V14.35 status](docs/V14-35-STATUS.md) for CPU monitoring, observed-match recovery, offline dataset audit, security scripts and remaining acceptance gaps. For 8 GB RAM keep one worker by default, at most two. Close CARO LAB before `cargo run -p caro-storage --example dataset_audit -- data`. Use `OPENAI_API_KEY` only for optional cloud coaching; do not commit it. No runtime certification yet.

## V14.36 — Build Stabilization

See [V14.36 status and commands](docs/V14-36-STATUS.md). Rust 1.100.1 is pinned. First-time lockfile bootstrap uses `scripts/quality-gate.ps1 -Baseline -Bootstrap` (Windows) or `bash scripts/quality-gate.sh --baseline --bootstrap` (Linux). Existing lockfile upgrades may require `cargo update --workspace` and review. Strict verification requires `Cargo.lock`, `cargo fmt --all` remediation, and clean Clippy; `-Extended` / `--extended` includes benchmarks. Reports are retained locally and in CI artifacts. Rust build and tests remain unverified in the authoring environment.


## Adaptive Expert Bot (experimental)

On the Self-play page select **Không quan sát**, then **Huấn luyện Champion**.
The opt-in **Tự học sau batch** runs one cycle automatically after a successful
offline batch (including a resumed batch with a valid original rule header).
Stop cancels unfinished training. The existing Very Hard PvE bot uses the
latest valid champion for the current rule and center restriction; Swap2
and the legacy deterministic self-play journal are unchanged.

A cycle mutates one bounded attack/defense weight, screens against the
incumbent in 8 paired games and, if successful, plays 16 additional holdout
games. Both stages require at least 60% points; holdout must win as both X and O.
Draws count half a point. A failed comparison keeps the old champion.
This is local evolutionary parameter tuning, not a neural network and not
a guarantee of improvement against every human. It needs one CPU worker
and stops at the 30-minute cycle deadline, cancellation or detected memory pressure.
No network, GPU, API key, external service or automatic source-code changes.

State lives under `data/settings/adaptive/<rule>-<center flag>/` (two recovery slots).
The experimental evaluator version and engine version must match.
To verify a real cycle without modifying your existing data, set an absolute
disposable `CARO_DATA_DIR` and run:

```sh
cargo run --locked --release -p caro-selfplay --example learning
```

This runner prints actual before/after state and completed game count;
a rejected challenger is a valid outcome. Real strength and desktop acceptance
must be verified before release. See `specs/002-adaptive-bot-learning/`.
