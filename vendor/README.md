# Mã nguồn bên thứ ba

Chép nguyên từ các bản đã ghim, chỉ giữ phần cần để build. Không sửa tại đây. Muốn đổi, sửa ở dự án gốc rồi chép lại.

| Thư mục | Nguồn | Bản ghim | Giấy phép |
|---|---|---|---|
| `tinyasr` | [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr) | commit `c2e03f26442ab2e4b9e14c3919a85eede2f86d84` | Apache-2.0 |
| `donglaotts` | [donglaotts-rs 0.4.0 trên PyPI](https://pypi.org/project/donglaotts-rs/0.4.0/), sdist SHA-256 `5d2dba3a0107ca11530642e0e13ef0307241de722bd39b954cd1f4d2e0436575` | 0.4.0 | MIT |
| `sea-g2p` | [pnnbao97/sea-g2p](https://github.com/pnnbao97/sea-g2p) | tag `v0.10.0`, commit `dae5ca83ea45f356c43bdb70a1bcd42e8729ff16` | Apache-2.0 |

Khác bản gốc duy nhất ở `donglaotts/Cargo.toml`: bỏ thành viên `python` và trỏ `sea-g2p-rs` về thư mục bên cạnh.

- **Không lấy `tinyasr` từ crates.io.** Bản 0.1.0 ở đó phát hành ngày 16/12/2026 theo GPL-3.0-or-later. Tác giả đổi sang Apache-2.0 ngày 29/12/2026 và chưa phát hành lại (kiểm ngày 31/12/2026).
- Chép vào repo thay vì dùng phụ thuộc Git vì repo TinyASR chứa trọng số của mọi ngôn ngữ (1,4 GB), còn sea-g2p kèm từ điển 63 MB.
