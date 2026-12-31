# X-STT-TTS

Máy chủ nhận dạng và tổng hợp giọng nói tiếng Việt, tiếng Anh cho X-Studio và Đồng Hành Cùng Bạn (DHCB). Chạy trên máy của bạn. Khi đã có thư viện và trọng số, cấu hình mặc định suy luận hoàn toàn ngoại tuyến. Không cần tài khoản hay khóa dịch vụ AI.

| Nhu cầu | Cấu hình |
|---|---|
| Chép lời song ngữ, xuất phụ đề | Whisper large-v3-turbo INT8 và Silero VAD trên CPU |
| **Việt và Anh trên CPU, khuyên dùng** | Cấu hình `compact`: TinyASR và DongLao-TTS, khoảng 350 MiB RAM. Xem mục dưới |
| Luyện nói tiếng Việt trên CPU | Tùy chọn Zipformer 30M INT8. Trọng số CC BY-NC-ND 4.0, **không dùng cho mục đích thương mại** |
| Lời đọc tiếng Anh | Kokoro 82M INT8, bốn giọng, 24 kHz |
| Lời đọc tiếng Việt | Mimic 3 VAIS-1000, 22,05 kHz. Bản nháp: hai bộ STT nghe sai 27–29% âm tiết trong phép thử vòng kín. Có thể nối VieNeu v3 Turbo cục bộ |
| GPU NVIDIA | faster-whisper với thư mục CTranslate2 trên máy. Có thể chạy VieNeu trên GPU riêng |

Xem [so sánh các mô hình và kết quả đo](docs/research/models.md), [hướng dẫn tích hợp](docs/integration.md), [giấy phép](NOTICE) và [vận hành](SECURITY.md). Bản Xgold cũ ở [archive/xgold](archive/xgold), không nằm trong image giọng nói.

## Chạy trên CPU bằng Docker Compose

Cần Docker Compose v2. Dùng một khóa ngẫu nhiên cho kết nối nội bộ. Lệnh sau giữ khóa trong phiên shell, không ghi đè cấu hình đang có.

```bash
export SPEECH_API_KEY="$(python3 -c 'import secrets; print(secrets.token_urlsafe(32))')"
docker compose up --build -d
docker compose logs -f models
curl -fsS http://127.0.0.1:8766/readyz
```

Lần đầu, bộ cài tải khoảng 730 MiB từ bản phát hành của Sherpa, đối chiếu SHA-256 rồi giải nén vào volume `weights`. Chờ dịch vụ `models` kết thúc thành công và `speech` báo ready. Nếu muốn dùng lại khóa sau khi đóng terminal, lưu trong kho bí mật hoặc tệp `.env` riêng với quyền đọc hạn chế, theo [.env.example](.env.example). Dừng bằng `docker compose down` để giữ trọng số.

## Chạy bằng Python

Dùng CPython 3.13, uv, FFmpeg có libmp3lame và libopus. Dockerfile là cấu hình Linux tham chiếu. Cài thư viện, cài mô hình, sau đó khởi động.

```bash
uv sync --locked
export SPEECH_API_KEY="$(uv run --locked python -c 'import secrets; print(secrets.token_urlsafe(32))')"
uv run --locked python -m xspeech.models
uv run --locked python -m xspeech
```

Để thử Zipformer, đặt `SPEECH_ZIPFORMER=1` **trước cả bước cài và chạy**. Dùng model `zipformer-vi` và `language=vi`. Máy cách ly có thể chép thư mục `models` đã chuẩn bị, hoặc đặt `SPEECH_BUNDLES` trỏ đến thư mục chứa các gói nguyên bản trong [danh sách băm](xspeech/models.py). Đường dẫn có sẵn được coi là đã cài, chỉ dùng thư mục đáng tin cậy. Dùng `uv run --offline --locked` khi đã lưu sẵn các phụ thuộc. Dịch vụ không tự tải trọng số lúc nhận yêu cầu.

## Cấu hình `compact` cho tiếng Việt và tiếng Anh

TinyASR nhận dạng (Apache-2.0) và DongLao-TTS đọc (MIT). Không nạp Whisper, Kokoro hay VAIS. Có dấu câu, mốc từng từ trong `verbose_json`, tự nhận ngôn ngữ và 655 giọng tổng hợp có tiền tố `dl-`. Trên máy thử, WER tiếng Việt là 5,17% so với 5,93% của Zipformer và khoảng 16,5% của Whisper Turbo, xem [cách đo](docs/research/models.md).

```bash
export SPEECH_PROFILE=compact
docker compose up --build -d
```

Khi chạy bằng Python cần thêm Rust 1.85 trở lên để build TinyASR một lần.

```bash
export SPEECH_PROFILE=compact
uv sync --locked --extra compact
bash scripts/build-tinyasr.sh models
uv run --locked --extra compact python -m xspeech.models
uv run --locked --extra compact python -m xspeech
```

Dùng `model=tinyasr` và giọng như `dl-bich-tinh` (Bắc), `dl-an-duyen` (Nam), `dl-nora-grant` (Anh). `uv run --extra compact donglaotts voices` liệt kê giới tính và vùng miền của từng giọng. Tổng dung lượng tải khoảng 150 MB.

## Cấu hình gọn cho máy chỉ phục vụ tiếng Việt

Trọng số Zipformer cấm dùng thương mại. Chọn `compact` nếu cần quyền rõ ràng. Cấu hình này bỏ tải và nạp Whisper, Kokoro. Chỉ cung cấp STT `zipformer-vi`, giọng `vi-vais` và các giọng VieNeu nếu đã cấu hình. Khi bỏ trống trường model, API dùng Zipformer. Yêu cầu rõ `whisper-1`, tiếng Anh hoặc giọng chưa bật sẽ trả 422. Không dùng CT2 trong cấu hình này.

Đặt các biến trong cùng shell trước khi cài **và** chạy. Với Compose, đặt chúng trước `docker compose up --build -d`. Cần khóa như phần trên.

```bash
export SPEECH_PROFILE=vi-cpu SPEECH_ZIPFORMER=1 SPEECH_THREADS=1
uv run --locked python -m xspeech.models
uv run --locked python -m xspeech
```

Trên máy thử, cấu hình này dùng khoảng 331–333 MiB RAM đỉnh của tiến trình chính. Xem [số đo và phân loại](docs/research/models.md) trước khi chọn. Nếu cần tiếng Anh, đặt lại `SPEECH_PROFILE=bilingual`, cài bổ sung các gói và khởi động lại. Đổi cấu hình không xóa trọng số đã có.

## Thử một vòng Việt → giọng nói → phụ đề

Chạy trong terminal có cùng `SPEECH_API_KEY`. Chỉ dùng các câu hoặc bản ghi có quyền sử dụng.

```bash
base=http://127.0.0.1:8766/v1
curl -fsS "$base/audio/voices" -H "Authorization: Bearer $SPEECH_API_KEY"
curl -fsS "$base/audio/speech" -H "Authorization: Bearer $SPEECH_API_KEY" \
  -H 'Content-Type: application/json' \
  -d '{"model":"x-tts","voice":"vi-vais","input":"Xin chào các bạn. Hôm nay chúng ta cùng học tiếng Việt.","response_format":"mp3"}' \
  --output sample.mp3
curl -fsS "$base/audio/transcriptions" -H "Authorization: Bearer $SPEECH_API_KEY" \
  -F file=@sample.mp3 -F model=whisper-1 -F language=vi -F response_format=srt
```

| Đường dẫn | Hợp đồng |
|---|---|
| `GET /healthz`, `GET /readyz` | Kiểm tra tiến trình và các mô hình chính. VieNeu tùy chọn được kiểm tra khi gọi |
| `GET /v1/models`, `GET /v1/audio/voices` | Danh sách theo cấu hình đang chạy |
| `POST /v1/audio/speech` | JSON `input` tối đa 4.000 ký tự, `voice`, `model=x-tts` hoặc `tts-1`, `speed` 0,5–2. MP3 mặc định, WAV hoặc PCM s16le mono 24 kHz. Tối đa 600 giây trước đổi tốc độ |
| `POST /v1/audio/transcriptions` | Multipart `file` tối đa 10 MiB và 300 giây, `language=vi/en/auto`, `model=whisper-1` chọn Whisper đã nạp. Hỗ trợ WAV, MP3, WebM/Opus, Ogg, FLAC, AAC và M4A tương thích đọc tuần tự |
| `GET /openapi.json` | Đặc tả sinh từ mã, bản lưu ở [docs/openapi.json](docs/openapi.json). Tất cả trừ hai đường kiểm tra sức khỏe yêu cầu Bearer |

Ví dụ trên dùng cấu hình song ngữ. Với `vi-cpu`, thay `model=whisper-1` bằng `model=zipformer-vi`.

STT trả `{"text":"…"}` mặc định. Các dạng `text`, `verbose_json`, `srt`, `vtt` dùng chung văn bản. Mốc phụ đề theo **đoạn có tiếng nói**, chưa căn từng từ hay xác định người nói. Khoảng im lặng có thể trả chuỗi rỗng. Với video dài, tách cảnh trước khi gọi và cộng lại mốc đầu cảnh. Các endpoint này xử lý tệp hoàn chỉnh.

Lỗi theo RFC 9457 (`application/problem+json`), có `request_id` và `trace_id` để tra log. Trường `error.code` giữ như trước. Mỗi tuyến chạy một yêu cầu tại một thời điểm và xếp hàng ngắn trước khi trả 429 kèm `Retry-After`.

## Biến môi trường

Máy chủ kiểm mọi biến lúc khởi động. Giá trị sai làm tiến trình thoát với mã 2 và chỉ in tên biến. Danh sách nằm ở [xspeech/config.py](xspeech/config.py).

| Biến | Mặc định | Ý nghĩa |
|---|---|---|
| `SPEECH_API_KEY` | bắt buộc | Khóa Bearer, ít nhất 24 ký tự ASCII |
| `SPEECH_PROFILE` | `bilingual` | `bilingual`, `vi-cpu` hoặc `compact` |
| `SPEECH_HOST`, `SPEECH_PORT` | `127.0.0.1`, `8766` | Địa chỉ lắng nghe. Image đặt `0.0.0.0`, Compose chỉ mở loopback |
| `SPEECH_THREADS` | `2` | Số luồng mỗi mô hình, 1–32 |
| `SPEECH_QUEUE`, `SPEECH_QUEUE_SECONDS` | `4`, `10` | Số yêu cầu chờ mỗi tuyến và thời gian chờ tối đa. `0` là từ chối ngay |
| `SPEECH_RATE_PER_MINUTE` | `120` | Hạn mức mỗi địa chỉ IP mỗi phút |
| `SPEECH_DRAIN_SECONDS` | `60` | Thời gian chờ yêu cầu đang chạy khi nhận SIGTERM |
| `SPEECH_MODELS`, `SPEECH_BUNDLES` | `models`, trống | Thư mục trọng số và thư mục gói tải sẵn |
| `SPEECH_TINYASR_LIB` | `libtinyasr.so` trong `SPEECH_MODELS` | Thư viện của cấu hình `compact` |
| `SPEECH_ZIPFORMER`, `SPEECH_CT2_DIR`, `SPEECH_DEVICE` | `0`, trống, `cpu` | Backend tùy chọn |
| `VIENEU_URL`, `VIENEU_API_KEY` | trống | Máy chủ VieNeu nội bộ |

## Cấu hình tăng chất lượng

- **Whisper trên GPU NVIDIA.** Chuẩn bị CUDA/cuDNN tương thích CTranslate2 và một thư mục model đa ngôn ngữ đã chuyển đổi, ví dụ large-v3. Cần `model.bin`, `config.json`, `tokenizer.json`, `preprocessor_config.json` cùng từ vựng của checkpoint. Chạy bằng Python theo khối dưới. Đặt `SPEECH_DEVICE=cpu` để dùng cùng backend với INT8. API công bố `whisper-local` khi dùng CT2.
- **Giọng Việt chất lượng cao.** Dùng VieNeu v3 Turbo tự chạy trên máy tin cậy, theo [cấu hình riêng](docs/integration.md). Bản CPU mặc định không cần tiến trình này. Không có chức năng đăng ký hoặc sao chép giọng người qua API này.

```bash
export SPEECH_CT2_DIR=/srv/weights/whisper-large-v3
export SPEECH_DEVICE=cuda
uv sync --locked --extra accelerated
uv run --locked --extra accelerated python -m xspeech.models
uv run --locked --extra accelerated python -m xspeech
```

## Kiểm thử

```bash
uv sync --locked
bash scripts/dev-task.sh gate
# Cần máy chủ đang chạy và khóa trong môi trường
uv run --locked python -m scripts.smoke
# Sau khi đổi API
uv run --locked python -m scripts.export_openapi
uv run --locked python -m scripts.benchmark recordings/labels.csv --language vi --models zipformer-vi whisper-1
```

CSV có ba cột `file,language,reference`. Đường dẫn tệp tương đối với CSV. Bỏ trống `reference` nếu chỉ đo thời gian. Script benchmark chỉ gọi loopback. Dùng một môi trường Python khác để đo nếu dịch vụ đang chạy cùng bộ phụ thuộc GPU, hoặc thêm `--extra accelerated` vào lệnh uv. Xem [cách đọc số đo](docs/research/models.md).

Đo RAM đỉnh, thời gian nạp và trung vị STT/TTS trên Linux bằng `uv run --locked python -m scripts.profile_cpu recordings/labels.csv`. Chạy từng cấu hình trong tiến trình mới với cùng CSV tiếng Việt. Mặc định công cụ đo Zipformer, ba lượt và đọc câu có nhãn đầu tiên bằng VAIS. Có thể chọn `--model whisper-large-v3-turbo` với cấu hình song ngữ. Không cần chạy HTTP khi đo theo cách này.

Xem [vận hành](docs/ops/RUNBOOK.md) khi triển khai hoặc có sự cố, và [bảo mật](SECURITY.md) để báo lỗ hổng.

Mã dịch vụ theo MIT. Giọng và model tải riêng có điều khoản riêng. [NOTICE](NOTICE) có mẫu ghi công.
