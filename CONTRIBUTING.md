# Đóng góp

1. Cài Rust (bản ghim trong `rust-toolchain.toml`), trình biên dịch C++, FFmpeg, uv và `cargo-llvm-cov`. Chạy `bash scripts/fetch-sherpa.sh` một lần. Bật kiểm tra trước commit và kiểm tra tiêu đề bằng `git config core.hooksPath .husky`.
2. Tạo nhánh từ `main`. Mỗi thay đổi một PR, dùng [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/).
3. Thêm ca thử, gồm cả đầu vào sai. Chạy `bash scripts/dev-task.sh gate` trước khi mở PR.
4. Khi đổi cách gọi mô hình, chạy thêm `cargo test --features weights` với trọng số thật.
5. Khi thêm thư viện, ghi tên, giấy phép, lý do và cách thay thế đã xét vào PR. Thư viện phải còn được bảo trì và không tự gửi dữ liệu ra ngoài. Chạy `cargo deny check licenses` và `cargo audit`.

Không đưa khóa, bản ghi, trọng số hay văn bản người dùng vào Git. Không force-push nhánh `main` hoặc nhánh đã có người khác dùng. Thay đổi giấy phép hoặc yêu cầu thiết bị phải cập nhật trong [báo cáo mô hình](docs/research/models.md).

Bản lưu trữ Xgold có kiểm thử riêng trong `archive/xgold`.

### PR của Dependabot

Tiền tố `build(deps)` áp dụng cho cả bốn hệ sinh thái. Khi Cargo.lock thêm crate, kể cả phụ thuộc gián tiếp, người duyệt kiểm tra nguồn và giấy phép rồi bổ sung dòng `- [x] Phụ thuộc mới: tên-crate` vào mô tả PR. Job `commits` chạy lại khi mô tả đổi. Không miễn kiểm tra cho bot.
