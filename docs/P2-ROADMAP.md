# P2 — Engine mạnh và tự đấu

Mục tiêu: tăng sức mạnh bot có thể đo lường, không tuyên bố bất bại. Các mốc là sprint đề xuất, không phải cam kết thời gian.

| Sprint | Hạng mục | Tiêu chí nghiệm thu |
|---|---|---|
| 1 | Tách engine thành crate; benchmark, bộ thế cờ chuẩn; sửa Renju beta và kiểm thử Swap2 | Test luật và khai cuộc qua toàn bộ fixture; kết quả tái lập theo seed |
| 2 | Iterative deepening, deadline/cancel, Zobrist, transposition table, move ordering | Không vượt deadline quá 100 ms ở p95 trên máy chuẩn; không trả nước sai |
| 3 | VCF/VCT, threat-space search, proof validation | Giải >=95% bộ thế thắng bắt buộc đã gán nhãn, không báo thắng sai |
| 4 | Self-play CLI, parallel CPU workers, checkpoint, JSONL dataset | 1000 ván hoàn thành, seed/model/rule/time budget lưu đầy đủ, không nước sai |
| 5 | Tối ưu trọng số heuristic, gauntlet, opening book | Đấu >=400 ván cân bằng màu với engine v3; tỷ lệ điểm >55%, báo khoảng tin cậy |
| 6 | Expert profile, coach review, regression, packaging | RAM <= 512 MiB cho engine (mục tiêu), UI không treo, rollback cấu hình |

## Kiến trúc dự kiến
- `crates/caro-core`: Board, Rules, Opening, Move validation.
- `crates/caro-engine`: Search, TT, threats, evaluation.
- `crates/caro-trainer`: Self-play, dataset, arena, weight optimizer.
- `crates/caro-ui`: Iced, replay, progress.
- `data/selfplay/YYYY-MM-DD/`: game JSONL, benchmark and model manifests.

## Đo lường
NPS, độ sâu, p50/p95 thời gian, RAM, tỷ lệ nước hợp lệ, puzzle accuracy, điểm đối đầu, rating theo từng luật và ngân sách thời gian. Elo hiện tại chỉ là chỉ số luyện tập với rating bot giả định. Không trộn rating giữa các luật khi xây dựng benchmark.

## AI Coach
LLM chỉ giải thích PV (principal variation) và các nước đã được engine xác nhận; không sử dụng câu trả lời tự do làm nguồn nước đi. Offline là mặc định. Không lưu API key vào lịch sử.

## Rủi ro
Renju cần phân tích đệ quy open-three giả, double-four cùng hướng, các trường hợp ngoại lệ; Swap2 cần chiến lược chọn màu/thêm hai quân. Self-play không chứng minh bất bại; tìm kiếm có giới hạn có thể bỏ sót thắng bắt buộc. Chỉ đánh dấu hoàn thành khi có kết quả benchmark thực tế.

## V5
Implemented experimental opening book, seeded symmetry/offset selection, paired color-swapped evaluation profiles, seeded equal-score ordering, and duplicate marking. Next: benchmark profiles against a frozen baseline, diversify deeper openings, deduplicate position-level datasets, implement held-out validation and weight acceptance gate. No automatic weight learning yet.
