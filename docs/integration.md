# Tích hợp cho hai ứng dụng

## X-Studio

Ghép mục `tts` của [media.yaml mẫu](../examples/media.yaml) vào cấu hình đang có. Đặt `SPEECH_API_KEY` trên worker. Nếu worker chạy trong container khác, loopback là chính container đó. Dùng tên dịch vụ nội bộ và giữ hậu tố `/v1`.

Đối chiếu adapter OpenAITTS tại phiên bản `9dae05d`. Worker gửi `POST /audio/speech` sau base URL, yêu cầu MP3, ánh xạ tốc độ chậm 0,9 và nhanh 1,15. Với cảnh tiếng Anh, đặt `voice_id: narrator_en`. Cảnh tiếng Việt dùng `narrator_vi`. Không đặt `instructions` vì backend này không hỗ trợ chỉ dẫn văn phong. Dùng STT với `response_format=srt` hoặc `vtt` để nhập phụ đề theo cảnh. Duyệt giọng và nhịp cắt trước khi xuất.

Đổi giọng hoặc model cần làm mới cache theo phiên bản. Không đồng nhất tiếng Anh với mọi nhân vật khi nhiều vai dùng chung một cấu hình.

## DHCB

DHCB gọi máy chủ này từ [mô-đun xSpeech trong repo dhcb](https://github.com/www-donghanhcungban-org/dhcb/blob/main/packages/core-ai/xSpeech.ts). Mặc định tắt. Khai báo trong `.env` của DHCB:

```bash
X_SPEECH_SERVERS="http://127.0.0.1:8766|KHOA_1 https://voice.example.org|KHOA_2"
X_SPEECH_TTS=1
X_SPEECH_STT=1
```

- `X_SPEECH_TTS=1` chỉ đọc thay khi nhà cung cấp chính của DHCB lỗi. Nên bật cờ này trước.
- `X_SPEECH_STT=1` đưa bản ghi của người học qua X-STT-TTS trước, lỗi thì quay về nhà cung cấp. Đo trên giọng người học thật trước khi bật.
- Khóa nằm trong `.env.speech.local` của từng VPS. Không đưa khóa vào Vite hay trình duyệt.
- Văn bản STT chỉ cho biết nội dung nghe được. Không dùng WER làm điểm phát âm.

Ứng dụng Node khác có thể dùng [adapter mẫu](../examples/dhcb.mjs), cung cấp `transcribeAudio(ArrayBuffer, mime, lang)` và `generateAudio(text, lang)`, với `SPEECH_URL` và `SPEECH_API_KEY`. Cần Node 22 trở lên.

Adapter và media.yaml mẫu khớp với cấu hình `compact`. Nếu máy chủ chạy `bilingual`, đặt `SPEECH_PROFILE=bilingual` ở cả phía adapter và đổi media.yaml sang `vi-vais`, `af_heart`, `am_michael`. Tên model hoặc giọng không có trong cấu hình đang chạy sẽ nhận 422.

### Một hoặc nhiều VPS

Cài từng máy bằng `scripts/install-vps.sh` theo README. Các máy độc lập, không chia sẻ dữ liệu, mỗi máy một khóa. Ứng dụng gọi là bên chia việc:

1. Đưa yêu cầu vào máy đang có ít việc nhất.
2. Máy trả 429, 5xx hoặc không trả lời thì thử máy kế và tạm nghỉ máy đó 30 giây.
3. Đặt một hạn chờ chung cho cả lượt, để người học không chờ lâu hơn vì có nhiều máy.

DHCB đã làm đúng ba bước này. Thử ngày 31/12/2026 với hai máy chủ và 12 yêu cầu cùng lúc: chia 6/6, tắt một máy thì máy kia trả đủ 12. Thêm hoặc bớt máy chỉ cần sửa `X_SPEECH_SERVERS` rồi khởi động lại DHCB.

Địa chỉ `http` chỉ dùng khi máy chủ nằm cùng máy với ứng dụng. Giữa hai máy phải có HTTPS vì bản ghi là giọng người thật. Nếu VPS ở nước khác hoặc của nhà cung cấp khác, xem lại chính sách quyền riêng tư trước.

### Bốn giọng chính

| Tên gọi | Tên hiển thị | Ngôn ngữ | Giọng DongLao phía sau |
|---|---|---|---|
| `bao-an` | Bảo An | Việt, nam, miền Nam | `dl-dung-trung` |
| `my-duyen` | Mỹ Duyên | Việt, nữ, miền Nam | `dl-an-duyen` |
| `anna` | Anna | Anh, nữ | `dl-nora-grant` |
| `joseph` | Joseph | Anh, nam | `dl-ethan-vance` |

DongLao không có giọng nào mang bốn tên này. Giọng thay thế bốc ngẫu nhiên cùng ngôn ngữ và giới tính trong nhóm TinyASR nghe lại đúng hoàn toàn (D-015). Đổi giọng phía sau thì sửa `NAMED` trong `src/engine.rs` và làm mới cache âm thanh. VieNeu v3 Turbo có giọng Mỹ Duyên riêng, cần chạy thêm một máy chủ nên chưa dùng.

### Tải đồng thời

Đo ngày 31/12/2026 trên 4 CPU x86-64, 2 luồng mỗi mô hình, câu nói khoảng 5 giây, gửi dồn cùng lúc. Cột lâu nhất là thời gian chờ của người cuối.

| Việc | Câu mỗi giây | 1 người | 8 người, lâu nhất | 16 người, lâu nhất |
|---|---:|---:|---:|---:|
| Nhận dạng Việt, TinyASR | 4,2 | 0,24 s | 1,9 s | 3,8 s |
| Nhận dạng Anh, TinyASR | 5,7 | 0,16 s | 1,4 s | 2,8 s |
| Nhận dạng Anh, Whisper | **0,5** | 1,9 s | **15,7 s** | chưa đo |
| Đọc câu Việt 12 từ, DongLao | 2,7 | 0,36 s | 3,1 s | chưa đo |

RAM đỉnh 287 MiB khi `SPEECH_ENGLISH_STT=tinyasr`, 2,2 GiB khi có Whisper. Với lớp học nói cùng lúc trên CPU, dùng TinyASR cho cả hai ngôn ngữ. Mọi yêu cầu của DHCB đến từ một địa chỉ, nên nâng `SPEECH_RATE_PER_MINUTE` và `SPEECH_QUEUE`, rồi giới hạn từng người học ở DHCB.

Bảng trên xử lý từng câu một. Đo lại cùng ngày với `SPEECH_THREADS=1`, `SPEECH_PARALLEL=4` trên 4 CPU x86-64, 8 người gửi cùng lúc:

| Việc | Từng câu một, 2 luồng | 4 câu song song |
|---|---:|---:|
| Nhận dạng Việt | 3,6 câu/s, lâu nhất 2,2 s | 8,7 câu/s, lâu nhất 1,0 s |
| Đọc câu Việt | 2,0 câu/s, lâu nhất 4,2 s | 6,0 câu/s, lâu nhất 1,4 s |

RAM đỉnh tăng từ 302 lên 382 MiB, vì các câu dùng chung trọng số. Chưa đo trên ARM64.

DHCB chuyển từ dịch vụ riêng `dhcb-voice` sang máy chủ này theo quyết định của chủ dự án (D-016, thay D-014).

Chỉ worker hoặc backend gọi dịch vụ, không gọi từ trình duyệt.

## VieNeu nội bộ

Chọn [VieNeu v3 Turbo](https://github.com/pnnbao97/VieNeu-TTS/blob/63aead5deb7b21c1301c6e4dcd6be1edf19a1bbb/apps/openai_speech.py) với các trọng số cục bộ và giọng đã được phép sử dụng. Trong repo VieNeu đã cài, chạy `uv run python -m apps.openai_speech`, cấu hình CPU hoặc GPU theo repo đó. Giới hạn địa chỉ lắng nghe và đặt khóa riêng `VIENEU_API_KEY`. Tại X-STT-TTS, đặt cùng khóa VieNeu và `VIENEU_URL` là URL gốc nội bộ, ví dụ `http://127.0.0.1:8000` nếu hai tiến trình chung máy. Không thêm `/v1`. Chỉ bật khi đã kiểm tra chính sách lưu dữ liệu và quyền giọng.

Hai ID `vi-haidang`, `vi-maianh` chọn Hải Đăng và Mai Anh. Yêu cầu dùng PCM 48 kHz để tránh WAV có độ dài chưa xác định. FFmpeg đổi tốc độ và đóng gói cho X-Studio. Không chuyển tiếp khóa gọi X-STT-TTS sang VieNeu. Không dùng dịch vụ trả phí. Nếu chỉ muốn xử lý trong một tiến trình, để trống hai biến VieNeu.

## Phục hồi và giới hạn

401 kiểm tra khóa, 400 kiểm tra mã âm thanh, 413 chia tệp, 422 kiểm tra model, giọng, tốc độ và trường JSON, 429 nghĩa là hàng đợi đầy (`engine_busy`) hoặc vượt hạn mức (`rate_limited`), đợi theo Retry-After, 502 kiểm tra VieNeu, 503 kiểm tra tiến trình và bộ nhớ. Không thử lại vô hạn. Với MP4 không truyền tuần tự được, chuyển sang WAV/FLAC trên máy khách trước khi gửi. Giữ một tiến trình cho mỗi bộ model và giám sát thời gian xử lý trước khi tăng số tiến trình.
