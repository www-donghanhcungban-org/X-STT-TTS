# Changelog

## [Unreleased]

### Bảo mật

- Ghi rõ trọng số Zipformer 30M cấm dùng thương mại (CC BY-NC-ND 4.0).
- Hạn mức theo địa chỉ IP, tính trước khi kiểm khóa. Ghim digest cho image nền.

### Thay đổi

- **Phá vỡ tương thích:** cấu hình mặc định đổi từ `bilingual` sang `compact`. Tên model `whisper-1` và các giọng `vi-vais`, `af_heart`… chỉ có khi đặt `SPEECH_PROFILE=bilingual`.
- TinyASR và Whisper tự tăng âm lượng bản ghi nhỏ tiếng để không mất câu.
- Lỗi trả theo RFC 9457 với `request_id`, `trace_id`. Trường `error` giữ nguyên.
- Yêu cầu đến khi máy bận được xếp hàng ngắn theo thứ tự thay vì nhận 429 ngay.
- Khởi động bằng `python -m xspeech`. Biến môi trường sai thì thoát mã 2.
- Log dạng JSON, không chứa nội dung yêu cầu. Compose giới hạn log ở 50 MB.

- Gốc repo chuyển từ ứng dụng Xgold sang máy chủ STT và TTS. Giữ bản nguồn, test và migration Xgold trong archive/xgold.
- Cổng Python dùng uv, kiểm thử Node và Docker đi kèm. Các job của Xgold chạy tại đường dẫn lưu trữ.

### Thêm

- Cấu hình `compact`: TinyASR và DongLao-TTS cho tiếng Việt và Anh, có mốc từng từ.
- Whisper cho tiếng Anh chạy song song với TinyASR cho tiếng Việt, bật mặc định, tắt bằng `SPEECH_ENGLISH_STT=tinyasr`. Tự chuyển sang mô hình còn lại khi lỗi hoặc bận. Tiêu đề `X-Speech-Model` ghi mô hình đã dùng.
- Đặc tả `docs/openapi.json` và kiểm thử hợp đồng bằng Schemathesis.

- Nhận dạng Whisper và Zipformer, Silero VAD, xuất JSON, chữ và phụ đề.
- Giọng Việt VAIS, tiếng Anh Kokoro, kết nối VieNeu và CTranslate2 cục bộ.
- Cấu hình X-Studio, adapter DHCB và đo trên dữ liệu cục bộ.
