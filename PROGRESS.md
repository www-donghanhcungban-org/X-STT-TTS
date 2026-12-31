# X-STT-TTS · 31/12/2026

## Hiện tại

PR #54 (nháp, nhánh `feat/speech-server`) có API giọng nói nội bộ với ba cấu hình: `bilingual` (mặc định), `vi-cpu` và `compact`. Chưa triển khai production. Xgold nằm trong archive/xgold, không có thao tác CSDL.

Cấu hình `compact` dùng TinyASR và DongLao-TTS, là lựa chọn được đề xuất cho CPU. Đang chờ chủ dự án nghe và chọn trong 10 ứng viên trước khi đổi mặc định.

## Bằng chứng

- [Phép đo và 10 ứng viên](docs/research/models.md), [ADR 0017](docs/adr/0017-compact-profile.md), [D-001 đến D-005](docs/autopilot/DECISIONS.md).
- `bash scripts/dev-task.sh gate` xanh. `scripts.smoke` chạy với trọng số thật cho cả ba cấu hình.
- `xt.py blueprint-status BLUEPRINT.md --run` chạy lại lệnh bằng chứng của từng mục đã tick.

## Còn mở trước khi phục vụ thật

- Người nghe duyệt giọng, rồi quyết định cấu hình mặc định.
- Thử trên GPU đích và dữ liệu được phép của DHCB, X-Studio. Tích hợp thật trong hai ứng dụng.
- Bổ sung biến mới vào `.env.example` theo bảng trong README (BASE-CFG-003).
- 32 mục MUST còn mở trong BLUEPRINT.md. PR #43 là bản phát hành Xgold cũ, không dùng để phát hành máy chủ.
