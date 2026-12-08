### CARO LAB — Competitive AI Studio

#### 1. Giới thiệu dự án

CARO LAB là ứng dụng cờ Caro (Gomoku) đa nền tảng, được phát triển bằng ngôn ngữ lập trình Rust và thư viện giao diện đồ họa Iced. Dự án kết hợp trò chơi chiến thuật truyền thống với trí tuệ nhân tạo, hướng tới xây dựng một môi trường thi đấu, luyện tập, phân tích chiến thuật và nghiên cứu khả năng tự cải thiện của AI thông qua quá trình tự thi đấu.

Ứng dụng được thiết kế theo phương pháp Design System của UI UX Pro Max, với giao diện hiện đại, trực quan, hiệu năng cao và khả năng mở rộng lâu dài.

CARO LAB hướng tới hoạt động hoàn toàn offline, không yêu cầu GPU, đồng thời hỗ trợ tích hợp ChatGPT để nâng cao khả năng phân tích và huấn luyện người chơi.

#### 2. Mục tiêu dự án

Xây dựng ứng dụng cờ Caro chuyên nghiệp, có hiệu năng cao và tiêu thụ ít tài nguyên.

Phát triển AI Engine với nhiều cấp độ từ cơ bản đến chuyên gia.

Xây dựng môi trường luyện tập và cải thiện tư duy chiến thuật cho người chơi.

Phát triển hệ thống AI tự thi đấu, tự đánh giá và hướng tới tự cải thiện sức mạnh.

Thu thập, chuẩn hóa và quản lý dữ liệu thi đấu phục vụ nghiên cứu AI.

Xây dựng kiến trúc phần mềm modular, dễ bảo trì, kiểm thử và mở rộng.

Hướng tới phát triển một Gomoku Engine có sức mạnh thi đấu vượt trội so với người chơi thông thường.

#### 3. Chức năng chính

##### 3.1. Hệ thống thi đấu

Người chơi với người chơi (PvP).

Người chơi với máy (PvE).

Bot đấu với Bot có quan sát trực tiếp.

Bot đấu với Bot không quan sát, tự động thu thập dữ liệu.

Lựa chọn đi trước hoặc đi sau.

Đồng hồ thi đấu.

Hoàn tác nước đi.

Gợi ý nước đi.

Hiển thị các vị trí nguy hiểm trên bàn cờ.

Xem lại diễn biến ván đấu.

##### 3.2. Hệ thống luật chơi

Caro: Chuỗi đúng năm quân liên tiếp không bị đối phương chặn ở cả hai đầu.

Freestyle: Chuỗi từ năm quân liên tiếp trở lên được tính là chiến thắng.

Renju: Bộ luật hạn chế lợi thế của người đi trước, hiện ở giai đoạn hoàn thiện.

Swap2: Cơ chế khai cuộc và lựa chọn màu quân nhằm cân bằng lợi thế thi đấu.

Custom Opening Rules: Tùy chỉnh giới hạn nước đi khai cuộc.

##### 3.3. Artificial Intelligence Engine

AI Engine được xây dựng với ba cấp độ:

Cấp độ

Thuật toán

Đối tượng

Cơ bản

Heuristic Evaluation

Người mới

Nâng cao

Minimax và Alpha-Beta Pruning

Người chơi có kinh nghiệm

Rất khó

Expert Search Engine

Người chơi chuyên sâu

Engine sử dụng các kỹ thuật nhận diện mẫu chiến thuật, đánh giá thế cờ, dự đoán nước đi, sắp xếp ứng viên và tìm kiếm chiến thuật.

Hệ thống hỗ trợ nhiều phong cách AI, bao gồm Balanced AI, Attack AI và Defense AI, giúp đa dạng hóa chiến thuật thi đấu.

##### 3.4. AI Self-play Training

Hệ thống Self-play cho phép các bot ở cấp độ cao nhất tự động thi đấu với nhau nhằm tạo dữ liệu phục vụ nghiên cứu và tối ưu AI.

Các chức năng bao gồm:

Tự động tổ chức nhiều ván đấu liên tiếp.

Đa dạng hóa thế cờ khai cuộc bằng Opening Book.

Sử dụng nhiều bộ trọng số đánh giá chiến thuật.

Seeded Search để tăng tính đa dạng và khả năng tái lập.

Paired Matches để giảm ảnh hưởng của lợi thế đi trước.

Phát hiện dữ liệu trùng lặp.

Chuẩn hóa dữ liệu theo tính đối xứng của bàn cờ.

Ghi nhận toàn bộ nước đi và kết quả thi đấu.

Thu thập dữ liệu phục vụ quá trình tối ưu AI Engine.

Trong các giai đoạn phát triển tiếp theo, hệ thống sẽ hướng tới mô hình Champion–Challenger, cho phép các phiên bản AI mới cạnh tranh với phiên bản hiện tại trước khi được chấp nhận thay thế.

##### 3.5. ChatGPT AI Coach

Tích hợp OpenAI API để xây dựng trợ lý huấn luyện chiến thuật thông minh.

Phân tích thế cờ hiện tại.

Giải thích ưu điểm và nhược điểm của từng nước đi.

Phát hiện sai lầm chiến thuật.

Đề xuất phương án tấn công và phòng thủ.

Phân tích lại ván đấu đã hoàn thành.

Hỗ trợ xây dựng lộ trình luyện tập theo trình độ người chơi.

ChatGPT đóng vai trò hỗ trợ phân tích và giải thích, trong khi AI Engine chịu trách nhiệm tính toán, xác thực và thực hiện nước đi.

##### 3.6. Match History & Analytics

Hệ thống quản lý lịch sử và phân tích dữ liệu thi đấu bao gồm:

Lưu lịch sử theo ngày ngay trong thư mục project.

Ghi nhận từng nước đi dưới định dạng JSONL.

Thống kê số ván thắng, thua và hòa.

Theo dõi điểm Elo.

Biểu đồ tiến bộ của người chơi.

Xem lại các ván đấu.

Phân tích hiệu quả của từng chiến thuật và phiên bản AI.

Quản lý dữ liệu Self-play phục vụ huấn luyện.

#### 4. Công nghệ sử dụng

Thành phần

Công nghệ

Programming Language

Rust

GUI Framework

Iced

UI/UX Design

UI UX Pro Max Design Methodology

Software Architecture

Modular Architecture

Application Architecture

Elm Architecture

AI Search

Minimax, Negamax, Alpha-Beta Pruning

AI Evaluation

Heuristic, Pattern Recognition

AI Integration

OpenAI API

Data Serialization

Serde

Data Storage

JSON, JSONL

Build System

Cargo

Testing

Rust Unit Test

Version Control

Git

Hardware Acceleration

CPU-based Processing

#### 5. Nguyên tắc thiết kế

Offline First: Các chức năng thi đấu và AI Engine không phụ thuộc Internet.

Performance First: Tối ưu CPU, RAM và tốc độ xử lý.

Modular Architecture: Phân tách giao diện, thuật toán, dữ liệu và hệ thống huấn luyện.

Data-driven Development: Sử dụng dữ liệu thi đấu để đánh giá và cải tiến AI.

Reproducibility: Cho phép tái hiện các phiên tự thi đấu bằng seed và cấu hình engine.

User-centered Design: Ưu tiên trải nghiệm người dùng, tính trực quan và khả năng sử dụng.

Extensibility: Cho phép tích hợp thuật toán, bộ luật và mô hình AI mới.

Fair Play: AI phải tuân thủ luật chơi, không gian lận hoặc thay đổi trạng thái bàn cờ trái phép.

#### 6. Định hướng phát triển dài hạn

CARO LAB hướng tới trở thành nền tảng nghiên cứu và phát triển AI chuyên biệt cho các trò chơi chiến thuật, thông qua việc triển khai:

Iterative Deepening.

Zobrist Hashing.

Transposition Table.

Threat Space Search.

Victory by Continuous Four (VCF).

Victory by Continuous Threat (VCT).

Parallel Search và Parallel Self-play.

Genetic Algorithm.

Automatic Weight Optimization.

Reinforcement Learning.

Champion–Challenger System.

AI Model Version Management.

Engine Benchmark System.

Training Dashboard.

Automatic Checkpoint & Resume Training.

NNUE Evaluation.

Mục tiêu dài hạn là xây dựng một AI Engine có khả năng liên tục cải thiện thông qua tự thi đấu, tối ưu chiến thuật và kiểm chứng sức mạnh bằng các bài benchmark độc lập.

#### 7. Tầm nhìn dự án

CARO LAB không chỉ là một trò chơi cờ Caro mà còn là một phòng thí nghiệm trí tuệ nhân tạo, nơi kết hợp Software Engineering, System Engineering, Game Theory, Search Algorithms và Machine Learning để nghiên cứu khả năng ra quyết định và tự cải thiện của hệ thống AI.

Play. Analyze. Learn. Evolve.