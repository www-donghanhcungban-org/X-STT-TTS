# X-Speech · 31/12/2026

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
- 8 mục MUST còn mở trong BLUEPRINT.md: bản Rust ghim đã cũ (BASE-DEP-003), ca thử với trọng số chưa chạy trong CI (BASE-GATE-005), hook tên commit chưa bật ở máy (BASE-REPO-005), `api-contract` chưa bắt buộc trong ruleset (PRF-API-001), `.env.example` (BASE-CFG-003), người duyệt và hạn của ngoại lệ lỗ hổng (BASE-DEP-004), bắt buộc người duyệt khi đổi cấu hình cổng (BASE-GATE-009), phát hành phiên bản (BASE-REPO-006). PR #43 là bản phát hành Xgold cũ, không dùng để phát hành máy chủ.
