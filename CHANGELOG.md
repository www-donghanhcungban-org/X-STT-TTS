# Changelog

## [Unreleased]

### Thêm

- `SPEECH_PRONUNCIATIONS`: từ điển phát âm do quản trị viên nạp cho giọng DongLao.

### Sửa

- TinyASR không còn bỏ trống một số từ tiếng Anh ngắn trong bản ghi dài tối đa hai giây.

### Gỡ bỏ

- Biến môi trường còn lại của mô hình tiếng Việt đã gỡ. Máy chủ không còn đọc biến này.

## [0.2.0] - 2027-01-01

### Bảo mật

- Image dùng Debian 13 và FFmpeg 8.1.4 tự dịch chỉ có âm thanh, bỏ 18 mục CRITICAL. Image không còn đọc WMA, DTS, TrueHD và QDM2.
- Hạn mức theo địa chỉ IP, tính trước khi kiểm khóa. Ghim digest cho image nền.

### Thay đổi

- Dự án đổi tên từ X-STT-TTS sang **X-Speech**. Lệnh `xspeech`, API, tên model, giọng và biến môi trường giữ nguyên. Máy đã cài cứ cập nhật trong thư mục cũ, đổi tên thư mục thì Compose coi là bản cài mới.
- Log lỗi có `exception.message`, `exception.causes`, `exception.stacktrace`.
- **Phá vỡ tương thích:** `VIENEU_URL` dùng `http` chỉ được trỏ tới loopback, mạng riêng hoặc tên nội bộ không có dấu chấm.
- `SPEECH_PARALLEL` cho TinyASR và DongLao xử lý nhiều câu cùng lúc, dùng chung trọng số.
- `scripts/install-vps.sh` cài và cập nhật máy chủ trên VPS, có HTTPS khi dùng tên miền. Compose tự khởi động lại dịch vụ.
- Bốn giọng có tên riêng trong cấu hình `compact`: `bao-an`, `my-duyen`, `anna`, `joseph`.
- **Máy chủ viết lại bằng Rust, khi vận hành không cần Python.** Một tệp chạy `xspeech` gọi thẳng các mô hình. Hợp đồng HTTP, tên mô hình, giọng và biến môi trường giữ nguyên. Lệnh mới: `xspeech`, `xspeech models`, `xspeech smoke`, `xspeech benchmark`, `xspeech profile`, `xspeech voices`.
- Bỏ `SPEECH_TINYASR_LIB` và `SPEECH_TMP_SIZE`: TinyASR nằm trong tệp chạy, tệp tải lên chỉ ở trong RAM.
- Không còn đọc `X-Forwarded-For`. Hạn mức luôn tính theo địa chỉ kết nối thật.
- Gỡ một mô hình tiếng Việt có trọng số cấm dùng thương mại. `vi-cpu` nhận dạng bằng TinyASR.
- Whisper qua CTranslate2 phải dịch với `--features accelerated` hoặc `cuda`.
- **Phá vỡ tương thích:** cấu hình mặc định đổi từ `bilingual` sang `compact`. Tên model `whisper-1` và các giọng `vi-vais`, `af_heart`… chỉ có khi đặt `SPEECH_PROFILE=bilingual`.
- TinyASR và Whisper tự tăng âm lượng bản ghi nhỏ tiếng để không mất câu.
- Lỗi trả theo RFC 9457 với `request_id`, `trace_id`. Trường `error` giữ nguyên.
- Yêu cầu đến khi máy bận được xếp hàng ngắn theo thứ tự thay vì nhận 429 ngay.
- Biến môi trường sai thì thoát mã 2 và chỉ in tên biến.
- Log dạng JSON, không chứa nội dung yêu cầu. Compose giới hạn log ở 50 MB.

- Gốc repo chuyển từ ứng dụng Xgold sang máy chủ STT và TTS. Giữ bản nguồn, test và migration Xgold trong archive/xgold.
- Cổng Python dùng uv, kiểm thử Node và Docker đi kèm. Các job của Xgold chạy tại đường dẫn lưu trữ.

### Thêm

- Cấu hình `compact`: TinyASR và DongLao-TTS cho tiếng Việt và Anh, có mốc từng từ.
- Whisper cho tiếng Anh chạy song song với TinyASR cho tiếng Việt, bật mặc định, tắt bằng `SPEECH_ENGLISH_STT=tinyasr`. Tự chuyển sang mô hình còn lại khi lỗi hoặc bận. Tiêu đề `X-Speech-Model` ghi mô hình đã dùng.
- Đặc tả `docs/openapi.json` và kiểm thử hợp đồng bằng Schemathesis.

- Nhận dạng Whisper, Silero VAD, xuất JSON, chữ và phụ đề.
- Giọng Việt VAIS, tiếng Anh Kokoro, kết nối VieNeu và CTranslate2 cục bộ.
- Cấu hình X-Studio, adapter DHCB và đo trên dữ liệu cục bộ.
