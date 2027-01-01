# GO/NO-GO — X-Speech v0.2.0 · 01/01/2027

## 1. Phạm vi

Bản cài cá nhân trên Linux, chỉ nghe loopback. Chưa cho phép phát hành công khai hoặc đưa dữ liệu học viên vào dịch vụ. Phiên bản lấy từ Cargo.toml. Các tag trước thuộc Xgold.

## 2. Bằng chứng

| Kiểm tra | Kết quả | Bằng chứng |
|---|---|---|
| Mô hình thật | PASS · real-path | 9/9 ca trong tests/weights.rs với weights,accelerated trên CPU |
| Nói và nghe | PASS · real-path | systemd, compact, RTX A1000, hai câu mẫu Việt và Anh với 0 lỗi từ trong lượt smoke |
| Tương thích ứng dụng | PASS · real-path | [Adapter DHCB và X-Studio](docs/ops/local-server.md), dữ liệu tự tạo, CPU và GPU |
| Dự phòng | PASS · real-path | CTranslate2 không tải được trong một lượt khởi động, dịch vụ tự chạy CPU, cả hai adapter hoạt động. Lượt sau dùng được GPU |
| Kiểm thử PR | PASS · PR #72 tại 0896ddf | [weights](https://github.com/www-donghanhcungban-org/X-Speech/actions/runs/53090465879/job/164400569047) và commits đều đạt. Bản clone đã bật .husky và qua scripts/test-ci-checks.sh |
| Blueprint | FAIL · BLOCKER | `python3 .xtemplates/scripts/xt.py blueprint-status BLUEPRINT.md --strict` còn 4 MUST trên nhánh PR #72 |
| Môi trường đích | Chưa đo | Cần đo VPS ARM64, xác nhận chất lượng theo dữ liệu được phép và kiểm quyền từng bộ giọng trước khi đưa vào sử dụng |

## 3. Việc chặn phát hành

- BASE-DEP-003 cần xác nhận chính sách hỗ trợ của Rust và tiêu chí 90 ngày.
- BASE-GATE-009 và PRF-API-001 cần kiểm soát người duyệt khi đổi cổng và bắt buộc kiểm hợp đồng API trên main.
- BASE-REPO-006 cần tag có chú thích khớp phiên bản và duyệt phát hành.

## 4. Kết luận

NO-GO cho phát hành công khai. Chạy lại kiểm tra phát hành trên commit ứng viên sau khi xử lý các mục trên.

## 5. Ký

Chưa có chữ ký phát hành.
