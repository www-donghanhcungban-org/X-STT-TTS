# X-STT-TTS · 31/12/2026

## Hiện tại

Máy chủ giọng nói đã viết lại bằng Rust trên nhánh `seeker/nice-edison-5yrpqn`: một tệp chạy `xspeech`, ba cấu hình `compact` (mặc định), `bilingual`, `vi-cpu`. API, biến môi trường, tên mô hình và giọng giữ nguyên. Chưa triển khai production. Xgold nằm trong archive/xgold, không có thao tác CSDL.

Đã xóa mã Python. `xt.yaml`, CI, CodeQL và Dependabot đã chuyển sang Rust, chủ dự án duyệt ngày 31/12/2026. Chưa mở PR nên CI mới chưa chạy trên GitHub lần nào.

## Bằng chứng

- [ADR 0018](docs/adr/0018-rust-server.md) có bảng đối chiếu với bản Python. [Phép đo mô hình](docs/research/models.md), [quyết định D-001 đến D-012](docs/autopilot/DECISIONS.md).
- `cargo test --features weights,accelerated`: 93 ca, phủ 100% dòng và 100% hàm trong `src/` (đo bằng cargo-llvm-cov, chưa đo theo nhánh). `cargo test` không cần trọng số.
- Schemathesis: 226 ca, không lỗi. Image chạy chỉ đọc, không mạng, không quyền.
- `bash scripts/dev-task.sh gate` xanh với bộ lệnh Rust, phủ 87% dòng khi không có trọng số (ngưỡng 85%). `cargo audit` sạch, có 6 mục miễn trừ kèm lý do trong `.cargo/audit.toml`.
- `xt.py blueprint-status BLUEPRINT.md --run` chạy lại lệnh bằng chứng của từng mục đã tick.

## Còn mở trước khi phục vụ thật

- Chọn giọng cụ thể trong 655 giọng DongLao cho từng ứng dụng sau khi nghe.
- Thử trên GPU thật và Linux aarch64. Tích hợp thật trong DHCB, X-Studio với dữ liệu được phép.
- Người sửa `.env.example`: đổi `SPEECH_PROFILE` sang `compact`, bổ sung biến mới theo bảng trong README (BASE-CFG-003).
- Bỏ miễn trừ `zip` 2.6.1 khi `sherpa-onnx-sys` nâng lên `zip` 9.
- 32 mục MUST còn mở trong BLUEPRINT.md. PR #43 là bản phát hành Xgold cũ, không dùng để phát hành máy chủ.
