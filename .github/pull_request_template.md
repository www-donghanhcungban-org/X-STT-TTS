<!--
Checklist này hiện trên MỌI Pull Request → biến "cổng chất lượng" thành thứ
buộc phải nhìn thấy trước khi merge. Tích đầy đủ trước khi yêu cầu review.
Nội dung bám theo Definition of Done (KHUNG-1) + cổng commit/merge (KHUNG-2).
-->

## Mô tả

<!-- Thay đổi gì? TẠI SAO cần thay đổi? Liên kết tới issue/task nếu có. -->

## Loại thay đổi

- [ ] `feat` — tính năng mới
- [ ] `fix` — sửa lỗi
- [ ] `refactor` — cải tổ, không đổi hành vi
- [ ] `docs` / `test` / `chore` / `style` / `perf`
- [ ] ⚠️ Breaking change (mô tả ảnh hưởng & cách di trú bên dưới)

## Cổng chất lượng (Definition of Done)

- [ ] Đối chiếu tiêu chí trong PROJECT.md và ghi kết quả của `scripts/dev-task.sh gate`.
- [ ] Nếu đổi mô hình, đính kèm bản quyền trọng số, cấu hình máy, RTF, WER và kết quả nghe thử.
- [ ] Phụ thuộc mới: tên · giấy phép · lý do · thay thế đã xét (không có thì ghi "không").
- [ ] Nếu đổi API, kiểm tra hợp đồng X-Studio và DHCB, bao gồm cả lỗi và giới hạn tải.
- [ ] Nếu sửa giao diện Xgold, kiểm tra Lighthouse, axe, desktop, mobile và cả hai theme.
- [ ] Không còn **bí mật** hay **code rác** (console.log debug, code chết)
- [ ] Đã **tự review diff** một lượt (đúng mục tiêu, không sửa nhầm)

## Bảo mật & dữ liệu

- [ ] Mọi đầu vào (người dùng/API) được **validate lúc chạy**
- [ ] Logic nhạy cảm (kiểm tra quyền, tính toán quan trọng) ở **phía server**
- [ ] Đã rà **lỗi logic**: ca biên/rỗng, `null` vs 0, async race/idempotency, thời gian UTC, tiền không dùng float (xem Nhóm 2 mục 6)
- [ ] Nếu đổi schema: có **migration có phiên bản** và **đường rollback**; RLS đã test

## Ảnh hưởng & rủi ro

<!-- Phần hệ thống nào bị ảnh hưởng? Có phá vỡ tính năng khác không?
     Đã smoke test luồng chính trên Preview chưa? Góp ý cải tiến (nếu có). -->
