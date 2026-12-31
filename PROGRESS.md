# X-STT-TTS · 31/12/2026

## Hiện tại

PR #54 (nháp, nhánh `feat/speech-server`) có API giọng nói nội bộ với ba cấu hình: `compact` (mặc định), `bilingual` và `vi-cpu`. Chưa triển khai production. Xgold nằm trong archive/xgold, không có thao tác CSDL.

Cấu hình `compact` dùng TinyASR và DongLao-TTS. Chủ dự án yêu cầu chuyển thành mặc định ngày 31/12/2026.

Mặc định nạp thêm Whisper cho tiếng Anh, chạy song song và dự phòng hai chiều. `SPEECH_ENGLISH_STT=tinyasr` để bỏ.

## Bằng chứng

- [Phép đo và 10 ứng viên](docs/research/models.md), [ADR 0017](docs/adr/0017-compact-profile.md), [D-001 đến D-008](docs/autopilot/DECISIONS.md).
- `bash scripts/dev-task.sh gate` xanh. `scripts.smoke` chạy với trọng số thật cho cả ba cấu hình.
- `xt.py blueprint-status BLUEPRINT.md --run` chạy lại lệnh bằng chứng của từng mục đã tick.

## Còn mở trước khi phục vụ thật

- Chọn giọng cụ thể trong 655 giọng DongLao cho từng ứng dụng sau khi nghe.
- Thử trên GPU đích và dữ liệu được phép của DHCB, X-Studio. Tích hợp thật trong hai ứng dụng.
- Người sửa `.env.example`: đổi `SPEECH_PROFILE` sang `compact`, bổ sung biến mới theo bảng trong README (BASE-CFG-003).
- 32 mục MUST còn mở trong BLUEPRINT.md. PR #43 là bản phát hành Xgold cũ, không dùng để phát hành máy chủ.
