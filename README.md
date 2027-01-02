# X-Speech

Máy chủ nhận dạng và tổng hợp giọng nói tiếng Việt, tiếng Anh cho X-Studio và Đồng Hành Cùng Bạn (DHCB). Chạy trên máy của bạn. Khi đã có thư viện và trọng số, cấu hình mặc định suy luận hoàn toàn ngoại tuyến. Không cần tài khoản hay khóa dịch vụ AI.

| Nhu cầu | Cấu hình |
|---|---|
| **Việt và Anh trên CPU (mặc định)** | Cấu hình `compact`: TinyASR nhận dạng tiếng Việt, Whisper nhận dạng tiếng Anh, DongLao-TTS đọc. RAM đỉnh khoảng 2,5 GiB, nên có máy từ 4 GB |
| Máy ít RAM hoặc cần tiếng Anh thật nhanh | Đặt `SPEECH_ENGLISH_STT=tinyasr`: bỏ Whisper, khoảng 350 MiB RAM, tiếng Anh kém chính xác hơn |
| Dùng Whisper và Kokoro | Cấu hình `bilingual`: Whisper large-v3-turbo INT8, Kokoro 82M INT8 (bốn giọng Anh), VAIS-1000 (giọng Việt nháp, hai bộ STT nghe sai 27–29% âm tiết) |
| Lời đọc Việt 48 kHz | Nối VieNeu v3 Turbo cục bộ, dùng được với mọi cấu hình |
| GPU NVIDIA | `compact` hoặc `bilingual`, Whisper chạy bằng CTranslate2. Đã thử trên RTX A1000 6 GB. [Cài dịch vụ tự chuyển về CPU](docs/ops/local-server.md) |

Xem [so sánh các mô hình và kết quả đo](docs/research/models.md), [hướng dẫn tích hợp](docs/integration.md), [giấy phép](NOTICE) và [vận hành](SECURITY.md). Bản Xgold cũ ở [archive/xgold](archive/xgold), không nằm trong image giọng nói.

## Chạy trên CPU bằng Docker Compose

Cần Docker Compose v2. Dùng một khóa ngẫu nhiên cho kết nối nội bộ. Lệnh sau giữ khóa trong phiên shell, không ghi đè cấu hình đang có.

```bash
export SPEECH_API_KEY="$(openssl rand -hex 32)"
docker compose up --build -d
docker compose logs -f models
curl -fsS http://127.0.0.1:8766/readyz
```

Lần đầu, bộ cài tải khoảng 700 MB (150 MB nếu bỏ Whisper) từ GitHub và Hugging Face, đối chiếu SHA-256 rồi ghi vào volume `weights`. Chờ dịch vụ `models` kết thúc thành công và `speech` báo ready. Nếu muốn dùng lại khóa sau khi đóng terminal, lưu trong kho bí mật hoặc tệp `.env` riêng với quyền đọc hạn chế, theo [.env.example](.env.example). Dừng bằng `docker compose down` để giữ trọng số.

## Cài trên một hoặc nhiều VPS

Máy cần Docker có Compose v2, từ 2 GB RAM và 10 GB đĩa trống, x86-64 hoặc ARM64. Lấy mã nguồn rồi chạy:

```bash
bash scripts/install-vps.sh
```

Lệnh này tạo khóa ngẫu nhiên, chọn số câu xử lý cùng lúc theo số CPU, tải trọng số và chờ máy chủ sẵn sàng. Máy chủ chỉ mở ở `127.0.0.1:8766`, dành cho ứng dụng trên cùng máy. Để ứng dụng ở máy khác gọi tới, trỏ tên miền về VPS, mở cổng 80 và 443, rồi chạy:

```bash
bash scripts/install-vps.sh --domain voice.example.org
```

Caddy tự xin chứng chỉ HTTPS. Mỗi VPS có khóa riêng trong `.env.speech.local`, không đưa vào Git. Muốn cập nhật thì lấy mã mới và chạy lại `bash scripts/install-vps.sh`, khóa và cấu hình cũ được giữ. Cách chia việc cho nhiều VPS ở [hướng dẫn tích hợp](docs/integration.md).

## Chạy trực tiếp, không dùng Docker

Máy chủ là một tệp chạy viết bằng Rust. Cần Rust 1.89 trở lên, trình biên dịch C++, curl và FFmpeg có libmp3lame, libopus. CI dịch và chạy ca thử trên Linux x86-64 và ARM64. Xem [phép đo trên x86-64 và ARM64](docs/research/models.md).

```bash
bash scripts/fetch-sherpa.sh
cargo build --release --locked --bin xspeech
export PATH="$PWD/target/release:$PATH"
export SPEECH_API_KEY="$(openssl rand -hex 32)"
xspeech models
xspeech
```

`scripts/fetch-sherpa.sh` tải thư viện Sherpa-ONNX dịch sẵn (khoảng 20 MB) và đối chiếu SHA-256. `xspeech --help` liệt kê các lệnh khác.

Bỏ trống `model` để máy chủ chọn theo ngôn ngữ. Bốn giọng chính là `bao-an` (nam) và `my-duyen` (nữ) cho tiếng Việt, `anna` (nữ) và `joseph` (nam) cho tiếng Anh. Giọng khác gọi bằng mã như `dl-bich-tinh`. Có dấu câu, mốc từng từ trong `verbose_json` khi TinyASR xử lý, tự nhận ngôn ngữ và 655 giọng tổng hợp. `xspeech voices` liệt kê giới tính và vùng miền của từng giọng. WER tiếng Việt là 5,17% trên 100 câu, xem [cách đo](docs/research/models.md).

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

Dùng `model=whisper-1` và các giọng `vi-vais`, `af_heart`, `am_michael`, `bf_emma`, `bm_george`. Máy cách ly có thể chép thư mục `models` đã chuẩn bị, hoặc đặt `SPEECH_BUNDLES` trỏ đến thư mục chứa các gói nguyên bản trong [danh sách băm](src/models.rs). Đường dẫn có sẵn được coi là đã cài, chỉ dùng thư mục đáng tin cậy. Dịch vụ không tự tải trọng số lúc nhận yêu cầu.

## Cấu hình gọn cho máy chỉ phục vụ tiếng Việt

Cấu hình này nhận dạng bằng TinyASR, đọc bằng giọng `vi-vais` và các giọng VieNeu nếu đã cấu hình. Không có giọng tiếng Anh, Whisper hay CT2, yêu cầu gọi tới sẽ nhận 422. Giọng `vi-vais` kém rõ hơn DongLao, nên chọn `compact` với `SPEECH_ENGLISH_STT=tinyasr` trừ khi cần đúng giọng này.

Đặt các biến trong cùng shell trước khi cài **và** chạy. Với Compose, đặt chúng trước `docker compose up --build -d`. Cần khóa như phần trên.

```bash
export SPEECH_PROFILE=vi-cpu SPEECH_THREADS=1
xspeech models
xspeech
```

Đổi cấu hình không xóa trọng số đã có.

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
| `GET /openapi.json` | Đặc tả trong [docs/openapi.json](docs/openapi.json). Tất cả trừ hai đường kiểm tra sức khỏe yêu cầu Bearer |

Ví dụ trên dùng cấu hình mặc định. Với `bilingual`, dùng `vi-vais` và `whisper-1`. Với `vi-cpu`, dùng `vi-vais` và `tinyasr`.

STT trả `{"text":"…"}` mặc định. Các dạng `text`, `verbose_json`, `srt`, `vtt` dùng chung văn bản. Mốc phụ đề theo **đoạn có tiếng nói**, chưa xác định người nói. Khoảng im lặng có thể trả chuỗi rỗng. Với video dài, tách cảnh trước khi gọi và cộng lại mốc đầu cảnh. Các endpoint này xử lý tệp hoàn chỉnh.

Lỗi theo RFC 9457 (`application/problem+json`), có `request_id` và `trace_id` để tra log. Trường `error.code` giữ như trước. Mỗi tuyến chạy số yêu cầu theo `SPEECH_PARALLEL` (mặc định một) và xếp hàng ngắn trước khi trả 429 kèm `Retry-After`.

## Biến môi trường

Máy chủ kiểm mọi biến lúc khởi động. Giá trị sai làm tiến trình thoát với mã 2 và chỉ in tên biến. Lỗi nội dung tệp từ điển phát âm thoát với mã 1. Danh sách nằm ở [src/config.rs](src/config.rs).

| Biến | Mặc định | Ý nghĩa |
|---|---|---|
| `SPEECH_API_KEY` | bắt buộc | Khóa Bearer, ít nhất 24 ký tự ASCII |
| `SPEECH_PROFILE` | `compact` | `compact`, `bilingual` hoặc `vi-cpu` |
| `SPEECH_HOST`, `SPEECH_PORT` | `127.0.0.1`, `8766` | Địa chỉ lắng nghe. Image đặt `0.0.0.0`, Compose chỉ mở loopback |
| `SPEECH_THREADS` | `2` | Số luồng mỗi mô hình, 1–32 |
| `SPEECH_PARALLEL` | `1` | Số câu TinyASR và DongLao mỗi bên xử lý cùng lúc, 1–32. Whisper, Kokoro và VAIS luôn từng câu một |
| `SPEECH_QUEUE`, `SPEECH_QUEUE_SECONDS` | `4`, `10` | Số yêu cầu chờ mỗi tuyến và thời gian chờ tối đa. `0` là từ chối ngay |
| `SPEECH_RATE_PER_MINUTE` | `120` | Hạn mức mỗi địa chỉ IP mỗi phút |
| `SPEECH_DRAIN_SECONDS` | `60` | Thời gian chờ yêu cầu đang chạy khi nhận SIGTERM |
| `SPEECH_PRONUNCIATIONS` | trống | Tệp từ điển phát âm, chỉ cho `compact` |
| `SPEECH_MODELS`, `SPEECH_BUNDLES` | `models`, trống | Thư mục trọng số và thư mục gói tải sẵn |
| `SPEECH_ENGLISH_STT` | `whisper` | Với `compact`, chọn `tinyasr` để bỏ Whisper hoặc `ct2` để dùng CTranslate2 với `SPEECH_CT2_DIR` |
| `SPEECH_CT2_DIR`, `SPEECH_DEVICE` | trống, `cpu` | Backend tùy chọn |
| `VIENEU_URL`, `VIENEU_API_KEY` | trống | Máy chủ VieNeu nội bộ. Dùng `http` được với loopback, mạng riêng hoặc tên không có dấu chấm, còn lại phải là `https` |

## Từ điển phát âm cho DongLao

Chỉ dùng với cấu hình `compact`. Đặt `SPEECH_PRONUNCIATIONS` trỏ tới tệp JSON UTF-8 do quản trị viên quản lý, tối đa 1 MiB. Nếu dùng Compose, gắn tệp chỉ đọc và đặt biến trong dịch vụ `speech` qua tệp ghi đè riêng. Khởi động lại sau khi thay đổi. Bỏ biến để quay về cách đọc cũ.

```json
[
  {"voice":"dl-nora-grant","term":"OTP","say":"oh tee pee"},
  {"voice":"dl-an-duyen","term":"HaNoi","say":"Hà Nội"}
]
```

- Dùng mã `dl-...` từ `xspeech voices`. Ví dụ `anna` dùng quy tắc của `dl-nora-grant`, `my-duyen` dùng `dl-an-duyen`. Không gửi từ điển qua HTTP.
- `term` gồm 1–64 chữ hoặc số, phân biệt hoa thường. `say` thay một lần trước khi chia câu, chỉ chứa chữ, số, dấu cách. Chỉ khớp từ đứng riêng giữa khoảng trắng hoặc các dấu `, ; : ! ? … ( ) [ ] “ ” « » — "`, kể cả dấu chấm cuối từ. Nháy đơn, gạch nối và gạch chéo không tách từ. Dấu phẩy và hai chấm nằm giữa hai chữ số thuộc về số, ví dụ `1,5kg`. Với giọng Anh, `say` có dấu tiếng Việt làm cả đoạn chứa nó đọc theo tiếng Việt. Không thay trong từ ghép có gạch nối. Sau thay thế, giới hạn 4.000 ký tự, quá giới hạn trả HTTP 413.
- Với từ vựng đọc riêng, có thể dùng `phonemes` thay `say`. Giá trị là chuỗi âm vị DongLao, bao gồm dấu kết câu nếu cần. Quy tắc này chỉ áp dụng khi toàn bộ đầu vào sau cắt khoảng trắng bằng đúng `term`. Có thể lấy chuỗi tham khảo từ `DongLao::pieces` trong Rust. Kiểm tra ký tự theo bộ từ vựng của trọng số, cần nghe duyệt cách đọc thực tế.
- Mỗi cách đọc dài 1–96 ký tự. Máy chủ từ chối khởi động nếu tệp rỗng, mục trùng trong cùng giọng, giọng không có, hoặc quy tắc sai. Lưu tệp bên ngoài Git và làm mới bộ nhớ đệm âm thanh ở ứng dụng khi thay đổi cách đọc.

## Cấu hình tăng chất lượng

- **Whisper trên GPU NVIDIA.** Chuẩn bị CUDA/cuDNN tương thích CTranslate2 và một thư mục model đa ngôn ngữ đã chuyển đổi, ví dụ large-v3. Cần `model.bin`, `config.json` cùng tệp từ vựng của checkpoint. Dịch riêng bản có CUDA theo khối dưới, cần thêm CMake. Image Docker không có phần này. Đặt `SPEECH_DEVICE=cpu` và dịch với `--features accelerated` để dùng cùng backend với INT8 trên CPU. API công bố `whisper-local` khi dùng CT2.
- **Giọng Việt chất lượng cao.** Dùng VieNeu v3 Turbo tự chạy trên máy tin cậy, theo [cấu hình riêng](docs/integration.md). Bản CPU mặc định không cần tiến trình này. Không có chức năng đăng ký hoặc sao chép giọng người qua API này.

```bash
export SPEECH_PROFILE=bilingual
export SPEECH_CT2_DIR=/srv/weights/whisper-large-v3
export SPEECH_DEVICE=cuda
cargo build --release --locked --bin xspeech --features cuda
xspeech models
xspeech
```

## Kiểm thử

```bash
bash scripts/fetch-sherpa.sh
cargo test
# Toàn bộ cổng như CI, cần thêm uv và cargo-llvm-cov
bash scripts/dev-task.sh gate
cargo audit
# Cần máy chủ đang chạy và khóa trong môi trường
xspeech smoke
xspeech benchmark recordings/labels.csv vi tinyasr whisper-1
```

`cargo test` không cần trọng số. Kiểm thử phần nối với mô hình cần trọng số thật của cả ba cấu hình trong cùng một thư mục:

```bash
export SPEECH_MODELS="$PWD/models"
xspeech models
SPEECH_PROFILE=bilingual xspeech models
cargo test --features weights
```

Để đo độ phủ dòng và hàm trong `src/` với cả ba cấu hình, đặt thêm `SPEECH_CT2_DIR` trỏ tới thư mục Whisper đa ngôn ngữ định dạng CTranslate2. Phép đo chạy trên CPU, mỗi lần một ca để hạn chế bộ nhớ.

```bash
cargo llvm-cov --locked --features weights,accelerated \
  --ignore-filename-regex 'vendor/|fake_server' --show-missing-lines \
  -- --test-threads=1
```

[docs/openapi.json](docs/openapi.json) là hợp đồng HTTP, máy chủ trả đúng tệp này. Khi đổi API, sửa tệp đó cùng mã, `cargo test` đối chiếu hai bên.

CSV có ba cột `file,language,reference`. Đường dẫn tệp tương đối với CSV. Bỏ trống `reference` nếu chỉ đo thời gian. Lệnh benchmark chỉ gọi loopback. Nếu phản hồi thiếu văn bản hoặc thời lượng nằm ngoài khoảng từ một mẫu âm thanh đến 300 giây, lệnh trả mã lỗi và không in kết quả cho mô hình đang đo. Chuỗi rỗng vẫn hợp lệ khi máy không nhận ra lời nói. Xem [cách đọc số đo](docs/research/models.md).

Đo RAM đỉnh, thời gian nạp và trung vị STT/TTS trên Linux bằng `xspeech profile recordings/labels.csv vi tinyasr`. Lệnh nạp mô hình trong tiến trình riêng, đo ba lượt và đọc câu có nhãn đầu tiên, không cần máy chủ đang chạy.

Xem [vận hành](docs/ops/RUNBOOK.md) khi triển khai hoặc có sự cố, và [bảo mật](SECURITY.md) để báo lỗ hổng.

## Đóng góp

Xem [CONTRIBUTING.md](CONTRIBUTING.md). Hỏi đáp và báo lỗi bằng issue của repo, lỗ hổng bảo mật theo [SECURITY.md](SECURITY.md).

## Giấy phép

Mã dịch vụ theo [MIT](LICENSE). Giọng và model tải riêng có điều khoản riêng. [NOTICE](NOTICE) có mẫu ghi công. `deny.toml` liệt kê giấy phép được chấp nhận cho thư viện, kiểm bằng `cargo deny check licenses`.
