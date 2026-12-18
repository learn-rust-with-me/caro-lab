# CARO LAB

Ứng dụng Caro/Gomoku trên desktop viết bằng Rust và Iced. Bạn có thể chơi với người hoặc bot, xem lại ván đấu và cho bot tự đấu khi ngoại tuyến. Dự án dùng SQLite và JSONL để lưu dữ liệu, cùng Lean 4 để kiểm chứng một số quy tắc và đối chiếu với mã Rust.

**Mục tiêu gần nhất là V14.39 Stable.** Ưu tiên hoàn thiện việc lưu dữ liệu mà không làm treo giao diện, tích hợp các nhánh và nghiệm thu trên máy RAM 8 GiB. Sau đó, V15 tập trung vào sức mạnh bot với bộ đo đối chứng.

[Trạng thái](#trạng-thái-ngày-18122026) · [Kế hoạch 12 tuần](#kế-hoạch-12-tuần-đề-xuất) · [V15–V20](#định-hướng-v15v20) · [Lịch sử](#lịch-sử-phát-triển)

## Trạng thái ngày 18/12/2026

| Nhánh | Bằng chứng tại commit đã kiểm tra | Việc còn mở |
|---|---|---|
| `master` · `3c868a0` | V14.37, Lean 4 và replay thuần đã tích hợp. [Rust](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48265172662) và [Lean](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48265172676) đạt | Bảo toàn các thay đổi này khi tích hợp |
| [V14.38](https://github.com/learn-rust-with-me/caro-lab/tree/dev/v14.38-rules-resource) · `48b9ff4` | [CI trên GitHub](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48254293743) đạt cho luật chơi và quản lý tài nguyên | Nghiệm thu GUI trên máy 8 GiB, mở rộng benchmark và chuẩn bị bản ứng viên phát hành (RC) có số phiên bản |
| [V14.39](https://github.com/learn-rust-with-me/caro-lab/blob/dev/v14.39-architecture-ui/README.md) · `0f59032` | [PR #30](https://github.com/learn-rust-with-me/caro-lab/pull/30) đã tích hợp. T004–T006 được nghiệm thu theo chỉ đạo chủ dự án, bỏ qua yêu cầu CI còn lại | T007–T011 và nghiệm thu toàn phase còn mở. GUI chưa dùng worker ghi dữ liệu mới |

### Việc tiếp theo trên `dev/v14.39-architecture-ui`

Theo [Spec 018 và danh sách tác vụ](https://github.com/learn-rust-with-me/caro-lab/blob/dev/v14.39-architecture-ui/specs/018-v14-39-async-persistence-worker/tasks.md), T001–T006 đã hoàn thành trong phạm vi nền tảng. Bản sửa `f61d75a` đạt kiểm thử workspace, Rustfmt và Clippy strict trên Windows local. [CI 50225066345](https://github.com/learn-rust-with-me/caro-lab/actions/runs/50225066345) đạt verify strict Windows/Linux, resolve, audit và Gitleaks; job `strict_source` bị bỏ qua. Chủ dự án cho phép bỏ qua yêu cầu CI còn lại khi nghiệm thu T004–T006.

Tiếp theo là T007, xử lý ghi lịch sử, retry và loại trừ ghi đồng thời với self-play theo lô. T008 sẽ nối worker vào GUI và quản lý shutdown cùng vòng đời lock.

```sh
cargo fmt --all -- --check
cargo check --locked --workspace --all-targets
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

## Kế hoạch 12 tuần đề xuất

Các tuần là ước lượng cho một luồng phát triển chính. Chỉ chuyển sang giai đoạn phụ thuộc khi đã đạt tiêu chí nghiệm thu. Lịch này chưa ấn định ngày phát hành.

| Tuần | Ưu tiên | Công việc | Kết quả cần kiểm chứng |
|---|---|---|---|
| 1 | P0 → P1 | Sửa CI, nghiệm thu T004–T006, triển khai T007 | Ghi lịch sử không trùng khi thử lại. Desktop và batch không cùng ghi vào một kho lịch sử |
| 2 | P1 | T008–T011, đóng ứng dụng, khởi động lại, đo bộ nhớ và độ trễ | Chỉ báo đã lưu khi nhận đúng xác nhận. Giao diện vẫn phản hồi khi ổ đĩa chậm. Các yêu cầu đang chờ được xử lý khi thoát |
| 3 | P1 | Phase 3.6–3.7, mô phỏng lỗi và rà soát bảo mật | Kiểm thử SQLite đầy, journal lỗi, worker dừng, hàng đợi đầy, xác nhận trùng hoặc sai thứ tự và phục hồi sau khi tiến trình bị ngắt |
| 4 | P1 | Tích hợp thử `master`, V14.38 và V14.39 trên nhánh riêng | Chạy lại Rust, Lean, kiểm thử luật, lưu trữ và replay trên mã đã hợp nhất. Kiểm tra nâng cấp bằng bản sao dữ liệu |
| 5 | P2 | Phase 4, hệ thống thiết kế Iced | Thống nhất màu, chữ, khoảng cách, chế độ sáng/tối, điều hướng bàn phím và bố cục khi đổi kích thước |
| 6 | P2 | Phase 5, bàn cờ | Kiểm tra hiển thị X/O, tọa độ đặt quân, lượt chơi và nước cuối ở nhiều mức DPI |
| 7 | P2 | Phase 6, lịch sử và replay | Tìm và mở đúng ván theo ID, tiến/lùi, về đầu/cuối và tự phát lại với tốc độ tùy chọn |
| 8 | P2 | Phase 7, tối ưu hiệu năng | Báo cáo độ trễ, RAM, hủy tìm kiếm và tải self-play theo cấu hình máy và số worker |
| 9 | P2 | Phase 8, nghiệm thu thực tế và đóng gói | RC V14.39 cho Windows/Linux, checksum SHA-256, hướng dẫn nâng cấp, sao lưu và khôi phục |
| 10 | P3 | V15, cố định engine đối chứng và bộ thế cờ | Tái lập kết quả theo luật, khai cuộc, seed và ngân sách thời gian |
| 11 | P3 | Nhận diện đe dọa, VCF/VCT và phòng thủ chủ động | So sánh từng thay đổi với bộ thế chiến thuật và lưu các ca thất bại để kiểm thử lại |
| 12 | P3 | Đấu đối chứng giữa hai phiên bản engine | Báo cáo sức mạnh, tài nguyên và quyết định giữ hoặc thay engine mặc định |

### Tiêu chí nghiệm thu V14.39

- **Dữ liệu** — Giữ lịch sử và checkpoint hiện có. Kiểm tra phục hồi sau crash dựa trên phần đã ghi bền vững. Dùng dữ liệu thử hoặc bản sao khi mô phỏng lỗi.
- **Desktop** — Giữ replay, thống kê và Elo toàn ván, Hint và Coach cho thế cờ hiện tại. [Quyết định về đánh giá nước đi](docs/REMOVE-MOVE-EVALUATION.md) loại bỏ chấm điểm từng nước và Deep Review khỏi GUI và nhật ký. Engine vẫn dùng hàm đánh giá nội bộ.
- **Hiệu năng** — Mục tiêu đề xuất trên máy 8 GiB là RAM riêng của engine ≤ 512 MiB, độ trễ tương tác p95 < 100 ms và thời gian tìm kiếm vượt ngân sách ở p95 ≤ 100 ms. Điều chỉnh số worker theo tài nguyên, không áp hạn mức CPU cứng.
- **Kiểm thử** — Mục tiêu ít nhất 1.000 ván self-play và 0 nước sai luật. Báo cáo riêng ván engine thực và dữ liệu mô phỏng. Ghi rõ cấu hình, số ván dở dang, lỗi và kết quả khôi phục.
- **Phát hành** — Kiểm tra tất cả bước CI áp dụng trên đúng commit RC, ghi riêng các bước bị bỏ qua và kết quả nghiệm thu người dùng (UAT). Chỉ phát hành sau khi được phê duyệt.

## Định hướng V15–V20

| Phiên bản | Trọng tâm | Điều kiện tiến tiếp |
|---|---|---|
| V15 | Đo sức mạnh trước khi tối ưu tìm kiếm. Thử VCF/VCT, PVS, sắp thứ tự nước đi, bảng chuyển vị, tìm sâu dần và sách khai cuộc | Từng thay đổi có đối chứng, kiểm thử chiến thuật và số đo tài nguyên |
| V16 | MultiPV nội bộ, xếp hạng engine và bài tập chiến thuật | Hiệu chỉnh độ khó, theo dõi tiến bộ và tách rating theo luật |
| V17 | Tự học từ self-play, tối ưu trọng số và đấu với engine đương nhiệm | Chuẩn bị sớm phần quản lý và kiểm tra dữ liệu của V18. Tách tập huấn luyện và kiểm định, loại thế trùng kể cả đối xứng, lưu phiên bản để quay lui |
| V18 | Hoàn thiện quy trình huấn luyện, trích xuất đặc trưng, quản lý dataset và mô hình cục bộ | Có thể tái tạo mô hình từ phiên bản dữ liệu và cấu hình đã lưu |
| V19 | AI Coach Studio, giải thích chiến thuật và bài tập cá nhân hóa | Dùng biến đã được engine xác nhận, ưu tiên ngoại tuyến và cho phép chọn dịch vụ đám mây |
| V20 | Vận hành đa nền tảng, cập nhật, sao lưu và phục hồi | Kiểm thử nâng cấp, quay lui và rà soát bảo mật trước phát hành |

### Cách quyết định thay engine mặc định

V14.38 ghi nhận Expert II thắng 5 và thua 1 trước Legacy Level 3. Mẫu nhỏ và ngân sách tìm kiếm khác nhau chưa đủ để suy ra Elo. Đề xuất kế thừa [mục tiêu P2](docs/P2-ROADMAP.md) cho V15 như sau.

- Chơi ít nhất 400 ván ghép cặp đổi màu, cùng khai cuộc, ngân sách thời gian và tài nguyên. Báo cáo riêng theo từng luật.
- Đặt mục tiêu tỷ lệ điểm trên 55%, tính bằng `(thắng + 0,5 × hòa) / số ván hoàn tất`. Báo cáo khoảng tin cậy và số ván chưa hoàn tất.
- Chỉ thay engine khi không có nước sai luật, không làm hỏng các thế bắt buộc đã kiểm chứng và có thể quay lại phiên bản trước.

### Hai hướng phát triển song song

- **[Lean 4](verification/lean/README.md)** — Mở rộng kiểm chứng luật, Swap2, replay và chứng cứ chiến thuật. Ghi rõ phạm vi từng định lý và ca đối chiếu với Rust.
- **[SEAF · PR #27](https://github.com/learn-rust-with-me/caro-lab/pull/27)** — Đề xuất nghiệm thu framework thử nghiệm độc lập, tích hợp qua adapter và duy trì lịch phát hành riêng để V14.39 không phụ thuộc vào SEAF.

## Lịch sử phát triển

Các ghi chú bên dưới mô tả từng phiên bản tại thời điểm viết. Xem phần đầu README để biết công việc hiện tại.

### CARO LAB — V14.37 (0.14.37)

RC1 automated acceptance passed 12/12 jobs in run 48041305674. At that checkpoint, version 0.14.37 was prepared for final exact-version CI. The project owner waived personal Windows target-machine UAT. Hosted Windows/Linux checks remained required. See the release gate record for limitations.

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

## Historical V11 Move Ratings (removed from desktop)
Ten original vector badges inspired by common game review notation; see `crates/iced-design-framework/assets/ratings/`. Open History / Analysis to review each ply, tooltip and counts for X/O. Tactical checks take precedence over recorded opening book and local ordering score. Heuristic thresholds 90/70/40 percent are experimental, not calibrated. No live board badge or deep search rating yet. Existing history is read without migration. Renju remains experimental. Build and tests have not been run in this environment.

## Historical V12 Advanced Game Review (removed from desktop)
See [V12 review documentation](docs/V12-REVIEW.md). Historical implementation only; this UI entry is no longer available.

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

Historical feature (removed in V14.38): automatic move rating, heuristic trend, and recommendation arrows in the match arena have been removed. The **Nhật ký** panel now shows move number, X/O and coordinate only, including during replay. Explicit per-move tactical ratings and Deep Review are also removed from the desktop app. History and the match-result Elo chart open plain replay. Developer review crates remain for regression tests. See `docs/V14-27-STATUS.md` for the former implementation.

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

## Owner decision — remove desktop move evaluation

Live and historical per-move ratings, deep review, score trends, badges, recommendation arrows and associated GUI worker/cache paths are removed. Plain replay, game-result statistics/Elo, Hint and optional current-position Coach remain. Internal engine evaluation and developer-only verification tools remain unchanged. Existing history and cache files are not deleted. Do not reintroduce move-grading UI through later PR integration.
