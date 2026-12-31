---
status: accepted
implementation-status: done
date: 2026-12-31
---

# ADR 0018 · Máy chủ viết bằng Rust

## Bối cảnh

Chủ dự án yêu cầu chuyển sang Rust native. Hai mô hình mặc định (TinyASR, DongLao-TTS) vốn viết bằng Rust và được gọi từ Python qua thư viện C hoặc gói bọc. Image phải mang cả Python lẫn một giai đoạn dịch Rust.

## Lựa chọn

1. Viết lại toàn bộ máy chủ bằng Rust, gọi thẳng các mô hình.
2. Giữ lớp HTTP bằng Python, chỉ chuyển phần suy luận.
3. Rust gọi các tiến trình suy luận riêng.

## Quyết định

Chọn phương án 1. Một tệp chạy `xspeech`, không còn Python khi vận hành. Hợp đồng HTTP, tên biến, tên mô hình và giọng giữ nguyên.

- **Mã của TinyASR, DongLao-TTS và sea-g2p nằm trong `vendor/`**, ghim đúng commit đã thử. Hai kho gốc nặng vì kèm trọng số. Bản `tinyasr` 0.1.0 trên crates.io theo GPL-3.0, commit đang dùng theo Apache-2.0, nên không lấy từ crates.io.
- **Sherpa-ONNX 1.13.8 liên kết tĩnh** qua gói chính thức. `scripts/fetch-sherpa.sh` tải và đối chiếu SHA-256, Cargo không tự tải.
- **Whisper trên GPU qua CTranslate2** là tính năng dịch riêng (`accelerated`, `cuda`). Cách tính đặc trưng và thử lại theo faster-whisper.
- **FFmpeg vẫn là tiến trình riêng**, chỉ đọc từ ống dẫn.
- **`docs/openapi.json` là hợp đồng gốc**, máy chủ trả đúng tệp này và kiểm thử đối chiếu với mã.
- Lỗi chỉ mang chuỗi cố định, nên nội dung yêu cầu không thể lọt vào log.

## Bằng chứng

So với bản Python trên cùng trọng số, cùng máy 4 nhân, 31/12/2026:

| Phần | Kết quả |
|---|---|
| Danh sách 655 giọng, phiên âm, nhận ngôn ngữ | Trùng hoàn toàn |
| DongLao đọc 11 câu | Trùng từng byte |
| TinyASR và Whisper, mỗi mô hình 28 lượt; Zipformer 24 lượt | Trùng văn bản, ngôn ngữ và mốc thời gian |
| VAIS, Kokoro | Không so được từng byte vì chính bản Python cũng cho âm thanh khác nhau mỗi lần chạy. VAIS đọc câu mẫu 250 lượt rồi nghe lại bằng Zipformer: Rust sai 6,8% số từ, Python sai 8,0%. Kokoro mới nghe lại vài lượt, không sai từ nào |
| CTranslate2 với Whisper tiny, so với faster-whisper 1.2.1 | Đặc trưng khớp đến 0,001. Phần lớn văn bản trùng, vài câu lệch từ vì thư viện nhân ma trận khác nhau |

**Tốc độ và RAM gần như không đổi**, vì hầu hết thời gian nằm trong mô hình: khởi động 2,5 giây so với 3,0 giây, RAM đỉnh 2,24 GiB so với 2,23 GiB. Lợi ích là một tệp chạy duy nhất, ít phụ thuộc và lỗi kiểu dữ liệu bị bắt khi dịch.

## Hệ quả và đường lùi

- Tệp chạy liên kết tĩnh eSpeak NG (GPL-3.0-or-later). Phân phối tệp chạy hoặc image cho bên ngoài phải theo GPL, xem [NOTICE](../../NOTICE). Mã của repo vẫn theo MIT.
- Cập nhật mô hình cần cập nhật mã trong `vendor/` cùng lúc với trọng số.
- `sherpa-onnx-sys` dùng `zip` 2.6 có lỗ hổng đã công bố khi dịch. Gói này không có trong tệp chạy và chỉ gặp tệp đã đối chiếu SHA-256.
- Chưa thử CUDA và Linux aarch64.
- Đã xóa mã Python, gồm cả kiểm thử và công cụ đo. Cổng kiểm tra và CI chuyển sang Rust: định dạng, clippy không cảnh báo, độ phủ ít nhất 85% dòng và 85% vùng mã khi không có trọng số, thử hợp đồng bằng Schemathesis, `cargo audit`. Độ phủ cả khi có trọng số là 100% dòng.
- Bản Python ở commit `f7fd157`. Quay lại bằng cách dựng image từ commit đó, trọng số đã tải vẫn dùng được.
