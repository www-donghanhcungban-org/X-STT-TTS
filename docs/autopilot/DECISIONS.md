# Nhật ký quyết định tự duyệt

> Ghi bởi `xt.py loop decide`. Phiên chính tự duyệt điểm quyết định theo tiêu chí chất lượng cuối (`LOOP-STOP-018`, ADR-0008 của khung). Người xem lại bất cứ lúc nào; đổi ý → quyết định mới ghi "thay D-NNN", không sửa mục cũ. Chủ dự án quyết đề xuất "Khi chạy thật" bằng `xt.py loop decide-prod` (mục mới), không đổi nhãn dòng cũ.

### D-001 · 2026-12-31T05:41:38+00:00 · Đặt dịch vụ giọng nói ở đâu?

- Phương án: (1) Dịch vụ độc lập tại gốc, lưu Xgold trong archive/xgold · (2) Gắn STT/TTS vào Next.js Xgold
- Chọn: Dịch vụ độc lập tại gốc, lưu Xgold trong archive/xgold
- Lý do (tiêu chí chất lượng cuối): Hai sản phẩm không chung dữ liệu hay vòng đời. Giữ bản cũ và toàn bộ migration để khôi phục.
- Đường lùi: Phục hồi cây tại 426ffc4 trên một nhánh riêng, không đụng DB.

### D-002 · 2026-12-31T05:41:44+00:00 · Chọn bộ suy luận nào cho CPU song ngữ?

- Phương án: (1) Whisper turbo + Silero VAD + Mimic3 VAIS + Kokoro qua sherpa-onnx, cho phép VieNeu nội bộ · (2) faster-whisper + Piper Lessac + nhiều runtime riêng
- Chọn: Whisper turbo + Silero VAD + Mimic3 VAIS + Kokoro qua sherpa-onnx, cho phép VieNeu nội bộ
- Lý do (tiêu chí chất lượng cuối): Một runtime CPU, trọng số tải có kiểm tra, giọng Việt có ghi rõ CC BY 4.0, tách VieNeu ra để đánh giá chất lượng. Bản Piper của Sherpa dựa trên Lessac.
- Đường lùi: Thay backend sau hợp đồng HTTP, giữ provider hiện hành của hai ứng dụng.

### D-003 · 2026-12-31T05:54:45+00:00 · Xử lý tiếng Việt trên CPU và tăng tốc GPU như thế nào?

- Phương án: (1) Thêm mô hình chuyên Việt theo lựa chọn rõ ràng và CTranslate2 cục bộ cho CPU hoặc CUDA · (2) Dùng duy nhất Whisper Turbo trên CPU
- Chọn: Thêm mô hình chuyên Việt theo lựa chọn rõ ràng và CTranslate2 cục bộ cho CPU hoặc CUDA
- Lý do (tiêu chí chất lượng cuối): Cùng 10,041 giây mẫu Việt, lượt đầu mô hình chuyên Việt chạy 2,846 giây, Whisper 49,198 giây. Giữ quyền chọn theo ngôn ngữ, chờ kiểm tra quyền trên trọng số chuyên Việt và chờ đo GPU thật.
- Đường lùi: Tắt mô hình chuyên Việt, bỏ SPEECH_CT2_DIR và dùng SPEECH_DEVICE=cpu.

### D-004 · 2026-12-31T06:08:22+00:00 · Giảm tài nguyên cho yêu cầu thuần Việt bằng cách nào?

- Phương án: (1) Cấu hình vi-cpu chỉ nạp mô hình chuyên Việt, VAD, VAIS và luật đọc Việt, giữ song ngữ mặc định · (2) Nạp lười mọi mô hình khi có yêu cầu đầu tiên · (3) Luôn nạp cả hai ngôn ngữ
- Chọn: Cấu hình vi-cpu chỉ nạp mô hình chuyên Việt, VAD, VAIS và luật đọc Việt, giữ song ngữ mặc định
- Lý do (tiêu chí chất lượng cuối): Các gói Whisper Turbo và Kokoro chiếm hơn 1 GiB trên đĩa. Cấu hình tường minh giữ thời gian phản hồi ổn định khi chạy, tránh đổi model âm thầm và cho phép kiểm quyền riêng. Vẫn cần bật mô hình chuyên Việt.
- Đường lùi: Bỏ SPEECH_PROFILE, cài lại các gói song ngữ và khởi động lại.

### D-005 · 2026-12-31T07:50:27+00:00 · Chọn mô hình nào cho cấu hình CPU song ngữ có quyền thương mại?

- Phương án: (1) TinyASR và DongLao-TTS trong cấu hình tùy chọn compact, giữ bilingual mặc định · (2) VietASR 68M và Supertonic 3 trên Sherpa · (3) Đổi mặc định sang compact ngay
- Chọn: TinyASR và DongLao-TTS trong cấu hình tùy chọn compact, giữ bilingual mặc định
- Lý do (tiêu chí chất lượng cuối): WER tiếng Việt 5,17% trên 100 câu FLEURS, giọng nghe lại sai 0-3% so với 27-29% của VAIS, RAM 346 MiB, giấy phép Apache-2.0 và MIT. Người dùng muốn tự chọn từ 10 ứng viên và chưa nghe duyệt nên chưa đổi mặc định.
- Đường lùi: Đặt SPEECH_PROFILE=bilingual và khởi động lại.

### D-006 · 2026-12-31T08:57:45+00:00 · Cấu hình mặc định của máy chủ là gì?

- Phương án: (1) compact (TinyASR và DongLao-TTS) · (2) Giữ bilingual (Whisper, Kokoro, VAIS)
- Chọn: compact (TinyASR và DongLao-TTS)
- Lý do (tiêu chí chất lượng cuối): Chủ dự án yêu cầu chuyển sau khi xem số đo. WER tiếng Việt 5,17% so với khoảng 16,5%, giọng Việt nghe lại sai 0-2,8% so với 27-29%, RAM khoảng 350 MiB.
- Đường lùi: Đặt SPEECH_PROFILE=bilingual, chạy lại bước cài trọng số và khởi động lại.

### D-007 · 2026-12-31T09:23:32+00:00 · Thêm Whisper cho tiếng Anh như thế nào?

- Phương án: (1) Nạp hai mô hình trong một tiến trình, mỗi mô hình một hàng đợi, dự phòng hai chiều, bật bằng SPEECH_ENGLISH_STT · (2) Chạy hai máy chủ và để bên gọi tự chọn · (3) Bật Whisper cho mọi máy chủ compact
- Chọn: Nạp hai mô hình trong một tiến trình, mỗi mô hình một hàng đợi, dự phòng hai chiều, bật bằng SPEECH_ENGLISH_STT
- Lý do (tiêu chí chất lượng cuối): Chủ dự án yêu cầu chạy song song và có dự phòng. Bên gọi không phải đổi mã. Để tùy chọn vì RAM đỉnh đo được là 2,5 GiB, mức mà X-Studio không cần.
- Đường lùi: Bỏ SPEECH_ENGLISH_STT và khởi động lại.

### D-008 · 2026-12-31T09:27:28+00:00 · Có bật Whisper cho tiếng Anh theo mặc định không?

- Phương án: (1) Bật mặc định, SPEECH_ENGLISH_STT=tinyasr để bỏ · (2) Giữ là tùy chọn
- Chọn: Bật mặc định, SPEECH_ENGLISH_STT=tinyasr để bỏ
- Lý do (tiêu chí chất lượng cuối): Chủ dự án yêu cầu. Tiếng Anh sai ít hơn (6,91% so với 10,14% trên 50 câu). Chấp nhận RAM đỉnh 2,5 GiB và khoảng 4 giây mỗi câu tiếng Anh.
- Đường lùi: Đặt SPEECH_ENGLISH_STT=tinyasr và khởi động lại.

### D-009 · 2026-12-31T11:05:42+00:00 · Chuyển máy chủ sang Rust native theo cách nào?

- Phương án: (1) Viết lại toàn bộ, gọi thẳng mô hình trong một tệp chạy · (2) Giữ HTTP bằng Python, chỉ chuyển suy luận
- Chọn: Viết lại toàn bộ, gọi thẳng mô hình trong một tệp chạy
- Lý do (tiêu chí chất lượng cuối): Chủ dự án yêu cầu Rust native. Hai mô hình mặc định vốn là Rust. Đầu ra đã đối chiếu trùng với bản Python.
- Đường lùi: Dựng lại image từ mã f7fd157, trọng số giữ nguyên.

### D-010 · 2026-12-31T11:12:00+00:00 · Lấy mã TinyASR, DongLao và sea-g2p từ đâu?

- Phương án: (1) Chép vào vendor/ và ghim bản · (2) Phụ thuộc git · (3) crates.io
- Chọn: Chép vào vendor/ và ghim bản
- Lý do (tiêu chí chất lượng cuối): Bản tinyasr trên crates.io theo GPL-3.0, kho git kèm 1,4 GB trọng số. Bản chép ghim mã Apache-2.0 đã thử.
- Đường lùi: Đổi đường dẫn trong Cargo.toml sang phụ thuộc git.

### D-011 · 2026-12-31T11:28:16+00:00 · Khi nào bỏ bản Python và chuyển cổng, CI sang Rust?

- Phương án: (1) Bỏ ngay, chuyển xt.yaml, CI, CodeQL, Dependabot sang Rust, giữ ngưỡng 85%, miễn trừ zip 2.6.1 chỉ dùng lúc dịch · (2) Giữ hai bản song song
- Chọn: Bỏ ngay, chuyển xt.yaml, CI, CodeQL, Dependabot sang Rust, giữ ngưỡng 85%, miễn trừ zip 2.6.1 chỉ dùng lúc dịch
- Lý do (tiêu chí chất lượng cuối): Chủ dự án giao tự quyết ngày 31/12/2026. Hai bản song song dễ lệch nhau và cổng cũ không chấm mã đang chạy.
- Đường lùi: Lấy lại mã Python và cấu hình cổng từ f7fd157.

### D-012 · 2026-12-31T12:15:52+00:00 · Giữ mô hình chuyên Việt cho cấu hình vi-cpu hay không?

- Phương án: (1) Gỡ, vi-cpu dùng TinyASR · (2) Giữ, tắt mặc định
- Chọn: Gỡ, vi-cpu dùng TinyASR
- Lý do (tiêu chí chất lượng cuối): Chủ dự án duyệt ngày 31/12/2026. Trọng số CC BY-NC-ND cấm thương mại, TinyASR sai ít hơn (5,17% so với 5,93%).
- Đường lùi: Lấy lại từ 37d2e6a.

### D-013 · 2026-12-31T12:20:48+00:00 · gitleaks bắt khóa giả trong commit 3e7bad3, xử lý thế nào?

- Phương án: (1) Miễn trừ đúng một dấu vân tay trong .gitleaksignore và bỏ chuỗi đó khỏi mã · (2) Viết lại lịch sử nhánh
- Chọn: Miễn trừ đúng một dấu vân tay trong .gitleaksignore và bỏ chuỗi đó khỏi mã
- Lý do (tiêu chí chất lượng cuối): Chuỗi 0123456789abcdef lặp hai lần chỉ dùng cho máy chủ thử cục bộ. Quy tắc cấm force-push. Bộ quét vẫn chạy đủ cho mọi commit khác.
- Đường lùi: Xóa .gitleaksignore.

### D-014 · 2026-12-31T12:20:48+00:00 · DHCB chạy X-STT-TTS thay dhcb-voice ngay không?

- Phương án: (1) Chưa thay. Thử X-STT-TTS trên ARM64 trong CI, giữ dhcb-voice cho tới khi có số đo giọng người học · (2) Thay ngay
- Chọn: Chưa thay. Thử X-STT-TTS trên ARM64 trong CI, giữ dhcb-voice cho tới khi có số đo giọng người học
- Lý do (tiêu chí chất lượng cuối): VPS DHCB là ARM64 và dhcb-voice dùng cùng mô hình cùng phiên bản, nên thay không làm tăng độ chính xác.
- Đường lùi: Bỏ job speech-arm64.

### D-015 · 2026-12-31T12:59:04+00:00 · Bốn giọng Bảo An, Mỹ Duyên, Anna, Joshep không có trong DongLao, dùng giọng nào?

- Phương án: (1) Đặt tên riêng trỏ tới giọng DongLao bốc ngẫu nhiên cùng ngôn ngữ, giới tính · (2) Chạy thêm máy chủ VieNeu để có Mỹ Duyên thật
- Chọn: Đặt tên riêng trỏ tới giọng DongLao bốc ngẫu nhiên cùng ngôn ngữ, giới tính
- Lý do (tiêu chí chất lượng cuối): Chủ dự án cho phép chọn ngẫu nhiên khi không có. VPS không có GPU và VieNeu trên CPU chỉ phục vụ một luồng.
- Đường lùi: Sửa NAMED trong src/engine.rs.

### D-016 · 2026-12-31T12:59:04+00:00 · DHCB dùng dịch vụ giọng nói nào?

- Phương án: (1) X-STT-TTS, bỏ dhcb-voice (chủ dự án yêu cầu, thay D-014) · (2) Giữ dhcb-voice
- Chọn: X-STT-TTS, bỏ dhcb-voice (chủ dự án yêu cầu, thay D-014)
- Lý do (tiêu chí chất lượng cuối): Chủ dự án nhắn bỏ dhcb, chuyển hết về X. Một mã nguồn cho hai ứng dụng, cờ vẫn tắt nên người học chưa bị ảnh hưởng.
- Đường lùi: Khôi phục services/voice trong kho dhcb từ lịch sử Git.

### D-017 · 2026-12-31T13:34:03+00:00 · Cài X-STT-TTS lên VPS bằng cách nào?

- Phương án: (1) Docker Compose với một lệnh cài, thêm Caddy khi cần HTTPS cho máy khác · (2) Phát hành tệp chạy dịch sẵn kèm systemd
- Chọn: Docker Compose với một lệnh cài, thêm Caddy khi cần HTTPS cho máy khác
- Lý do (tiêu chí chất lượng cuối): Dùng lại image đã kiểm trong CI cho x86-64 và ARM64, không phụ thuộc glibc và FFmpeg của máy. Cập nhật bằng cách chạy lại lệnh.
- Đường lùi: Bỏ scripts/install-vps.sh và compose.https.yaml.

### D-018 · 2026-12-31T15:04:58+00:00 · Nâng khung 3.53.0 có nhận workflow và AGENTS.md mẫu mới không?

- Phương án: (1) Chỉ nhận công cụ, hook và skill, giữ AGENTS.md và workflow của dự án · (2) Nhận cả 7 workflow tự động mới và AGENTS.md mẫu
- Chọn: Chỉ nhận công cụ, hook và skill, giữ AGENTS.md và workflow của dự án
- Lý do (tiêu chí chất lượng cuối): Workflow mới có quyền ghi và AGENTS.md mẫu cho tự deploy, tự đổi cổng. Chủ dự án chỉ yêu cầu 3.53.0, L4 và auto-merge.
- Đường lùi: Chạy lại install.py với --with-github, rồi gộp tay AGENTS.md.xtemplates-new.

### D-019 · 2026-12-31T15:19:19+00:00 · Bổ sung CI bằng cách nào?

- Phương án: (1) Workflow checks.yml riêng, công cụ chạy bằng image ghim digest · (2) Cài các workflow mẫu của X-Templates
- Chọn: Workflow checks.yml riêng, công cụ chạy bằng image ghim digest
- Lý do (tiêu chí chất lượng cuối): Chủ dự án duyệt ngày 31/12/2026. Workflow riêng chỉ có quyền đọc, không đụng job đang bắt buộc trong ci.yml.
- Đường lùi: Xóa checks.yml, pull-request.yml, scripts/check-commits.sh và scripts/check-image-audio.sh.

### D-020 · 2026-12-31T15:43:11+00:00 · Bỏ lỗ hổng CRITICAL do FFmpeg của Debian kéo vào image bằng cách nào?

- Phương án: (1) Tự dịch FFmpeg 8.1.4 chỉ có âm thanh, nền Debian 13 · (2) Giữ gói Debian và miễn trừ từng CVE · (3) Chỉ chuyển sang gói FFmpeg của Debian 13
- Chọn: Tự dịch FFmpeg 8.1.4 chỉ có âm thanh, nền Debian 13
- Lý do (tiêu chí chất lượng cuối): Trivy báo 18 mục CRITICAL trong image. mbedtls và libxml2 của Debian 13 vẫn chưa vá. Bản tự dịch bỏ hẳn các thư viện đó, không có mạng và video. Trivy không quét được bản tự dịch nên checks.yml kiểm bản vá mới hằng tuần.
- Đường lùi: Trả lại Dockerfile trước D-020 (bỏ cả giai đoạn `ffmpeg` và hai dòng `COPY --from=ffmpeg`).

### D-021 · 2026-12-31T16:32:56+00:00 · Tên dự án là gì?

- Phương án: (1) X-Speech (chủ dự án chọn ngày 31/12/2026) · (2) Giữ X-STT-TTS
- Chọn: X-Speech (chủ dự án chọn ngày 31/12/2026)
- Lý do (tiêu chí chất lượng cuối): Dễ đọc, khớp tệp chạy xspeech và các biến X_SPEECH_* của DHCB. Chưa máy nào chạy thật nên đổi lúc này rẻ nhất.
- Đường lùi: Hoàn tác PR đổi tên và đổi lại tên repo trên GitHub.

### D-022 · 2027-01-01T00:33:18+00:00 · Cài máy chủ GPU tùy chọn trên Linux có systemd bằng cách nào?

- Phương án: (1) Giữ bản CPU và CUDA riêng, chuyển về CPU khi CUDA lỗi · (2) Dùng chung một tệp phụ thuộc thư viện CUDA
- Chọn: Giữ bản CPU và CUDA riêng, chuyển về CPU khi CUDA lỗi
- Lý do (tiêu chí chất lượng cuối): Đã thử trên WSL với RTX A1000. Tệp CPU chạy được khi thiếu cuDNN hoặc driver.
- Đường lùi: Dừng dịch vụ người dùng, dùng lại Docker Compose hoặc tệp CPU.

### D-023 · 2027-01-01T01:46:58+00:00 · Khi nào smoke được bỏ qua câu tiếng Anh?

- Phương án: (1) Chỉ khi có vi-vais và máy chủ chỉ công bố TinyASR cho nhận dạng · (2) Dựa vào SPEECH_PROFILE của tiến trình gọi smoke
- Chọn: Chỉ khi có vi-vais và máy chủ chỉ công bố TinyASR cho nhận dạng
- Lý do (tiêu chí chất lượng cuối): Máy chủ có thể chạy với cấu hình khác máy gọi. Đã tái hiện smoke trả 0 khi danh mục giọng trống. Cấu hình compact dùng TinyASR vẫn cần đọc được tiếng Anh.
- Đường lùi: Hoàn tác thay đổi smoke, giữ nguyên API máy chủ.

### D-024 · 2027-01-01T02:28:30+00:00 · Duyệt PLAN hoàn thiện X-Speech từ các mục đang mở?

- Phương án: (1) Tách hợp đồng, phụ thuộc, kiểm thử và các cổng cần duyệt · (2) Phát hành ngay dựa trên smoke cục bộ
- Chọn: Tách hợp đồng, phụ thuộc, kiểm thử và các cổng cần duyệt
- Lý do (tiêu chí chất lượng cuối): Sáu MUST chưa đạt và VPS chưa đo. Cần kiểm chứng từng phần độc lập.
- Đường lùi: Dừng vòng lặp, giữ máy chủ hiện tại và hoàn tác từng PR.

### D-025 · 2027-01-01T02:45:50+00:00 · Làm sao bỏ ZIP 2 mà giữ VITS Việt?

- Phương án: (1) Ghim mã sherpa-onnx-sys 1.13.8 và đổi ZIP khi dịch · (2) Nâng Sherpa 2.0.4
- Chọn: Ghim mã sherpa-onnx-sys 1.13.8 và đổi ZIP khi dịch
- Lý do (tiêu chí chất lượng cuối): 9/9 ca trọng số đạt, audit 264 gói không miễn trừ. Bản 2.0.4 từng không phát âm VITS Việt.
- Đường lùi: Bỏ patch khi upstream qua bộ trọng số và audit.

### D-026 · 2027-01-01T11:16:26+00:00 · Áp dụng BASE-DEP-003 cho Rust khi không có cam kết hỗ trợ 90 ngày thế nào?

- Phương án: (1) Duy trì điều kiện 90 ngày cho mọi ngôn ngữ · (2) Riêng Rust phải ghim đúng stable mới nhất, kiểm hằng tuần và chặn phát hành khi không xác minh được hoặc sai phiên bản
- Chọn: Riêng Rust phải ghim đúng stable mới nhất, kiểm hằng tuần và chặn phát hành khi không xác minh được hoặc sai phiên bản
- Lý do (tiêu chí chất lượng cuối): Chủ dự án duyệt ngày 01/01/2027. Theo https://rust-lang.org/policies/security/ chỉ stable mới nhất nhận cập nhật bảo mật trong các bản ổn định. Giữ nguyên cargo audit và kiểm toán CI.
- Đường lùi: Khôi phục tiêu chí 90 ngày cho Rust và chặn phát hành khi chưa có bằng chứng.

### D-027 · 2027-01-01T11:31:39+00:00 · Xử lý TinyASR trả rỗng trên từ tiếng Anh ngắn thế nào?

- Phương án: (1) Hạ ngưỡng VAD hoặc thêm đệm · (2) Chỉ xét ứng viên kế tiếp khi giả thuyết rỗng thắng sát điểm và có tiếng nói rõ
- Chọn: Chỉ xét ứng viên kế tiếp khi giả thuyết rỗng thắng sát điểm và có tiếng nói rõ
- Lý do (tiêu chí chất lượng cuối): Trong 400 mục từ, 202 rỗng dù ba khung mạnh nhất đều trên 0,97. Đệm còn 174 rỗng. Giới hạn chênh log 4 và bốn khung liên tiếp từ 0,95 trên một đoạn tiếng Anh tối đa 2 giây còn 16 rỗng. Không đưa đáp án vào mô hình.
- Đường lùi: Bỏ lời gọi prefer_short_speech và hoàn nguyên bản vá TinyASR.

### D-028 · 2027-01-01T13:44:59+00:00 · Áp dụng ưu tiên từ điển thế nào khi có nguy cơ sửa sai từ đúng?

- Phương án: (1) Luôn chọn từ trong danh sách nếu sát điểm · (2) Bảo vệ từ hợp lệ, xét phương án cạnh tranh và kiểm tra trên mẫu ngoài danh sách
- Chọn: Bảo vệ từ hợp lệ, xét phương án cạnh tranh và kiểm tra trên mẫu ngoài danh sách
- Lý do (tiêu chí chất lượng cuối): Phép thử cũ mất 25 kết quả đúng. Thử ngoại tuyến có bảo vệ giữ cả 8.951 kết quả đúng, cần kiểm tra độc lập trước khi bật.
- Đường lùi: Giữ nguyên dịch vụ b524ddd, bỏ công cụ thử ngoại tuyến.

### D-029 · 2027-01-01T15:11:35+00:00 · Xử lý nguy cơ nhận nhầm từ ngoài bài ở D-028 thế nào?

- Phương án: (1) Ghi đè bản chép theo từ điển · (2) Xuất ứng viên cục bộ, kiểm chứng bằng lượt nghe biến đổi, giữ nguyên API và điểm học viên
- Chọn: Xuất ứng viên cục bộ, kiểm chứng bằng lượt nghe biến đổi, giữ nguyên API và điểm học viên
- Lý do (tiêu chí chất lượng cuối): Nhóm AWB/KAL có 46 thay vì 33 lượt nhầm vào danh sách. Cần tách đường đo và đường chấm.
- Đường lùi: Bỏ công cụ đo và không thu ứng viên, giữ bộ giải mã mặc định.
- Đính chính (rà PR #83): `--confirmed` chỉ đối chiếu với đường thắng độ rộng 12 của cùng lần giải mã, không dùng âm thanh biến đổi để đổi bản chép.

### D-030 · 2027-01-01T15:15:35+00:00 · Cấu hình cách đọc tên riêng và chữ viết tắt cho DongLao ở đâu?

- Phương án: (1) Thay toàn cục hoặc cho khách HTTP truyền lệnh phát âm · (2) Từ điển cục bộ do quản trị viên nạp, tách theo giọng, không đổi API
- Chọn: Từ điển cục bộ do quản trị viên nạp, tách theo giọng, không đổi API
- Lý do (tiêu chí chất lượng cuối): Các giọng Việt và Anh đọc cùng chữ khác nhau. Kiểm tra kích thước, giọng và ký tự lúc khởi động. Mặc định tắt để giữ hành vi cũ.
- Đường lùi: Bỏ SPEECH_PRONUNCIATIONS rồi khởi động lại.

### D-031 · 2027-01-01T16:44:47+00:00 · STT bước 4: thử mô hình thứ hai nào và phối hợp với TinyASR ra sao?

- Phương án: (1) Chỉ đo các mô hình nhỏ chạy được trên sherpa-onnx 1.13.8 (Whisper tiny.en/base.en, Moonshine tiny/base, Parakeet 110M); gọi lần hai khi TinyASR rỗng hoặc ra từ ngoài DHCB+CMUdict, đoạn tối đa 2 giây · (2) Đo cả mô hình 0.6B hoặc nâng sherpa-onnx
- Chọn: Chỉ đo các mô hình nhỏ chạy được trên sherpa-onnx 1.13.8 (Whisper tiny.en/base.en, Moonshine tiny/base, Parakeet 110M); gọi lần hai khi TinyASR rỗng hoặc ra từ ngoài DHCB+CMUdict, đoạn tối đa 2 giây
- Lý do (tiêu chí chất lượng cuối): Giới hạn 3 GB dùng chung và sherpa 2.x làm hỏng VITS Việt. Luật phối hợp không dùng nhãn thật, chốt trước khi đo.
- Đường lùi: Xóa công cụ đo ngoại tuyến, máy chủ không đổi.

### D-032 · 2027-01-02T08:50:06+00:00 · Nâng chất lượng STT khi chưa có giọng học viên được phép dùng?

- Phương án: (1) Tinh chỉnh âm học trên giọng tổng hợp · (2) Huấn luyện bộ chọn giả thuyết ngoại tuyến với từ độc lập và đối chứng ngoài bài
- Chọn: Huấn luyện bộ chọn giả thuyết ngoại tuyến với từ độc lập và đối chứng ngoài bài
- Lý do (tiêu chí chất lượng cuối): Có sẵn giả thuyết TinyASR và mốc cố định. Kiểm được sai lệch từ vựng, không thay trọng số dịch vụ hoặc học từ bộ nghiệm thu.
- Đường lùi: Bỏ bộ chọn và giữ b524ddd.

### D-033 · 2027-01-02T09:18:17+00:00 · Xử lý bản rỗng và từ ngắn sau D-032 thế nào?

- Phương án: (1) Hạ ngưỡng điểm chung · (2) Học so sánh từng cặp, có lựa chọn giữ nguyên và tập phát triển riêng
- Chọn: Học so sánh từng cặp, có lựa chọn giữ nguyên và tập phát triển riêng
- Lý do (tiêu chí chất lượng cuối): D-032 không giảm rỗng. Huấn luyện với phương án giữ nguyên khi thiếu đáp án đúng và kiểm thử từ ngoài bài trước khi đổi dịch vụ.
- Đường lùi: Chạy lại confidence.py không bật xếp hạng cặp, dịch vụ giữ nguyên.

### D-034 · 2027-01-02T09:21:29+00:00 · D-033 không phục hồi ca rỗng, nên thử gì tiếp?

- Phương án: (1) Dừng ở kết quả âm · (2) Học xếp hạng khi có đáp án trong danh sách, tách riêng quyết định từ chối
- Chọn: Học xếp hạng khi có đáp án trong danh sách, tách riêng quyết định từ chối
- Lý do (tiêu chí chất lượng cuối): Chỉ 5/52 ca rỗng tập phát triển có đáp án, cả 5 không phải đường thắng. Giữ D-033 để đối chiếu, thử riêng trên cùng dữ liệu với ngưỡng nghiệm thu không đổi.
- Đường lùi: Bỏ chế độ conditional và giữ máy chủ hiện tại.

### D-035 · 2027-01-02T09:45:53+00:00 · Giảm nhầm từ ngoài bài của D-034 bằng cách nào?

- Phương án: (1) Chặn mọi lần đưa từ vào bài · (2) Học bộ lọc từ các cặp cách một âm vị, kiểm trên cặp riêng và bộ cũ
- Chọn: Học bộ lọc từ các cặp cách một âm vị, kiểm trên cặp riêng và bộ cũ
- Lý do (tiêu chí chất lượng cuối): D-034 blocked mất ròng 54 mẫu đúng. Thử từ chối có chọn lọc, không thay ngưỡng và không đưa đáp án vào bộ chọn.
- Đường lùi: Bỏ bộ lọc, chạy lại D-034 ngoại tuyến.

### D-036 · 2027-01-02T09:50:01+00:00 · Sau khi bộ lọc D-035 chặn hết đề xuất, làm sao giữ lợi ích đã có?

- Phương án: (1) Chấp nhận tăng nhầm · (2) Đòi đồng thuận với D-032 cho lần chuyển vào bài, giữ D-032 khi hai bộ chọn bất đồng ngoài bài
- Chọn: Đòi đồng thuận với D-032 cho lần chuyển vào bài, giữ D-032 khi hai bộ chọn bất đồng ngoài bài
- Lý do (tiêu chí chất lượng cuối): Chỉ 55 chuyển đổi huấn luyện và 18 phát triển, ngưỡng 1 loại mọi chuyển đổi. Đối chiếu hai bộ chọn đã huấn luyện, không thay ngưỡng nghiệm thu.
- Đường lùi: Bỏ chế độ đồng thuận và giữ b524ddd.

### D-037 · 2027-01-02T10:09:29+00:00 · Khai thác mẫu khó và học từ tín hiệu âm thanh sau D-035 như thế nào?

- Phương án: (1) Chỉnh trực tiếp trọng số TinyASR lượng tử hóa · (2) Đóng băng bộ mã hóa và huấn luyện lớp dự đoán âm vị từ các khung âm thanh
- Chọn: Đóng băng bộ mã hóa và huấn luyện lớp dự đoán âm vị từ các khung âm thanh
- Lý do (tiêu chí chất lượng cuối): Repo có đường suy luận TZF, không có checkpoint huấn luyện. Học lớp riêng trên mẫu tổng hợp cho phép so với D-034, không sửa trọng số hoặc API dịch vụ.
- Đường lùi: Bỏ lớp ngoại tuyến và trình xuất đặc trưng.

### D-038 · 2027-01-02T10:12:44+00:00 · D-037 tăng ròng 25 mẫu, có thể bổ sung cho D-032 không?

- Phương án: (1) Giữ riêng hai kết quả · (2) Ưu tiên D-032, chỉ bổ sung khi có xác nhận âm học cho đề xuất vào bài
- Chọn: Ưu tiên D-032, chỉ bổ sung khi có xác nhận âm học cho đề xuất vào bài
- Lý do (tiêu chí chất lượng cuối): D-032 giữ nguyên bản rỗng và D-037 có 2 ca điền đúng trên bộ gốc. Thử một quy tắc cố định, giữ ngưỡng đã chọn và báo cáo lại cả đối chứng.
- Đường lùi: Chạy acoustic.py không có --combine.
