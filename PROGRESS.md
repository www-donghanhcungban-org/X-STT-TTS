# X-STT-TTS · 31/12/2026

## Hiện tại

Máy chủ giọng nói đã viết lại bằng Rust trên nhánh `seeker/nice-edison-5yrpqn`: một tệp chạy `xspeech`, ba cấu hình `compact` (mặc định), `bilingual`, `vi-cpu`. API, biến môi trường, tên mô hình và giọng giữ nguyên. Chưa triển khai production. Xgold nằm trong archive/xgold, không có thao tác CSDL.

Mã Python trong `xspeech/`, `tests/*.py`, `scripts/*.py` **còn giữ lại và không được image dùng nữa**. Chờ chủ dự án duyệt mới xóa, vì phải đổi cùng lúc cổng kiểm tra (`xt.yaml`) và CI.

## Bằng chứng

- [ADR 0018](docs/adr/0018-rust-server.md) có bảng đối chiếu với bản Python. [Phép đo mô hình](docs/research/models.md), [quyết định D-001 đến D-010](docs/autopilot/DECISIONS.md).
- `cargo test --features weights,accelerated`: 93 ca, phủ 100% dòng và 100% hàm trong `src/` (đo bằng cargo-llvm-cov, chưa đo theo nhánh). `cargo test` không cần trọng số.
- Schemathesis: 226 ca, không lỗi. Image chạy chỉ đọc, không mạng, không quyền.
- `bash scripts/dev-task.sh gate` vẫn kiểm bản Python.

## Đang chờ người quyết

- Xóa bản Python và chuyển `xt.yaml`, `ci.yml`, `codeql.yml`, `dependabot.yml` sang Rust. Trước khi đổi, job `speech` trong CI sẽ đỏ vì bước cuối gọi `python` trong image. Sau khi đổi, sửa lệnh bằng chứng của các mục đã tick trong BLUEPRINT.md.
- `cargo audit` báo 6 lỗ hổng, đều ở `zip` 2.6.1 mà `sherpa-onnx-sys` chỉ dùng lúc dịch. Chưa có bản vá từ Sherpa. Cần duyệt miễn trừ trước khi đưa vào CI.

## Còn mở trước khi phục vụ thật

- Chọn giọng cụ thể trong 655 giọng DongLao cho từng ứng dụng sau khi nghe.
- Thử trên GPU thật và Linux aarch64. Tích hợp thật trong DHCB, X-Studio với dữ liệu được phép.
- Người sửa `.env.example`: đổi `SPEECH_PROFILE` sang `compact`, bổ sung biến mới theo bảng trong README (BASE-CFG-003).
- 32 mục MUST còn mở trong BLUEPRINT.md. PR #43 là bản phát hành Xgold cũ, không dùng để phát hành máy chủ.
