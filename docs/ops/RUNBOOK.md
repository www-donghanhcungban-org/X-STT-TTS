# Vận hành máy chủ giọng nói

Cập nhật 31/12/2026. Chưa có môi trường production. Người trực là người bảo trì repo. Báo sự cố bằng issue mẫu `incident`, lỗ hổng theo [SECURITY.md](../../SECURITY.md).

Khóa `SPEECH_API_KEY` và `VIENEU_API_KEY` nằm trong kho bí mật của máy chạy hoặc tệp `.env` chỉ chủ dịch vụ đọc được. Không ghi giá trị vào tài liệu hay log.

## Kiểm tra trước phát hành

Theo [D-026](../autopilot/DECISIONS.md), riêng Rust phải khớp bản stable mới nhất đến số bản vá. CI đối chiếu hằng tuần. Từ nhánh chính, thay tên tag dưới đây bằng phiên bản sắp công bố và chạy lại ngay trước khi đẩy tag. Bất kỳ lệnh nào thất bại, kể cả lỗi mạng, đều chặn phát hành. Kiểm toán phải dùng Cargo.lock của ứng viên.

```bash
set -e
tag=v0.2.0
test "$(git cat-file -t "$tag")" = tag
git diff --exit-code "$tag" HEAD -- Cargo.toml Cargo.lock rust-toolchain.toml .cargo/audit.toml
python3 tests/test_rust_release.py
python3 scripts/check-rust-release.py "$tag"
python3 scripts/check-audit.py
cargo audit
python3 .xtemplates/scripts/xt.py blueprint-status BLUEPRINT.md --strict
```

## Triển khai

Trên VPS dùng một lệnh cho cả cài mới và cập nhật, thêm `--domain` khi ứng dụng ở máy khác:

```bash
bash scripts/install-vps.sh
```

Với bản cài này, thêm `--env-file .env.speech.local` vào mọi lệnh `docker compose` bên dưới. Có tên miền thì thêm cả `-f compose.yaml -f compose.https.yaml`. Triển khai thủ công:

```bash
docker compose build
docker tag x-speech:local "x-speech:$(git rev-parse --short HEAD)"
docker compose up -d
curl -fsS http://127.0.0.1:8766/readyz
xspeech smoke
```

`xspeech smoke` chạy trên máy có tệp chạy, hoặc trong container bằng `docker compose exec speech xspeech smoke`.

## Quay lại bản trước

Giữ image và volume trọng số của bản trước. Bản dựng trước khi đổi tên dự án mang nhãn `x-stt-tts:<commit>`. Không có cơ sở dữ liệu nên không cần khôi phục dữ liệu.

```bash
docker tag x-speech:<commit trước> x-speech:local
docker compose up -d --no-build
curl -fsS http://127.0.0.1:8766/readyz
```

## Chẩn đoán

```bash
docker compose ps
docker compose logs --since 15m speech
docker stats --no-stream
```

Chỉ xem lỗi, hoặc theo dõi trực tiếp bằng cách thêm `--follow`:

```bash
docker compose logs --no-log-prefix --since 24h speech | grep -E '"level":"(WARNING|ERROR)"'
```

Tìm mọi dòng của một yêu cầu, dùng mã mà bên gọi nhận được trong tiêu đề `X-Request-ID`:

```bash
docker compose logs --no-log-prefix speech | grep -F '<mã yêu cầu>'
```

Mỗi yêu cầu có một dòng `http.request` với mã HTTP và thời gian xử lý. Mỗi lỗi có `exception.type`, `exception.message` cố định, `exception.causes` và `exception.stacktrace`. Lỗi chưa lường trước có thêm `exception.location`, còn mô tả bị giữ lại vì có thể nhắc lại câu chữ. Log không chứa câu chữ, âm thanh hay khóa. Compose giữ tối đa 5 tệp, mỗi tệp 10 MB. `docker compose down` xóa log cùng container, nên hãy lưu ra ngoài trước nếu đang điều tra sự cố.

| Dấu hiệu | Nguyên nhân thường gặp | Việc cần làm |
|---|---|---|
| Tiến trình thoát mã 2 | Biến môi trường sai | Đọc tên biến ở stderr, sửa rồi chạy lại |
| `cannot load the models` khi khởi động | Chưa cài trọng số cho cấu hình đang chọn | Chạy lại dịch vụ `models` với cùng `SPEECH_PROFILE` |
| `SHA-256 mismatch` | Tải hỏng hoặc nguồn thay đổi | Không bỏ qua phép kiểm. Tải lại, nếu vẫn sai thì dừng và kiểm tra nguồn |
| 429 `engine_busy` | Hàng đợi đầy | Xem `duration_ms`, giảm tải hoặc thêm một máy chủ |
| `STT failure in …` nhưng bên gọi vẫn nhận 200 | Mô hình chính lỗi hoặc bận, mô hình thứ hai đã làm thay | Xem `X-Speech-Model`. Nếu lặp lại, kiểm RAM và tải của mô hình chính |
| 429 `rate_limited` | Một địa chỉ vượt hạn mức | Tìm bên gọi lặp. Sau proxy, mọi người dùng chung một địa chỉ nên cần tăng `SPEECH_RATE_PER_MINUTE` |
| 502 `voice_unavailable` | VieNeu không trả lời | Kiểm tra tiến trình VieNeu, tạm chuyển giọng khác |
| 503 | Lỗi suy luận hoặc đang nạp | Tìm trường `error` theo `request_id`, kiểm RAM |
| 500 `internal_error` | Lỗi chưa lường trước | Mở issue kèm `request_id` và `exception.location` |

## Đổi khóa

Tạo khóa mới, cập nhật cả máy chủ lẫn bên gọi rồi khởi động lại. Khi nghi lộ khóa, chặn truy cập trước.
