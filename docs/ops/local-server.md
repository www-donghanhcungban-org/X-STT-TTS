# Máy chủ cá nhân trên Linux hoặc WSL

Cần systemd của người dùng, Rust theo rust-toolchain.toml, G++, FFmpeg, OpenSSL, curl và bzip2. Chạy từ thư mục dự án. Cổng 8766 phải dành riêng cho X-Speech.

```bash
bash scripts/install-local.sh
systemctl --user status xspeech
curl -fsS http://127.0.0.1:8766/readyz
```

Lần đầu tạo khóa trong `~/.config/xspeech/server.env` với quyền 600. Giữ khóa ở phía máy chủ. Chạy lại giữ nguyên tệp này. Cấu hình mới dùng compact và chỉ nghe loopback. Trọng số ở `~/.local/share/xspeech/models`. Đổi cấu hình hoặc cập nhật phần mềm thì chạy lại lệnh cài. Dùng `systemctl --user disable --now xspeech` để dừng và bỏ tự khởi động, vẫn giữ dữ liệu.

Dịch vụ khởi động theo systemd của tài khoản. Kiểm tra `loginctl show-user "$USER" -p Linger` nếu cần chạy sau đăng xuất. Trên WSL, Windows phải đang chạy bản phân phối Linux. Tắt máy hoặc ngủ sẽ ngắt dịch vụ.

## Tùy chọn NVIDIA

Trình cài CPU không yêu cầu GPU. Để bật tăng tốc, chuẩn bị bộ công cụ CUDA, cuDNN, CMake và một checkpoint Whisper đa ngôn ngữ dạng CTranslate2 trong `~/.local/share/xspeech/ct2`. Đặt các tệp model.bin, config.json và từ vựng trực tiếp tại đó. Kiểm tra quyền dùng và mã băm trước khi cài. Thư viện dùng chung có thể đặt trong `~/.local/share/xspeech/lib`.

```bash
bash scripts/fetch-sherpa.sh
cargo build --release --locked --features cuda --bin xspeech --target-dir target/cuda
bash scripts/install-local.sh target/cuda/release/xspeech
```

Mỗi lần cập nhật có GPU, truyền lại tệp CUDA cùng phiên bản. Nếu bỏ đối số này, trình cài đổi tên bản CUDA cũ thành xspeech-cuda.previous và chỉ chạy CPU. Dịch vụ kiểm tra nvidia-smi, tệp chạy CUDA và trọng số khi khởi động. Nếu thiếu hoặc tiến trình CUDA thoát lỗi, dịch vụ dùng tệp CPU. Yêu cầu đang chạy có thể bị ngắt. Đặt `XSPEECH_GPU=off` trong tệp cấu hình để buộc dùng CPU. Khởi động lại bằng `systemctl --user restart xspeech` để thử GPU lần nữa.

Với compact, TinyASR xử lý tiếng Việt và DongLao đọc cả hai ngôn ngữ. Whisper xử lý tiếng Anh. Khi chạy trực tiếp, dùng `SPEECH_ENGLISH_STT=ct2`, `SPEECH_DEVICE=cuda` và `SPEECH_CT2_DIR` cho compact. Trình khởi chạy tự đặt ba biến này. Các ứng dụng nên dùng `whisper-1` hoặc bỏ tên mô hình để tự chọn. Tên `whisper-local` chỉ tồn tại khi chạy CTranslate2. Cấu hình vi-cpu hoặc tinyasr luôn dùng CPU.

## Xác minh

```bash
bash scripts/test-local.sh
systemd-run --user --wait --pipe --collect \
  --property="EnvironmentFile=$HOME/.config/xspeech/server.env" \
  "$HOME/.local/share/xspeech/bin/xspeech-cpu" smoke
journalctl --user -u xspeech -n 20
```

Ngày 01/01/2027, đã chạy compact với RTX A1000 6 GB, CUDA 12.8.1, cuDNN 9.8 và Whisper large-v3 turbo CTranslate2 ở revision `0a363e9161cbc7ed1431c9597a8ceaf0c4f78fcf` của dropbox-dash/faster-whisper-large-v3-turbo. Adapter DHCB b4367b47 đọc và nghe lại bốn mẫu WAV. Adapter OpenAITTS của X-Studio 9dae05d tạo MP3 cho narrator_vi, narrator_en và teacher_en. Đây là thử nghiệm bằng câu tự tạo, chưa đo trên dữ liệu học viên.

Ngày 01/01/2027, kiểm tra lại dịch vụ compact đang chạy bằng lệnh smoke ở trên. Tiếng Việt đạt 0 lỗi trên 12 từ và tiếng Anh đạt 0 lỗi trên 11 từ. Tên tệp xspeech-cpu trong lệnh chỉ cho biết chương trình gửi yêu cầu. Dịch vụ systemd chạy tiến trình `xspeech-cuda` khi kiểm tra. Bộ thử test-local.sh mô phỏng cả trường hợp CUDA thoát lỗi và chuyển về CPU.
