# Mã nguồn bên thứ ba

Giữ mã nguồn của bản ghim. Khi nâng phiên bản, chép lại từ dự án gốc và đối chiếu các thay đổi manifest ghi dưới đây.

| Thư mục | Nguồn | Bản ghim | Giấy phép |
|---|---|---|---|
| `sherpa-onnx-sys` | [crates.io](https://crates.io/crates/sherpa-onnx-sys/1.13.8), SHA-256 `14bbeabb73f73f1c1f4a278af0ee9ae90a19f9727482027047fb9422fa14f8fe` | 1.13.8 | Apache-2.0 |
| `tinyasr` | [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr) | commit `c2e03f26442ab2e4b9e14c3919a85eede2f86d84` | Apache-2.0 |
| `donglaotts` | [donglaotts-rs 0.4.0 trên PyPI](https://pypi.org/project/donglaotts-rs/0.4.0/), sdist SHA-256 `5d2dba3a0107ca11530642e0e13ef0307241de722bd39b954cd1f4d2e0436575` | 0.4.0 | MIT |
| `sea-g2p` | [pnnbao97/sea-g2p](https://github.com/pnnbao97/sea-g2p) | tag `v0.10.0`, commit `dae5ca83ea45f356c43bdb70a1bcd42e8729ff16` | Apache-2.0 |

Thay đổi manifest ở `donglaotts/Cargo.toml`: bỏ thành viên `python` và trỏ `sea-g2p-rs` về thư mục bên cạnh.

- **Không lấy `tinyasr` từ crates.io.** Bản 0.1.0 ở đó phát hành ngày 16/12/2026 theo GPL-3.0-or-later. Tác giả đổi sang Apache-2.0 ngày 29/12/2026 và chưa phát hành lại (kiểm ngày 31/12/2026).
- Chép vào repo thay vì dùng phụ thuộc Git vì repo TinyASR chứa trọng số của mọi ngôn ngữ (1,4 GB), còn sea-g2p kèm từ điển 63 MB.

## Sherpa-ONNX

Ngày 01/01/2027, giữ nguyên `src/`, `build.rs` và `LICENSE` của gói trên. Dùng `Cargo.toml.orig` làm manifest, chỉ thay phụ thuộc build `zip = "2"` bằng ZIP 9 với tính năng deflate giống ứng dụng. Không dùng Cargo.lock của thư viện. Trên Linux, gói tĩnh là tar.bz2, chỉ nhánh iOS mới đọc ZIP. X-Speech hỗ trợ Linux x64 và ARM64.

Giữ nguyên API và thư viện tĩnh 1.13.8 vì giọng Việt VITS cần phần chuyển văn bản thành âm vị của bản này. Xem [phép thử mô hình](../docs/research/models.md). Khi bản chính thức hỗ trợ giọng này và không cần ZIP 2, bỏ mục `patch.crates-io`, cập nhật hai gói Sherpa cùng phiên bản, kiểm lại mã băm cả hai kiến trúc và chạy lại bộ trọng số thật.

## TinyASR

Bản vá X-Speech ngày 01/01/2027 (D-027) thêm tùy chọn `Transcription::prefer_short_speech` trong `src/file.rs` và xét giả thuyết có token trong `src/model.rs` khi đường rỗng thắng. Mặc định tắt, không áp dụng cho luồng trực tiếp. Khi nâng bản ghim, kiểm lại ca từ ngắn và tín hiệu không lời trong `tests/weights.rs` trước khi bỏ hoặc chuyển bản vá.

D-029 bổ sung `capture_short_paths` và `take_short_paths` cho công cụ ngoại tuyến. Chỉ thu ứng viên cuối của đoạn đủ điều kiện D-027 khi công cụ yêu cầu. Máy chủ không bật thu, không ghi văn bản ra nhật ký. Khi nâng phiên bản, so sánh đầu ra có và không thu trên cùng âm thanh.

D-037 ngày 02/01/2027 thêm `Models::offline_frames` trong `src/lib.rs` để ví dụ
`stt_candidates --acoustic` đọc đầu ra bộ mã hóa cố định bằng `encode_audio`.
Không thay phép tính hay trọng số. Khi nâng bản ghim kiểm lại số khung,
thứ tự kênh và chạy lại thử nghiệm trước khi dùng đặc trưng đã lưu.
