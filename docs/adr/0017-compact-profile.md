---
status: accepted
implementation-status: done
date: 2026-12-31
---

# ADR 0017 · Cấu hình compact với TinyASR và DongLao-TTS

## Bối cảnh

Giọng Việt mặc định khó nghe rõ, Whisper Turbo chậm trên CPU và sai nhiều với tiếng Việt. Zipformer nhanh nhưng trọng số cấm dùng thương mại. X-Studio và DHCB cần cả tiếng Việt lẫn tiếng Anh trên máy không có GPU.

## Lựa chọn

1. TinyASR và DongLao-TTS, chung một tiến trình.
2. VietASR 68M và Supertonic 3, đều chạy trên Sherpa-ONNX đang có.
3. Giữ Whisper và thay VAIS bằng VieNeu chạy riêng.

## Quyết định

Chọn phương án 1 làm cấu hình tùy chọn `compact`. Phương án này có WER thấp nhất, RAM thấp nhất và giấy phép rõ nhất trong [phép đo](../research/models.md). Giữ `bilingual` làm mặc định vì chưa có người nghe duyệt giọng.

- TinyASR không có bản đóng gói cho Python. Build thư viện từ commit cố định và gọi qua C API, kiểm phiên bản lúc nạp. Trọng số lấy cùng commit, có SHA-256.
- DongLao dùng gói `donglaotts-rs` ghim phiên bản. Chỉ mở các giọng dựng sẵn. Không mở chức năng sao chép giọng.
- Seed cố định để kết quả lặp lại được và dễ lưu cache.

## Hệ quả và đường lùi

Image cần thêm giai đoạn build Rust. Hai dự án còn mới nên có thể đổi API, việc ghim phiên bản giới hạn rủi ro này. Đặt lại `SPEECH_PROFILE=bilingual` và khởi động lại để quay về, không phải chuyển đổi dữ liệu.
