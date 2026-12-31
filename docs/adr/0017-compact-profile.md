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

Chọn phương án 1 làm cấu hình `compact`. Phương án này có WER thấp nhất, RAM thấp nhất và giấy phép rõ nhất trong [phép đo](../research/models.md). Ban đầu cấu hình này là tùy chọn. Cùng ngày, chủ dự án xem số đo và yêu cầu chuyển thành mặc định (D-006). Chủ dự án sau đó yêu cầu thêm Whisper cho tiếng Anh, có dự phòng hai chiều, và bật mặc định (D-007, D-008). `SPEECH_ENGLISH_STT=tinyasr` trả về bản nhẹ khoảng 350 MiB RAM. `bilingual` và `vi-cpu` vẫn dùng được khi đặt rõ `SPEECH_PROFILE`.

- TinyASR không có bản đóng gói cho Python. Build thư viện từ commit cố định và gọi qua C API, kiểm phiên bản lúc nạp. Trọng số lấy cùng commit, có SHA-256.
- DongLao dùng gói `donglaotts-rs` ghim phiên bản. Chỉ mở các giọng dựng sẵn. Không mở chức năng sao chép giọng.
- Seed cố định để kết quả lặp lại được và dễ lưu cache.

## Hệ quả và đường lùi

Image cần thêm giai đoạn build Rust, chạy bằng Python cần Rust trên máy. Bên gọi đang dùng `whisper-1`, `vi-vais` hoặc giọng Kokoro phải đổi tên hoặc giữ `SPEECH_PROFILE=bilingual`. Máy chủ từ chối khởi động nếu còn `SPEECH_ZIPFORMER=1`, `SPEECH_CT2_DIR` hoặc CUDA mà chưa đặt cấu hình tương ứng, để tránh đổi mô hình âm thầm. Hai dự án còn mới nên có thể đổi API, việc ghim phiên bản giới hạn rủi ro này. Đặt lại `SPEECH_PROFILE=bilingual` và khởi động lại để quay về, không phải chuyển đổi dữ liệu.
