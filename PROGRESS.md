# X-Speech · 01/01/2027

## Hiện tại

Máy chủ giọng nói viết bằng Rust đã vào `main` qua PR 55, đổi tên từ X-STT-TTS sang X-Speech qua PR 60: một tệp chạy `xspeech`, ba cấu hình `compact` (mặc định), `bilingual`, `vi-cpu`. API, biến môi trường, tên mô hình và giọng giữ nguyên. Chưa triển khai production. Xgold nằm trong archive/xgold, không có thao tác CSDL.

Đã xóa mã Python. `xt.yaml`, CI, CodeQL và Dependabot đã chuyển sang Rust, chủ dự án duyệt ngày 31/12/2026.

## Bằng chứng

- [ADR 0018](docs/adr/0018-rust-server.md) có bảng đối chiếu với bản Python. [Phép đo mô hình](docs/research/models.md), [quyết định D-001 đến D-021](docs/autopilot/DECISIONS.md).
- `cargo test --features weights,accelerated`: 104 ca, 9 ca cần trọng số, phủ 100% dòng và 100% hàm trong `src/` (đo bằng cargo-llvm-cov, chưa đo theo nhánh). `cargo test` không cần trọng số.
- Schemathesis: 226 ca, không lỗi. Image chạy chỉ đọc, không mạng, không quyền.
- `bash scripts/dev-task.sh gate` xanh với bộ lệnh Rust, phủ 87% dòng khi không có trọng số (ngưỡng 85%). `cargo audit` sạch, có 6 mục miễn trừ kèm lý do trong `.cargo/audit.toml`.
- Quét image: 0 mục CRITICAL. Phần kiểm hằng tuần chạy tay ngày 31/12/2026 tại 51d5d0a xanh, gồm cài bằng `scripts/install-vps.sh` rồi nói, nghe thật với trọng số.
- `.github/rulesets/main.json` chép từ ruleset đang bật của `main`, GitHub không tự đọc tệp này.
- `xt.py blueprint-status BLUEPRINT.md --run` chạy lại lệnh bằng chứng của từng mục đã tick.

## Còn mở trước khi phục vụ thật

- Thử trên GPU thật. Đo tốc độ trên VPS ARM64 (CI đã dịch và chạy ca thử trên ARM64). Tích hợp thật trong DHCB, X-Studio với dữ liệu được phép.
- Người sửa `.env.example`: đổi `SPEECH_PROFILE` sang `compact`, bổ sung biến mới theo bảng trong README (BASE-CFG-003).
- Bỏ miễn trừ `zip` 2.6.1 khi `sherpa-onnx-sys` nâng lên `zip` 9.
- Còn 7 MUST. Ngoài BASE-CFG-003 còn BASE-GATE-009 (duyệt thay đổi cổng), PRF-API-001 (bắt buộc api-contract), BASE-REPO-006 (phát hành) và ba mục cần kiểm tiếp dưới đây. PR #43 thuộc Xgold.

## Bàn giao 01/01/2027

PR #61 đã gộp. Đã thực hiện bốn thay đổi chủ dự án duyệt ngày 31/12/2026.

- BASE-DEP-003. Rust 1.101.0 khớp manifest stable và rustc trong image build. CI hằng tuần so cả bản vá. Cần xác nhận yêu cầu vòng đời hỗ trợ trong blueprint.
- BASE-GATE-005. Job hằng tuần và chạy tay tải ba cấu hình vào cùng thư mục. Chạy cục bộ `cargo test --locked --features weights --test weights -- --test-threads=1` đạt 8/8. Sherpa cảnh báo bỏ qua U+032A khi thử giọng. Chưa chạy trên mọi PR. Ca accelerated cần SPEECH_CT2_DIR riêng.
- BASE-REPO-005. Hook commit-msg dùng chung quy tắc với CI, cách bật trong CONTRIBUTING.md. Từng bản clone cần bật hook.
- BASE-DEP-004. Đối chiếu sáu mã với OSV ngày 01/01/2027. Chủ dự án duyệt đến hết 31/03/2027 UTC. `python3 scripts/check-audit.py` và `cargo audit` đạt. Kiểm tra hạn trên PR và hằng tuần.

Chủ dự án còn thêm api-contract, commits, image-scan, licenses vào ruleset main và chép lại .github/rulesets/main.json. Độ phủ 100% ở trên đo tại PR 55, chưa đo lại sau PR 56 và 58.
