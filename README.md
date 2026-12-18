# CARO LAB — Development Roadmap & Work Handoff

> **BẮT ĐẦU TẠI ĐÂY / START HERE.** Đây là README điều phối phát triển chính thức của nhánh `dev/v14.39-architecture-ui`. Mọi phiên làm việc mới phải đọc mục checkpoint và thứ tự ưu tiên dưới đây, đối chiếu GitHub hiện tại rồi tiếp tục. Không cần dựa vào lịch sử chat. Các mô tả phiên bản cũ ở cuối file chỉ là lịch sử, không phải trạng thái hiện hành.

## 1. Checkpoint — tiếp tục công việc

**Sprint 0, 2026-12-18:** Trên nhánh `fix/sprint-0-stabilization` dựa trên `868508e`, đã sửa bốn vị trí Rustfmt trong `snapshot_writer.rs`. `cargo fmt --all -- --check` đạt tại máy Windows. Kiểm thử workspace và Clippy đang được thực hiện, chưa có kết quả CI cho thay đổi này. T004–T006 vẫn chờ nghiệm thu và T007 chưa bắt đầu. Các kết quả ở bảng dưới mô tả baseline trước khi sửa.

**Cập nhật:** 2026-12-09 (Asia/Bangkok, UTC+7).

| Trường | Giá trị |
|---|---|
| Repository | [learn-rust-with-me/caro-lab](https://github.com/learn-rust-with-me/caro-lab) |
| Nhánh ổn định | `master` |
| Nhánh phát triển chính | `dev/v14.39-architecture-ui` |
| Nhánh song song | `dev/v14.38-rules-resource` |
| Phiên bản đang phát triển | V14.39 |
| Checkpoint | `V14.39_PHASE_3_5B_FORMAT_OWNERSHIP_REPAIRED_CI_PENDING` |
| Trạng thái | T002/T003 PASS; T004–T006 run 48343722112 FAIL Rustfmt trên Windows/Linux; đã sửa format và ownership retry slot, chờ exact-head CI mới; GUI chưa kích hoạt |
| Công việc tiếp theo | **Nghiệm thu Phase 3.5B T004–T006 exact-head CI; nếu PASS, tiếp theo T007 history/batch exclusion** |
| Spec Kit trước đó | [017 — Task Completion Safety](specs/017-v14-39-task-completion-safety/) |
| Spec Kit hiện tại | [018 — Async Persistence Worker](specs/018-v14-39-async-persistence-worker/) — T001–T003 hoàn thành; T004–T006 candidate chờ CI; T007–T011 mở |
| Baseline V14.39 đã kiểm thử | [15f8b0c](https://github.com/learn-rust-with-me/caro-lab/commit/15f8b0cdbd5fa3ff2b45393fd642d80595eeaa84), [run 48271971910](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48271971910) — 6 cổng áp dụng PASS, 10 skipped; Phase 3.5A |
| Master tại thời điểm đối chiếu | [3c868a0](https://github.com/learn-rust-with-me/caro-lab/commit/3c868a08876b438578464b1446acec0e87b24731), [Rust CI](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48265172662) và [Lean 4 CI](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48265172676) PASS |
| V14.38 tại thời điểm đối chiếu | [48b9ff4](https://github.com/learn-rust-with-me/caro-lab/commit/48b9ff42e318bdd798fd3a905d77e12db02d533d), [run 48254293743](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48254293743) — Hosted PASS |
| Nghiệm thu còn thiếu | UAT GUI/8 GiB, tích hợp master/V14.38, kiểm thử sức mạnh rộng hơn, versioned RC |

Các SHA/run ở đây là **bằng chứng lịch sử tại thời điểm ghi nhận**, không phải cam kết rằng HEAD hiện tại luôn PASS. Commit tài liệu README sau baseline cũng có SHA mới; phải kiểm tra CI của đúng HEAD trước khi triển khai/merge. Các job skipped không được tính là PASS. Không đánh dấu release hay UAT thành công từ hosted CI.

### Việc cần làm khi mở hội thoại mới

1. Kết nối đúng GitHub repository và đọc README của nhánh phát triển chính: [README hiện hành](https://github.com/learn-rust-with-me/caro-lab/blob/dev/v14.39-architecture-ui/README.md). Nếu người dùng chỉ nói "tiếp tục", mặc định tiếp tục checkpoint này, trừ khi họ chỉ định nhánh khác.
2. Kiểm tra HEAD thực tế của master, V14.39 và nhánh liên quan; kiểm tra working tree nếu có clone local. Xem CI đúng SHA, log job lỗi, PR mở và điều kiện nghiệm thu. Không dùng kết quả cũ để thay thế kiểm thử HEAD mới.
3. Đọc [constitution](.specify/memory/constitution.md), spec/plan/tasks/checklist của phase hiện tại và mã nguồn liên quan. Các quy tắc branch trong constitution V14.38 mang phạm vi V14.38; chỉ chuyển nhánh/merge theo chỉ định chủ dự án và quy trình hiện hành.
4. Nếu CI lỗi, sửa nguyên nhân trước; không nới lỏng lint/test/security. Nếu CI còn chạy, không tuyên bố PASS, không merge; tránh liên tục tạo commit chỉ để theo dõi CI. Có thể chuẩn bị đặc tả/đọc mã không ảnh hưởng candidate.
5. Tiếp tục một lát cắt theo Spec Kit: specify → plan → tasks → implement → test → evidence. Tạo nhánh/commit đúng phạm vi, kiểm tra HEAD trước push, không force-push hoặc ghi đè thay đổi của người khác.
6. Cuối mỗi lát cắt có thay đổi, cập nhật checkpoint, next action, đường dẫn spec, kết quả thật, rủi ro và điều kiện còn mở ngay trong README cùng commit công việc hoặc lần cập nhật tài liệu cần thiết. Ghi SHA của baseline đã test, không tự tham chiếu SHA của commit chứa README. Giữ bằng chứng CI chính xác và chỉ cập nhật trạng thái kiểm thử từ kết quả quan sát được. Tránh vòng lặp commit chỉ để ghi lại PASS của chính commit tài liệu.
7. Báo cáo commit/PR/run ID, phần đã làm, phần chưa làm và next checkpoint. Không hứa thực hiện công việc ngầm khi chưa có hệ thống thực thi được thiết lập.

Nếu làm việc với clone local, các lệnh **chỉ đọc trạng thái** sau giúp định hướng:

```sh
git fetch origin
git status --short
git show origin/master:README.md
git show origin/dev/v14.39-architecture-ui:README.md
git rev-parse origin/dev/v14.39-architecture-ui
```

Nếu dùng GitHub connector thay cho clone, đọc trực tiếp branch/ref/file và workflow jobs. Không giả định Rust toolchain, CLI Spec Kit hoặc quyền Git có sẵn; báo rõ giới hạn và dùng CI thật nếu cần.

## 2. Quyết định cố định của chủ dự án

- Rust + Iced; phát triển theo Spec Kit; hoạt động offline cho game và Self-play.
- **Không đánh giá/chấm điểm từng nước đi trên giao diện hoặc nhật ký.** Không tái đưa live review, Deep Review, badge/rating, biểu đồ điểm từng nước, mũi tên đề xuất hay review worker GUI trở lại. Giữ replay, thống kê thắng/thua và Elo toàn ván, Hint chủ động và Coach thế cờ hiện tại; engine evaluator và công cụ kiểm thử nội bộ không bị xóa.
- Mục tiêu máy RAM 8 GiB; không áp đặt hard CPU quota; giữ quản lý tài nguyên, giới hạn bộ nhớ và cancellation hợp tác. Không đánh đổi tính hợp lệ nước đi để tăng tốc.
- Chỉ merge PR khi tất cả cổng CI và điều kiện nghiệm thu áp dụng của đúng HEAD đã thành công, kiểm tra base hiện tại, xung đột, phạm vi và quyền merge. Không coi draft/stacked/superseded PR là tự động đủ điều kiện. Không bỏ qua yêu cầu đánh giá độc lập hoặc UAT đặc thù. Không tự động merge nhánh V14.38/V14.39 chưa nghiệm thu.
- Giữ nguyên dữ liệu lịch sử và checkpoint; không xóa, di chuyển hoặc migration âm thầm. Bảo vệ bí mật; không đưa API key, credential, dữ liệu thật vào repo/CI.
- Không tự ý phát hành, tag, đổi version, rewrite history hoặc xóa nhánh. Không nới lỏng Cargo Audit, Gitleaks, Rustfmt, Clippy, test, locked build hay Lean 4 để vượt gate.

## 3. Roadmap tổng thể V14.38 – V20

| Phiên bản | Mục tiêu | Trạng thái |
|---|---|---|
| V14.38 | Rules Engine & Resource Management | Hosted PASS; UAT/RC và sức mạnh mở rộng còn thiếu |
| V14.39 | Architecture, Security & UI/UX | Phase 3.5A CI PASS; Phase 3.5B snapshot scheduler candidate, chờ CI |
| V15.0 | Advanced Search Engine | Kế hoạch |
| V16.0 | MultiPV nội bộ, Engine Rating & Puzzle | Kế hoạch |
| V17.0 | Self-learning Engine | Kế hoạch; nhánh thử nghiệm riêng |
| V18.0 | Dataset & Training Pipeline | Kế hoạch |
| V19.0 | AI Coach Studio | Kế hoạch |
| V20.0 | Production Deployment | Kế hoạch |

### V14.38 — Rules Engine & Resource Management

Nhánh: [dev/v14.38-rules-resource](https://github.com/learn-rust-with-me/caro-lab/tree/dev/v14.38-rules-resource). Chi tiết: [roadmap](https://github.com/learn-rust-with-me/caro-lab/blob/dev/v14.38-rules-resource/docs/V14-38-RULES-RESOURCE.md), [acceptance](https://github.com/learn-rust-with-me/caro-lab/blob/dev/v14.38-rules-resource/docs/V14-38-ACCEPTANCE.md), [Spec 006](https://github.com/learn-rust-with-me/caro-lab/tree/dev/v14.38-rules-resource/specs/006-v14-38-benchmark-acceptance).

| Phase | Hạng mục | Trạng thái tại baseline 48b9ff4 |
|---|---|---|
| 1 | Rules Engine Contract | Hosted PASS |
| 2 | Rules Engine Test Suite | Hosted PASS |
| 3 | CPU Throttling & Telemetry | Hosted PASS |
| 4 | Adaptive Worker Pool | Hosted PASS |
| 5 | Engine Memory Budget | Hosted PASS |
| 6 | Memory Pressure Recovery | Hosted PASS |
| 7 | Graceful Shutdown | Hosted PASS |
| 8 | Benchmark & Release Acceptance | Hosted PASS; UAT/RC mở |

Run 48254293743 đã PASS strict/security, benchmark Windows/Linux, các profile stress 100/1, 100/2 và 1000/2, matchup, kiểm chứng portable pre-RC và aggregate. Expert II đấu Legacy Level 3: 5 thắng, 0 hòa, 1 thua, 0 unfinished trong sáu ván ghép màu Free/Blocked/Exact. Mẫu nhỏ và khác ngân sách; không suy ra Elo hoặc bất bại. Các chẩn đoán VCF/VCT/mixed của ván thua không xác định được nước sai đầu tiên. Ưu tiên thí nghiệm proactive threat ordering có giới hạn trước khi đổi engine mặc định. Cần kiểm tra artifact đúng SHA, UAT GUI/8 GiB, benchmark rộng hơn, đồng bộ thay đổi đã nghiệm thu và chuẩn bị RC có phiên bản; không gọi portable pre-RC 0.14.37 là bản phát hành V14.38.

### V14.39 — Architecture, Security & UI/UX

Chi tiết: [Architecture roadmap](docs/V14-39-ARCHITECTURE-UI.md).

| Phase | Hạng mục | Trạng thái tại baseline 152281a |
|---|---|---|
| 1 | Architecture Audit | Đã rà soát |
| 2.1 | Presentation Refactoring | CI PASS |
| 2.2 | History Controller | CI PASS |
| 2.3 | Persistence Controller | CI PASS |
| 2.4 | Task Controller | CI PASS |
| 3.1 | Cloud Coach Security | CI PASS |
| 3.2 | Filesystem & Path Security | CI PASS; giới hạn trust boundary |
| 3.3a | Storage Input Validation | CI PASS |
| 3.3b | SQLite & Self-play Input Boundaries | CI PASS |
| 3.4 | Task Completion Safety | CI PASS |
| 3.5 | Async Persistence Worker | **Spec 018 / T001–T003 PASS; T004–T006 candidate, CI pending; runtime chưa tích hợp** |
| 3.6 | Fault Injection | Kế hoạch |
| 3.7 | Security Acceptance | Kế hoạch |
| 4 | UI/UX Design System | Kế hoạch |
| 5 | Board Experience | Kế hoạch |
| 6 | Match History & Replay | Kế hoạch |
| 7 | Performance Optimization | Kế hoạch |
| 8 | Release Acceptance | Kế hoạch |

**Baseline 152281a:** run 48265857542 đã hoàn tất; Resolve, Cargo Audit, Gitleaks, strict_source, Windows Verify và Ubuntu Verify đều success. 10 job có điều kiện skipped. Phase 3.4 có 7 regression tests mới, Phase 3.3b có 10 regression tests mới. Tổng 45 trường hợp mới được bổ sung trong các lát cắt Security 3.1–3.4 (11 + 8 + 9 + 10 + 7; một số Unix-only). Các test và source gates áp dụng đã qua CI; không phải nghiệm thu GUI/thực tế. Chưa có async writer. Kết quả Bot chờ lưu chỉ giữ một slot volatile, không phải journal khôi phục sau crash. Giới hạn JSONL/session/pending 1 MiB, preferences 64 KiB, SQLite TEXT payload <= 1 MiB trừ LF, summary cache 65 MiB; không đồng nghĩa với giới hạn toàn bộ heap SQLite/serde. Path checks best-effort, chưa giải quyết hard link, TOCTOU, hostile concurrent replacement/ancestor alias và phân quyền toàn diện.

#### Phase 3.5 — Async Persistence Worker: Spec 018 và kế hoạch triển khai

T001 hoàn thành: kiểm tra exact HEAD f220ff0, constitution, Phase 3.4 và ownership của persistence, shutdown, history, batch, session/preferences; xác nhận số 018 chưa dùng. [Spec 018](specs/018-v14-39-async-persistence-worker/) gồm spec, plan, tasks và requirement-to-test checklist. Tài liệu theo cấu trúc Spec Kit được soạn trực tiếp; không tuyên bố chạy CLI. Run 48267725947 đã hoàn tất success với resolve 148177315636; Gitleaks secret scan 148177316040; Rust dependency audit 148177316065; verify (ubuntu-24.04) 148177478901; verify (windows-2022) 148177478906; strict_source 148177479077; 10 job conditional skipped. Commit tài liệu mới cần CI riêng. Chưa thay đổi Rust hoặc nghiệm thu worker; T002/T003 là lát cắt tiếp theo sau khi exact HEAD mới PASS. Thiết kế one-flight đề xuất dung lượng command/ACK mỗi kênh 1, chỉ một request outstanding tổng cộng. Phân biệt queue admission và durable acknowledgment; không bỏ tombstone hay thay payload lịch sử sau khi commit có thể đã bắt đầu. Batch vẫn có coordinator riêng; phải chứng minh loại trừ writer shared history. Crash trước durable stage, OS I/O bị treo và GUI reads còn là giới hạn. Retry cap và backoff là tham số thiết kế cần test; chưa phải số đo.

| Task dự kiến | Nội dung / tiêu chí |
|---|---|
| T001 | **Hoàn thành:** baseline f220ff0 PASS; Spec 018, plan, tasks, checklist và ownership map |
| T002 | PASS run 48271971910: bounded one-flight transport |
| T003 | PASS run 48271971910: serial writer foundation; actual GUI/project-lock integration vẫn T007/T008 |
| T004 | Candidate: typed stamp, checked generation, matching ACK/payload; CI pending |
| T005 | Candidate: 5 attempts, bounded backoff, explicit retry, error-kind-only diagnostics; CI pending |
| T006 | Candidate: desired/in-flight/saved, clock coalescing, tombstone gate, force order; CI pending |
| T007 | History commit bền vững, idempotency, barrier; không drop pending record hoặc worker completion |
| T008 | Graceful shutdown: dừng nhận việc, drain actual workers, flush theo hợp đồng và giữ lock đến khi an toàn |
| T009 | Fault injection: full queue, duplicate/stale ack, ghi lỗi, cancel, crash/restart, shutdown |
| T010 | Benchmark độ trễ GUI/worker và bộ nhớ, baseline đối chứng |
| T011 | Exact-head strict CI và nghiệm thu theo phạm vi; UAT thật tách riêng |

Luồng mục tiêu: Iced GUI → Persistence Controller → bounded command queue → single serialized writer → history/session/preferences → acknowledgment. Không để GUI chờ blocking I/O; không đưa queue không giới hạn hoặc giả định write completed trước durable acknowledgment. Giữ thứ tự lưu và recovery semantics đã được kiểm thử; nếu đổi semantics phải đặc tả/migration rõ ràng. Có thể tách nhiều commit nhỏ để kiểm thử.

##### Phase 3.5A — Foundation candidate (T002/T003)

Run 48271028985 trên 699e296: Resolve/Audit/Gitleaks PASS, original Clippy exit 0; strict_source và Windows/Linux Verify FAIL tại một hunk Rustfmt serial_writer.rs:184. Verify chưa tới test. Đã áp dụng đúng hunk, không sửa logic/gate. Kiểm tra CI của commit sửa trước khi chuyển T004–T006.

Spec baseline c213d46 đã PASS run 48269151512: Rust dependency audit 148182185561; resolve 148182186120; Gitleaks secret scan 148182186172; strict_source 148182776099; verify (ubuntu-24.04) 148182776162; verify (windows-2022) 148182776206; 10 conditional skips. Thêm [serial_writer.rs](crates/caro-storage/src/serial_writer.rs) vào public module caro-storage: std sync_channel(1) cho command và ACK, sole client giữ tối đa một outstanding, Arc giữ immutable payload, ID checked_add, Full/Closed/Disconnected không mất dữ liệu, ACK sai/duplicate fail closed giữ pending, worker panic là unknown outcome. Handler chỉ chạy tuần tự trên một thread; client không có blocking send/receive/join; owner join tách riêng. 10 regression tests authored với channel/barrier và timeout thay sleep. Chưa compile/test locally (không có Rust toolchain); exact new-head CI pending. Không thay GUI, engine, dependency, lockfile, version, schema hay workflow. Generic foundation chưa enforce payload byte cap hoặc structural generation/kind; typed adapter, saved snapshots, retry T004–T006. Audit xác nhận batch dùng history và recover_history (shared SQLite/JSONL); gui-history catalog và duplicate scan đọc shared history; session/settings có path riêng. T007 phải gate actual writer/reader tickets; T008 phải giữ lock và join ngoài update. Không có global single-writer guarantee hoặc durable pre-stage queue; dropping owner mà không join vẫn detach. Không nghiệm thu UAT/performance/release. T002/T003 chỉ đánh dấu verified sau CI đúng HEAD; sửa lỗi trước khi chuyển 3.5B.



##### Phase 3.5B — snapshot scheduling candidate (T004–T006)

Phase 3.5B repair: run 48343722112 on 2c9544f had failed Windows job 148445155821 and Ubuntu job 148445155851 at required rustfmt (three hunks in snapshot_writer.rs, one extra blank line in persistence_controller.rs); neither verify reached tests. Exact format-only commit 4812946, then a separate source review repair: compute retry-slot kind before moving the Operation into that slot, avoiding a move-before-borrow in assignment evaluation. No change to retry policy, tests or quality gates. Strict-source/audit were still running at the observation; new exact-head CI is required. All T004–T006 remain pending.

Baseline 15f8b0c exact run 48271971910 completed success: resolve 148191853053; Gitleaks secret scan 148191853656; Rust dependency audit 148191853704; strict_source 148192110060; verify (windows-2022) 148192110174; verify (ubuntu-24.04) 148192110179; 10 conditional skips. T002/T003 foundation accepted, not runtime lock acceptance. Added caro-storage::snapshot_writer with typed session/preferences commands, transport ID plus kind/generation stamp and Arc identity validation, checked structural generation, distinct desired/in-flight/saved snapshots. Conservative serialized payload bounds reserve 128 bytes for the version/generation envelope (session 1 MiB, preferences 64 KiB). Structural transition gate rejects conflicting proposed changes before mutation; same-generation clock changes may coalesce; five-second clock policy from last ACK, tombstone must ACK before new live session. Retry slots are bounded per kind, same immutable command, five attempts including initial, 250/500/1000/2000 ms delays (5 s ceiling), only Interrupted/WouldBlock/TimedOut automatic, others blocked until explicit retry; unknown transport/protocol outcomes fail closed and never auto-restart. Normal eligible preferences first then session; blocked preferences need not starve session; final force session first and does not bypass retry. Diagnostics are error kind and bounded counters, not raw payload/errors. Worker adapter for existing desktop Store and structural comparison for actual Session; 12 scheduler regression tests plus one desktop-typed fake-store test authored. No local Rust toolchain, candidate CI pending; tests not claimed passed. No runtime activation, no dual writer, no schema/dependency/lockfile/version/workflow/engine changes. T007 must enforce history barrier, actual batch/catalog exclusivity, and pre-mutation gating in Game; T008 must wire worker ownership, shutdown and lock lifetime. Until these pass keep existing synchronous GUI behavior. Payload caps bound serialized representation, not total memory; snapshot capture/serialization remain CPU work. No UAT/performance/release acceptance.

#### Phase 3.6–3.7 — Security acceptance

- Fault injection cho SQLite, journal, worker, checkpoint, queue, lỗi ghi, cancel, duplicate ack, process crash và restart; không dùng dữ liệu thật.
- Rà soát bounded aggregate memory, summary semantic validation, phần path/checkpoint còn hở, Windows reparse UAT và quyền truy cập.
- Security regression, dependency/secret scan, exact-head Windows/Linux; phân biệt hosted với UAT. Không tuyên bố security certification toàn diện.
- Tạo checkpoint tích hợp V14.38 đã nghiệm thu, master có Lean 4 và bản bỏ move evaluation; xử lý conflict theo contract, chạy lại tất cả cổng áp dụng trên tree hợp nhất.

#### Phase 4–8 — UI, replay và nghiệm thu

- Phase 4: UI/UX Pro Max, Rust Iced Design Framework, DESIGN.md, design-tokens.json, typography, spacing, màu, Dark/Light Mode, responsive layout, keyboard/focus và WCAG 2.2 AA nơi phù hợp. Chỉ tuyên bố đã dùng công cụ/skill nếu thật sự có và đã dùng.
- Phase 5: bàn cờ X/O, kích thước ô, input geometry, chuột/bàn phím, lượt chơi và nước đi cuối; không move grading.
- Phase 6: board-first history, tiến/lùi, về đầu/cuối, auto replay, stable match ID, validated cursor; không live/journal evaluation.
- Phase 7: đo/tối ưu GUI latency, SQLite, memory, worker, search cancellation và Self-play.
- Phase 8: regression, security audit, stress, UAT Windows/Linux, portable package, versioned RC, phê duyệt release.

### V15.0 — Advanced Search Engine

Kế hoạch theo thứ tự: (1) Threat Detection, (2) VCF, (3) VCT, (4) Principal Variation Search, (5) Proactive Defense & Move Ordering, (6) Transposition Table, (7) Iterative Deepening & Time Management, (8) Opening Book, (9) Tactical Regression Dataset, (10) Engine Strength Benchmark. Mục tiêu 10–15 ply trong thế cờ và ngân sách phù hợp; chỉ promote engine candidate khi có regression, benchmark đối chứng và resource evidence. Không đảm bảo luôn đạt depth hoặc bất bại.

### V16.0 — MultiPV, Engine Rating & Puzzle

Kế hoạch: MultiPV/alternative search diagnostics nội bộ; đo sức mạnh engine; tactical puzzle generator; puzzle training; difficulty calibration; training progress tracker; regression và acceptance. Rating chỉ ở cấp engine/toàn ván, không chấm điểm từng nước người chơi.

### V17.0 — Self-learning Engine

Kế hoạch: đa dạng khai cuộc Self-play → Learning Dataset → Evaluation Weight Optimization → Candidate Engine Generation → Arena Tournament → Champion–Challenger Evaluation → Automatic Promotion Gates → Engine Versioning & Rollback → Continuous Learning. Không tự thay champion nếu challenger chưa qua kiểm định. Không tự sửa mã/merge/phát hành ngoài thẩm quyền.

### V18.0–V20.0

| Version | Hạng mục dự kiến |
|---|---|
| V18.0 | Dataset Registry, Data Validation, Feature Extraction, Training Pipeline, Model Registry, AI Local |
| V19.0 | AI Coach Studio, phân tích chiến thuật chủ động, bài tập, giáo trình cá nhân hóa, Local/Cloud AI; không move grading |
| V20.0 | Production Architecture, Security Audit, Backup/Restore, đa nền tảng, cập nhật, Release Management |

V15–V20 là roadmap dự kiến, không phải đặc tả đã chấp nhận.

## 4. Nhánh song song, PR và tích hợp

- [PR #8](https://github.com/learn-rust-with-me/caro-lab/pull/8) Lean 4 Formal Verification đã merge tại 62a48cb; master Lean CI PASS. Mở rộng formal contract/differential fixtures theo phạm vi, không suy diễn proof cho toàn bộ engine.
- [PR #26](https://github.com/learn-rust-with-me/caro-lab/pull/26) Remove Move Evaluation đã merge tại 3c868a0; post-merge Rust/Lean PASS. Đây là quyết định bắt buộc giữ khi tích hợp các nhánh cũ.
- [PR #27](https://github.com/learn-rust-with-me/caro-lab/pull/27) SEAF consolidated integration, draft; hợp nhất chuỗi #5, #7, #9–#25. Tại lần kiểm tra trước, Lean 4 và standalone SDK PASS, Rust workspace chạy; cần xác minh lại đúng HEAD, cập nhật tương thích master sau #26, independent security review, sandbox/runtime UAT. Không merge từng PR stacked đã được consolidation thay thế một cách tự động. Không tự đóng các PR cũ trước quyết định nghiệm thu.
- PR #4 (adaptive bot learning) và #6 (deep bot/replay) là thử nghiệm riêng; cần kiểm tra sức mạnh, CI, conflict và no-move-evaluation trước merge. 
- 23 PR mở tại lần rà soát 2026-12-09: 22 draft và [PR #28](https://github.com/learn-rust-with-me/caro-lab/pull/28) README handoff (không draft). PR #28 head 628f5096: Lean push/PR PASS, Rust push/PR đang chạy tại thời điểm kiểm tra; chưa merge. Đây là snapshot; kiểm tra lại exact HEAD/CI trước quyết định.

## 5. Thứ tự ưu tiên từ checkpoint

| Ưu tiên | Việc |
|---|---|
| P0 | Kiểm tra exact HEAD/CI và PR đủ điều kiện; xử lý lỗi nếu có |
| P1 | Nghiệm thu T004–T006 candidate theo [Spec 018](specs/018-v14-39-async-persistence-worker/); sau PASS chuyển T007/T008 |
| P1 | Phase 3.6 Fault Injection |
| P1 | Phase 3.7 Security Acceptance |
| P1 | Tích hợp V14.38/V14.39/master và Lean 4 sau khi đủ điều kiện |
| P2 | Phase 4 Design System → Phase 5 Board → Phase 6 Replay |
| P2 | Phase 7 Performance → Phase 8 Release Acceptance |
| P2 | V15.0 Advanced Search Engine, sau đó V16–V20 |

## 6. Quality Gate và bằng chứng

Rust 1.100.1 được pin trong baseline. Không thêm dependency/permission nếu không có lý do. Giữ Cargo.lock thật và dùng `--locked`. Kiểm tra scripts/workflows hiện hành trước khi chạy lệnh. Quality gates tối thiểu cho candidate liên quan: Rustfmt, Cargo Check, Test, strict Clippy, Cargo Audit, Gitleaks trên Windows/Linux; Lean 4, independent strict_source và benchmark/stress/package verification khi được yêu cầu bởi phạm vi. Không tính conditional skips thành PASS. Chạy đầy đủ lại trên tree tích hợp. UAT 8 GiB/GUI, sức mạnh, bảo mật thực tế và release authorization tách riêng.

**Tài liệu bắt buộc theo phạm vi:** [Architecture roadmap](docs/V14-39-ARCHITECTURE-UI.md), [Cloud Security](docs/V14-39-CLOUD-SECURITY.md), [Spec 014](specs/014-v14-39-filesystem-security/), [Spec 015](specs/015-v14-39-storage-input-validation/), [Spec 016](specs/016-v14-39-storage-payload-boundaries/), [Spec 017](specs/017-v14-39-task-completion-safety/). Xem GitHub Actions để lấy exact-head evidence mới nhất.

## 7. Prompt tiếp tục (dùng trong hội thoại mới)

> Kết nối GitHub learn-rust-with-me/caro-lab. Đọc README.md trên nhánh dev/v14.39-architecture-ui (nếu nhánh phát triển chính đã đổi thì theo chỉ dẫn README của master). Kiểm tra HEAD, CI, PR và checkpoint thực tế; thực hiện công việc ưu tiên tiếp theo theo Spec Kit. Không tái tích hợp đánh giá nước đi; chỉ merge PR đủ điều kiện. Sau khi triển khai, cập nhật README với checkpoint, bằng chứng, blocker và công việc kế tiếp.

---

## Lịch sử dự án — các mốc trước đây

Các phần sau được giữ lại để tra cứu lịch sử. Các mô tả feature, version và trạng thái CI cũ không ghi đè roadmap, quyết định chủ dự án hoặc checkpoint ở đầu README.

### CARO LAB — V14.37 (0.14.37)

**Historical V14.37 status:** RC1 automated acceptance passed 12/12 jobs in run 48041305674. Version 0.14.37 is prepared for final exact-version CI, not yet published. Personal Windows target-machine UAT is waived by the project owner; hosted Windows/Linux checks remain required. See the release gate record for limitations.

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

Historical feature (removed in V14.38): automatic move rating, heuristic trend, and recommendation arrows in the match arena have been removed. The **Nhật ký** panel now shows move number, X/O and coordinate only, including during replay. Explicit per-move tactical ratings and Deep Review have also been removed from the desktop app. History and the match-result Elo chart open plain replay. Historical developer review crates and diagnostics are retained for offline engine tests only. See `docs/V14-27-STATUS.md` for the former implementation.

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

## Owner decision — remove move evaluation

The desktop app no longer exposes automatic or explicit per-move scoring, rating badges, heuristic trend charts, deep review, recommendation arrows, or their task/cache path. Keep plain history replay, match-level statistics/Elo (uncalibrated), voluntary offline Hint and current-position Coach. Engine evaluation, developer-only analysis and tests stay intact. Existing data is not deleted or migrated. Future feature integration must not reintroduce move evaluation UI without owner approval.
