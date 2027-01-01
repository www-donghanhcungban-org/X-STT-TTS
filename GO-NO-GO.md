# GO/NO-GO — X-Speech v0.2.0 · 01/01/2027

## 1. Phạm vi

Ứng viên 3524b95 dùng compact trên Linux, chỉ nghe loopback. Chưa đưa dữ liệu học viên vào dịch vụ. Phiên bản lấy từ Cargo.toml. Các tag trước thuộc Xgold.

## 2. Bằng chứng

| Kiểm tra | Kết quả | Bằng chứng |
|---|---|---|
| Mô hình thật | PASS · real-path | 9/9 ca trong tests/weights.rs với weights,accelerated trên CPU |
| Nói và nghe | PASS · real-path | systemd, compact, RTX A1000, hai câu mẫu Việt và Anh với 0 lỗi từ trong lượt smoke |
| Tương thích ứng dụng | PASS · real-path | [Adapter DHCB và X-Studio](docs/ops/local-server.md), dữ liệu tự tạo, CPU và GPU |
| Dự phòng | PASS · real-path | CTranslate2 không tải được trong một lượt khởi động, dịch vụ tự chạy CPU, cả hai adapter hoạt động. Lượt sau dùng được GPU |
| Kiểm thử PR | PASS · PR #72 tại 0896ddf | [weights](https://github.com/www-donghanhcungban-org/X-Speech/actions/runs/53090465879/job/164400569047) và commits đều đạt. Bản clone đã bật .husky và qua scripts/test-ci-checks.sh |
| Bảo vệ main | PASS | Ruleset 22365306 bắt buộc duyệt của chủ mã và 14 kiểm tra, gồm api-contract. T-006 đạt sau PR #72. |
| Blueprint | FAIL · BLOCKER | `python3 .xtemplates/scripts/xt.py blueprint-status BLUEPRINT.md --strict` còn 1 MUST |
| Môi trường đích | PASS · mẫu tự tạo | [VPS ARM64 và adapter DHCB](docs/research/models.md), 0/23 lỗi từ qua smoke. Chưa đo trên dữ liệu học viên. |
| Phiên bản | PASS · cục bộ | Tag có chú thích v0.2.0 trỏ tới 3524b95, khớp Cargo.toml. Chưa công bố tag. |

## 3. Việc chặn phát hành

- BASE-DEP-003 cần xác nhận chính sách hỗ trợ của Rust và tiêu chí 90 ngày.

## 4. Kết luận

NO-GO cho phát hành công khai. Chạy lại kiểm tra phát hành trên commit ứng viên sau khi xử lý các mục trên.

## 5. Ký

Chưa có chữ ký phát hành.
