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
| Blueprint | PASS | `python3 .xtemplates/scripts/xt.py blueprint-status BLUEPRINT.md --strict` đạt 68 MUST, miễn 6, còn 0 mục mở |
| Môi trường đích | PASS · mẫu tự tạo | [VPS ARM64 và adapter DHCB](docs/research/models.md), 0/23 lỗi từ qua smoke. Chưa đo trên dữ liệu học viên. |
| Phiên bản | PASS · cục bộ | Tag có chú thích v0.2.0 trỏ tới 3524b95, khớp Cargo.toml. Đối chiếu lại tag trước khi công bố. |

## 3. Điều kiện phát hành

- Chủ dự án duyệt ngoại lệ riêng cho Rust tại [D-026](docs/autopilot/DECISIONS.md). Ngày 01/01/2027, bản ghim của tag và stable cùng là 1.101.0. Kiểm toán 264 gói và kiểm giấy phép đều đạt.
- Chạy [kiểm tra trước phát hành](docs/ops/RUNBOOK.md) mỗi lần công bố. Dừng nếu không xác minh được stable, sai bản vá hoặc kiểm toán thất bại.
- Đã thử start, restart, rollback và xác thực trên loopback. Khi kiểm tra sau triển khai thất bại, dừng dịch vụ mới và thu hồi cấu hình khởi động, giữ nguyên ứng dụng cũ.

## 4. Kết luận

GO cho mã nguồn v0.2.0 và dịch vụ compact nội bộ qua loopback trên VPS ARM64. Trọng số tải riêng. Kết quả mẫu tổng hợp không xác nhận độ chính xác trên giọng học viên. Việc chuyển lưu lượng của từng ứng dụng theo điều kiện nghiệm thu của ứng dụng đó.

## 5. Phê duyệt

Chủ dự án yêu cầu phát hành, triển khai production và duyệt điều kiện Rust riêng ngày 01/01/2027.
