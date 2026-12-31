# X-STT-TTS

Máy chủ nhận dạng và tổng hợp giọng nói tiếng Việt, tiếng Anh cho X-Studio và Đồng Hành Cùng Bạn (DHCB). Chạy trên máy của bạn. Khi đã có thư viện và trọng số, cấu hình mặc định suy luận hoàn toàn ngoại tuyến. Không cần tài khoản hay khóa dịch vụ AI.

| Nhu cầu | Cấu hình |
|---|---|
| **Việt và Anh trên CPU (mặc định)** | Cấu hình `compact`: TinyASR nhận dạng tiếng Việt, Whisper nhận dạng tiếng Anh, DongLao-TTS đọc. RAM đỉnh khoảng 2,5 GiB, nên có máy từ 4 GB |
| Máy ít RAM hoặc cần tiếng Anh thật nhanh | Đặt `SPEECH_ENGLISH_STT=tinyasr`: bỏ Whisper, khoảng 350 MiB RAM, tiếng Anh kém chính xác hơn |
| Dùng Whisper và Kokoro | Cấu hình `bilingual`: Whisper large-v3-turbo INT8, Kokoro 82M INT8 (bốn giọng Anh), VAIS-1000 (giọng Việt nháp, hai bộ STT nghe sai 27–29% âm tiết) |
| Luyện nói tiếng Việt trên CPU | Tùy chọn Zipformer 30M INT8. Trọng số CC BY-NC-ND 4.0, **không dùng cho mục đích thương mại** |
| Lời đọc Việt 48 kHz | Nối VieNeu v3 Turbo cục bộ, dùng được với mọi cấu hình |
| GPU NVIDIA | Cấu hình `bilingual`, faster-whisper với thư mục CTranslate2 trên máy. Có thể chạy VieNeu trên GPU riêng |

Xem [so sánh các mô hình và kết quả đo](docs/research/models.md), [hướng dẫn tích hợp](docs/integration.md), [giấy phép](NOTICE) và [vận hành](SECURITY.md). Bản Xgold cũ ở [archive/xgold](archive/xgold), không nằm trong image giọng nói.

## Chạy trên CPU bằng Docker Compose

Cần Docker Compose v2. Dùng một khóa ngẫu nhiên cho kết nối nội bộ. Lệnh sau giữ khóa trong phiên shell, không ghi đè cấu hình đang có.

```bash
export SPEECH_API_KEY="$(python3 -c 'import secrets; print(secrets.token_urlsafe(32))')"
docker compose up --build -d
docker compose logs -f models
curl -fsS http://127.0.0.1:8766/readyz
```

Lần đầu, bộ cài tải khoảng 700 MB (150 MB nếu bỏ Whisper) từ GitHub và Hugging Face, đối chiếu SHA-256 rồi ghi vào volume `weights`. Chờ dịch vụ `models` kết thúc thành công và `speech` báo ready. Nếu muốn dùng lại khóa sau khi đóng terminal, lưu trong kho bí mật hoặc tệp `.env` riêng với quyền đọc hạn chế, theo [.env.example](.env.example). Dừng bằng `docker compose down` để giữ trọng số.

## Chạy bằng Python

Dùng CPython 3.13, uv, FFmpeg có libmp3lame và libopus. Cần thêm Git và Rust 1.85 trở lên để build TinyASR một lần. Dockerfile là cấu hình Linux tham chiếu.

```bash
uv sync --locked
export SPEECH_API_KEY="$(uv run --locked python -c 'import secrets; print(secrets.token_urlsafe(32))')"
bash scripts/build-tinyasr.sh models
uv run --locked python -m xspeech.models
uv run --locked python -m xspeech
```

Bỏ trống `model` để máy chủ chọn theo ngôn ngữ. Dùng giọng như `dl-bich-tinh` (Bắc), `dl-an-duyen` (Nam), `dl-nora-grant` (Anh). Có dấu câu, mốc từng từ trong `verbose_json` khi TinyASR xử lý, tự nhận ngôn ngữ và 655 giọng tổng hợp. `uv run donglaotts voices` liệt kê giới tính và vùng miền của từng giọng. WER tiếng Việt là 5,17% trên 100 câu, xem [cách đo](docs/research/models.md).

## Hai mô hình nhận dạng và dự phòng

Cấu hình mặc định nạp cả hai. Whisper Turbo sai ít hơn TinyASR với tiếng Anh (6,91% so với 10,14% trên cùng 50 câu), đổi lại mất khoảng 4 giây mỗi câu trên 2 luồng thay vì 0,2 giây. Để bỏ Whisper, đặt biến sau trước cả bước cài và chạy.

```bash
export SPEECH_ENGLISH_STT=tinyasr
docker compose up --build -d
```

Khi có cả hai mô hình:

- **Chọn mô hình theo ngôn ngữ.** Bỏ trống `model`: `language=en` dùng Whisper, `language=vi` dùng TinyASR, `auto` thì nhận ngôn ngữ trước.
- **Chạy song song.** Mỗi mô hình có hàng đợi riêng, câu tiếng Việt không chờ câu tiếng Anh.
- **Dự phòng.** Mô hình được chọn báo lỗi, đầy hàng đợi hoặc chờ quá `SPEECH_QUEUE_SECONDS` thì mô hình còn lại làm thay. Tiêu đề `X-Speech-Model` cho biết mô hình đã xử lý. Whisper kém hơn với tiếng Việt, nên kiểm tiêu đề này nếu kết quả dùng để chấm bài.
- **Gọi rõ `model=tinyasr` hoặc `model=whisper-1`** thì chỉ mô hình đó chạy, không dự phòng. Tệp âm thanh hỏng cũng không được thử lại.
- Mốc từng từ chỉ có khi TinyASR xử lý.

Dự phòng không thay được bước khởi động: thiếu trọng số của một trong hai mô hình thì máy chủ không chạy.

## Cấu hình `bilingual` với Whisper, Kokoro và VAIS

Đây là mặc định trước ngày 31/12/2026. Đặt biến trước cả bước cài và chạy, lần đầu tải khoảng 730 MiB. Đổi qua lại không xóa trọng số đã có.

```bash
export SPEECH_PROFILE=bilingual
docker compose up --build -d
```

Dùng `model=whisper-1` và các giọng `vi-vais`, `af_heart`, `am_michael`, `bf_emma`, `bm_george`. Để thử Zipformer, đặt thêm `SPEECH_ZIPFORMER=1` **trước cả bước cài và chạy**. Dùng model `zipformer-vi` và `language=vi`. Máy cách ly có thể chép thư mục `models` đã chuẩn bị, hoặc đặt `SPEECH_BUNDLES` trỏ đến thư mục chứa các gói nguyên bản trong [danh sách băm](xspeech/models.py). Đường dẫn có sẵn được coi là đã cài, chỉ dùng thư mục đáng tin cậy. Dùng `uv run --offline --locked` khi đã lưu sẵn các phụ thuộc. Dịch vụ không tự tải trọng số lúc nhận yêu cầu.

## Cấu hình gọn cho máy chỉ phục vụ tiếng Việt

Trọng số Zipformer cấm dùng thương mại. Chọn `compact` nếu cần quyền rõ ràng. Cấu hình này bỏ tải và nạp Whisper, Kokoro. Chỉ cung cấp STT `zipformer-vi`, giọng `vi-vais` và các giọng VieNeu nếu đã cấu hình. Khi bỏ trống trường model, API dùng Zipformer. Yêu cầu rõ `whisper-1`, tiếng Anh hoặc giọng chưa bật sẽ trả 422. Không dùng CT2 trong cấu hình này.

Đặt các biến trong cùng shell trước khi cài **và** chạy. Với Compose, đặt chúng trước `docker compose up --build -d`. Cần khóa như phần trên.

```bash
export SPEECH_PROFILE=vi-cpu SPEECH_ZIPFORMER=1 SPEECH_THREADS=1
uv run --locked python -m xspeech.models
uv run --locked python -m xspeech
```

Trên máy thử, cấu hình này dùng khoảng 331–333 MiB RAM đỉnh của tiến trình chính. Xem [số đo và phân loại](docs/research/models.md) trước khi chọn. Nếu cần tiếng Anh, bỏ `SPEECH_PROFILE` và `SPEECH_ZIPFORMER`, cài trọng số của cấu hình mặc định và khởi động lại. Đổi cấu hình không xóa trọng số đã có.

## Thử một vòng Việt → giọng nói → phụ đề

Chạy trong terminal có cùng `SPEECH_API_KEY`. Chỉ dùng các câu hoặc bản ghi có quyền sử dụng.

```bash
base=http://127.0.0.1:8766/v1
curl -fsS "$base/audio/voices" -H "Authorization: Bearer $SPEECH_API_KEY"
curl -fsS "$base/audio/speech" -H "Authorization: Bearer $SPEECH_API_KEY" \
  -H 'Content-Type: application/json' \
  -d '{"model":"x-tts","voice":"dl-bich-tinh","input":"Xin chào các bạn. Hôm nay chúng ta cùng học tiếng Việt.","response_format":"mp3"}' \
  --output sample.mp3
curl -fsS "$base/audio/transcriptions" -H "Authorization: Bearer $SPEECH_API_KEY" \
  -F file=@sample.mp3 -F language=vi -F response_format=srt
```

| Đường dẫn | Hợp đồng |
|---|---|
| `GET /healthz`, `GET /readyz` | Kiểm tra tiến trình và các mô hình chính. VieNeu tùy chọn được kiểm tra khi gọi |
| `GET /v1/models`, `GET /v1/audio/voices` | Danh sách theo cấu hình đang chạy |
| `POST /v1/audio/speech` | JSON `input` tối đa 4.000 ký tự, `voice`, `model=x-tts` hoặc `tts-1`, `speed` 0,5–2. MP3 mặc định, WAV hoặc PCM s16le mono 24 kHz. Tối đa 600 giây trước đổi tốc độ |
| `POST /v1/audio/transcriptions` | Multipart `file` tối đa 10 MiB và 300 giây, `language=vi/en/auto`, bỏ trống `model` để dùng mô hình chính của cấu hình. Hỗ trợ WAV, MP3, WebM/Opus, Ogg, FLAC, AAC và M4A tương thích đọc tuần tự |
| `GET /openapi.json` | Đặc tả sinh từ mã, bản lưu ở [docs/openapi.json](docs/openapi.json). Tất cả trừ hai đường kiểm tra sức khỏe yêu cầu Bearer |

Ví dụ trên dùng cấu hình mặc định. Với `bilingual`, dùng `vi-vais` và `whisper-1`. Với `vi-cpu`, dùng `vi-vais` và `zipformer-vi`.

STT trả `{"text":"…"}` mặc định. Các dạng `text`, `verbose_json`, `srt`, `vtt` dùng chung văn bản. Mốc phụ đề theo **đoạn có tiếng nói**, chưa xác định người nói. Khoảng im lặng có thể trả chuỗi rỗng. Với video dài, tách cảnh trước khi gọi và cộng lại mốc đầu cảnh. Các endpoint này xử lý tệp hoàn chỉnh.

Lỗi theo RFC 9457 (`application/problem+json`), có `request_id` và `trace_id` để tra log. Trường `error.code` giữ như trước. Mỗi tuyến chạy một yêu cầu tại một thời điểm và xếp hàng ngắn trước khi trả 429 kèm `Retry-After`.

## Biến môi trường

Máy chủ kiểm mọi biến lúc khởi động. Giá trị sai làm tiến trình thoát với mã 2 và chỉ in tên biến. Danh sách nằm ở [xspeech/config.py](xspeech/config.py).

| Biến | Mặc định | Ý nghĩa |
|---|---|---|
| `SPEECH_API_KEY` | bắt buộc | Khóa Bearer, ít nhất 24 ký tự ASCII |
| `SPEECH_PROFILE` | `compact` | `compact`, `bilingual` hoặc `vi-cpu` |
| `SPEECH_HOST`, `SPEECH_PORT` | `127.0.0.1`, `8766` | Địa chỉ lắng nghe. Image đặt `0.0.0.0`, Compose chỉ mở loopback |
| `SPEECH_THREADS` | `2` | Số luồng mỗi mô hình, 1–32 |
| `SPEECH_QUEUE`, `SPEECH_QUEUE_SECONDS` | `4`, `10` | Số yêu cầu chờ mỗi tuyến và thời gian chờ tối đa. `0` là từ chối ngay |
| `SPEECH_TMP_SIZE` (chỉ Compose) | `160m` | Chỗ tạm cho tệp đang chờ. Cần ít nhất 22 MB × (1 + `SPEECH_QUEUE`) |
| `SPEECH_RATE_PER_MINUTE` | `120` | Hạn mức mỗi địa chỉ IP mỗi phút |
| `SPEECH_DRAIN_SECONDS` | `60` | Thời gian chờ yêu cầu đang chạy khi nhận SIGTERM |
| `SPEECH_MODELS`, `SPEECH_BUNDLES` | `models`, trống | Thư mục trọng số và thư mục gói tải sẵn |
| `SPEECH_TINYASR_LIB` | `libtinyasr.so` trong `SPEECH_MODELS` | Thư viện của cấu hình `compact` |
| `SPEECH_ENGLISH_STT` | `whisper` | `tinyasr` để bỏ Whisper, chỉ với `compact` |
| `SPEECH_ZIPFORMER`, `SPEECH_CT2_DIR`, `SPEECH_DEVICE` | `0`, trống, `cpu` | Backend tùy chọn |
| `VIENEU_URL`, `VIENEU_API_KEY` | trống | Máy chủ VieNeu nội bộ |

## Cấu hình tăng chất lượng

- **Whisper trên GPU NVIDIA.** Chuẩn bị CUDA/cuDNN tương thích CTranslate2 và một thư mục model đa ngôn ngữ đã chuyển đổi, ví dụ large-v3. Cần `model.bin`, `config.json`, `tokenizer.json`, `preprocessor_config.json` cùng từ vựng của checkpoint. Chạy bằng Python theo khối dưới. Đặt `SPEECH_DEVICE=cpu` để dùng cùng backend với INT8. API công bố `whisper-local` khi dùng CT2.
- **Giọng Việt chất lượng cao.** Dùng VieNeu v3 Turbo tự chạy trên máy tin cậy, theo [cấu hình riêng](docs/integration.md). Bản CPU mặc định không cần tiến trình này. Không có chức năng đăng ký hoặc sao chép giọng người qua API này.

```bash
export SPEECH_PROFILE=bilingual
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
uv run --locked python -m scripts.benchmark recordings/labels.csv --language vi --models tinyasr
```

CSV có ba cột `file,language,reference`. Đường dẫn tệp tương đối với CSV. Bỏ trống `reference` nếu chỉ đo thời gian. Script benchmark chỉ gọi loopback. Dùng một môi trường Python khác để đo nếu dịch vụ đang chạy cùng bộ phụ thuộc GPU, hoặc thêm `--extra accelerated` vào lệnh uv. Xem [cách đọc số đo](docs/research/models.md).

Đo RAM đỉnh, thời gian nạp và trung vị STT/TTS trên Linux bằng `uv run --locked python -m scripts.profile_cpu recordings/labels.csv`. Chạy từng cấu hình trong tiến trình mới với cùng CSV tiếng Việt. Mặc định công cụ đo Zipformer, ba lượt và đọc câu có nhãn đầu tiên bằng VAIS. Với `compact` thêm `--model tinyasr`, với `bilingual` có thể dùng `--model whisper-large-v3-turbo`. Không cần chạy HTTP khi đo theo cách này.

Xem [vận hành](docs/ops/RUNBOOK.md) khi triển khai hoặc có sự cố, và [bảo mật](SECURITY.md) để báo lỗ hổng.

Mã dịch vụ theo MIT. Giọng và model tải riêng có điều khoản riêng. [NOTICE](NOTICE) có mẫu ghi công.
