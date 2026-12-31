# X-STT-TTS · 31/12/2026

## Hiện tại

Đã triển khai API nội bộ và thử CPU. Chưa triển khai production. Xgold được chuyển nguyên mã và migration từ 426ffc4 vào archive/xgold. Không có thao tác CSDL.

Đã thêm cấu hình CPU thuần Việt, phân loại TinyASR và VieNeu, đo thêm Whisper Small và tài nguyên theo số luồng.

## Bằng chứng

- [Đo STT và TTS](docs/research/models.md). Container chạy với UID 10001, mạng tắt và hệ thống tệp chỉ đọc, dùng thư mục model đã tải. Một lượt tổng hợp Việt đọc lại sai một âm tiết.
- `bash scripts/dev-task.sh gate` kiểm bản wheel, mypy strict, Ruff, pytest và coverage cả nhánh. Các phép thử model thật riêng biệt trong README.
- [D-001 đến D-004](docs/autopilot/DECISIONS.md) và [ADR 0016](docs/adr/0016-local-speech.md).

## Còn mở trước khi phục vụ thật

Xác minh quyền từng giọng và trọng số, chạy GPU đích, nghe duyệt mù, đo dữ liệu được phép theo miền, độ trễ dưới tải và giới hạn tài nguyên. Kiểm thử riêng hai ứng dụng trước khi bật provider. Xử lý các điều kiện phát hành còn mở của BLUEPRINT.md. PR #43 là bản phát hành Xgold cũ, không dùng để phát hành máy chủ.
