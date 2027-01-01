# AUDIT-STATUS — X-Speech

> Cập nhật ngày 01/01/2027 theo review PR.

## Nhóm

| # | Mã | Nhóm | Trạng thái | SHA | Ngày | Ghi chú |
|---|---|---|---|---|---|---|
| 1 | ARCH | Kiến trúc & ranh giới | chưa quét | | | |
| 2 | SEC | Bảo mật | chưa quét | | | |
| 3 | CODE | Chất lượng mã | chưa quét | | | |
| 4 | TEST | Kiểm thử | chưa quét | | | |
| 5 | PERF | Hiệu năng | chưa quét | | | |
| 6 | A11Y | A11y & UX | chưa quét | | | |
| 7 | DEP | Phụ thuộc | chưa quét | | | |
| 8 | CI | CI/CD | chưa quét | | | |
| 9 | DOC | Tài liệu | chưa quét | | | |
| 10 | DATA | Dữ liệu | chưa quét | | | |
| 11 | CFG | Cấu hình & bí mật | chưa quét | | | |
| 12 | XFEAT | Thống nhất chéo tính năng | chưa quét | | | |
| 13 | HAR | Harness & quy trình agent | chưa quét | | | |

## Phát hiện

| ID | Mức | Trạng thái | Tóm tắt | Bằng chứng | Gate | Ghi chú |
|---|---|---|---|---|---|---|
| AUD-HAR-001 | 🔴 | đã sửa | Thiếu chủ mã ở cấu hình hook và cổng Xgold | đo được: cdbab75 chỉ bảo vệ settings.json và supabase trong các vùng này | `cargo test --test repository gate_changes_need_a_current_owner_review` | PR #71, nợ-review: #71 |
| AUD-HAR-002 | 🔴 | đã sửa | Duyệt cũ còn hiệu lực khi thay diff | đo được: cdbab75 để dismiss_stale_reviews_on_push là false | `cargo test --test repository gate_changes_need_a_current_owner_review` | PR #71, nợ-review: #71 |
| AUD-HAR-003 | 🔴 | đã sửa | Biến CT2 ngăn tải đủ mô hình | đo được: compact từ chối SPEECH_CT2_DIR ở 23cd020 | `cargo test --test ci_weights` | PR #72, nợ-review: #72 |
| AUD-HAR-004 | 🟠 | mở | Kiểm tiêu đề và phụ thuộc mới của bot | đo được: tiêu đề Bump thiếu tiền tố bị từ chối tại 23cd020 | `bash scripts/test-ci-checks.sh` | nợ-review: #72, đã thêm tiền tố và hướng dẫn trong CONTRIBUTING.md, chờ xác nhận |
