# CARO LAB 0.3.0 — P1 preview

Rust + Iced 0.13. Run `cargo run --release` from project. Test `cargo test`; check `cargo clippy --all-targets`. Source has not been compiled in the delivery environment.

## Features
- PvP/PvE, 3 difficulty levels, square board, replay, offline hints, optional ChatGPT coach.
- Clock: off / 5 / 10 minutes per participant; timeout recorded; undo only in untimed non-Swap2 games. Replay of archived games disabled during active timed games.
- Heatmap: red marks opponent immediate wins or high heuristic threats (not exhaustive proof).
- Training Elo starts at 1200, K=32; bot baseline 1000/1400/1800 assumed, not calibrated. Last 16 ratings shown as bars. PvP stats remain by X/O.
- Swap2: first participant places X/O/X, second chooses color or adds O/X, then first chooses color; O moves next. Exact-five rules. Bot chooses color heuristically and does not choose add-pair option itself. The person choosing first/second is the opening participant, not necessarily final color.
- Renju beta: X overline and directional double-three/double-four detection, O >=5; not full RIF adjudication or tournament opening. False positives/negatives possible. Forbidden moves are prevented rather than adjudicated as losses.

## History
`data/history/YYYY-MM-DD.jsonl` in the project, local date at completion. All completed games (including timeouts) stored; unfinished games are not persisted. The path is anchored to the build-time Cargo manifest directory. Rebuild if moving project. JSONL files are ignored by Git. Old LOCALAPPDATA history is not migrated automatically. Replay reads all daily files in date order.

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
