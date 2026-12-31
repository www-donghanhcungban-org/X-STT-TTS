---
status: accepted
implementation-status: in-progress
date: 2026-12-31
---

# ADR 0016 · Tách máy chủ giọng nói khỏi ứng dụng giá vàng

## Bối cảnh

Người dùng cần STT và TTS dùng chung trên CPU hoặc GPU. Nhánh gốc chứa Xgold. Hai ứng dụng cần một ranh giới HTTP hẹp để chọn provider mà không đưa khóa cho trình duyệt. Cần giữ khả năng vận hành khi không có Internet.

## Lựa chọn

1. Dịch vụ Python độc lập dùng FastAPI, FFmpeg và Sherpa-ONNX. Có thể đóng gói một tiến trình với VAD, Whisper, VITS và Kokoro.
2. Gắn thêm các tiến trình model vào Next.js hiện có. Tăng chi phí vận hành và làm hai sản phẩm không liên quan phụ thuộc lịch phát hành của nhau.
3. Chỉ dùng CT2 và máy chủ TTS tách riêng. Thuận tiện nếu có GPU, thêm gánh nặng chuẩn bị checkpoint và kết nối nội bộ trên máy CPU.

## Quyết định

Chọn phương án 1, giữ lựa chọn CT2 và VieNeu tự host. Cho phép chọn Zipformer chỉ khi bật rõ ràng. Mỗi tác vụ STT và TTS có một vị trí trong từng tiến trình vì nhận dạng thay đổi cấu hình ngôn ngữ và VAD có trạng thái. Tách khâu cấp phát trọng số khỏi suy luận. Xem [phép đo và nguồn](../research/models.md).

## Hệ quả và đường lùi

Không nạp lại model mỗi câu, đổi lại cần bộ nhớ thường trực. Tải vượt giới hạn trả 429, chưa có hàng đợi bền. Ghim Sherpa 1.13.8 vì bản 2.0.4 cần frontend âm vị khác cho giọng Việt. Tắt các lựa chọn tăng tốc để dùng lại CPU. Nếu cần Xgold, dùng nhánh từ 426ffc4 với cấu hình cũ riêng. Chưa chuyển provider production hay ghi dữ liệu người dùng.

## Cập nhật D-004

Máy chỉ phục vụ tiếng Việt có thể bật `SPEECH_PROFILE=vi-cpu` cùng quyền chọn Zipformer. Không cài hoặc nạp Whisper và Kokoro. Từ chối yêu cầu rõ cho tiếng Anh và cấu hình CT2 trong chế độ này. Tránh nạp lười vì yêu cầu đầu tiên có thể chạm thời hạn của DHCB. Giữ song ngữ làm mặc định. Có thể khôi phục bằng cách chọn lại `bilingual`, cài bổ sung gói và khởi động lại.
