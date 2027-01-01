# Đối chiếu hai lần nhận dạng tiếng Anh

Công cụ kiểm tra phần điểm nhận dạng trong [kế hoạch 15.000 mẫu](../../docs/autopilot/STT-QUALITY.md). Chạy cục bộ bằng Python 3 với bộ CSV riêng, không cần kết nối mạng. Mã nguồn không kèm bản ghi, nhãn hay kết quả.

```sh
python3 examples/stt-quality/test_compare.py
python3 examples/stt-quality/compare.py manifest.csv results.csv candidate.csv
```

- Dùng nguyên tệp results.csv của b524ddd trong X-Speech-15000.zip làm mốc. Công cụ kiểm tra SHA-256 của cả kết quả gốc và danh mục. Mỗi ứng viên dùng một thư mục mới, ghi commit, cấu hình và nhật ký lỗi HTTP riêng. Không nối kết quả của hai bản khác nhau.
- Dùng nguyên tệp manifest từ bộ 15.000 mẫu. Mã băm cố định giữ đúng nguồn, thứ tự và ranh giới giữa các nhóm. Không lưu lại tệp bằng bảng tính trước khi chạy.
- Cả hai bảng kết quả đều cần các cột `id`, `kind`, `reference`, `heard`. Mỗi mã xuất hiện đúng một lần. Chỉ dùng chuỗi rỗng cho bản chép rỗng hợp lệ. Nếu có lỗi HTTP, dừng lượt đo và xử lý lỗi trước. Đối chiếu kết quả của cùng MP3, không truyền nhãn cho mô hình.
- Công cụ tính lại số từ sai từ văn bản theo khoảng cách chỉnh sửa. Tách từ sau chuẩn hóa NFC và chuyển chữ thường. Bỏ dấu câu, giữ dấu chữ cái. Báo cáo số khớp, rỗng, lỗi từ, mẫu đúng bị mất và mẫu mới đúng. Chia số lỗi cho số từ tham chiếu để tính WER.
- Mã thoát 0 khi đạt các ngưỡng điểm, 1 khi chưa đạt, 2 khi đầu vào không hợp lệ. Chạy cùng một bản gốc hai lần có thể trả 1 vì bản gốc chưa đạt mục tiêu. Không dùng kết quả này để tự triển khai. Kiểm tra riêng âm thanh không lời, hiệu năng, quyền dữ liệu, giọng người học thật và điều kiện vận hành.

## Lượt đo 01/01/2027

Mốc b524ddd trên 15.000 mẫu tổng hợp có 8.951 mẫu đúng, 676 rỗng và 8.542 lỗi trên 35.244 từ (WER 24,24%). Giữ lại điểm 10.000 mẫu đã chấm với cùng mã nguồn, chấm thêm 3.849 mục từ và 1.151 câu truyện. WER trên riêng 10.000 mẫu là 29,17%.

Thử ngoại tuyến trên 12.859 đoạn tối đa 2 giây với độ rộng tìm kiếm 12 thay cho 4. Khi có tín hiệu giọng nói rõ và đầu ra có chữ nằm ngoài từ điển, ưu tiên phương án có trong danh sách 12.146 mục DHCB nếu chênh tối đa 4 điểm log với phương án có chữ tốt nhất. Các đoạn dài giữ nguyên. Dùng 400 mục từ đầu để chọn cấu hình.

| Nhóm | Đúng gốc | Đúng thử | Rỗng gốc | Rỗng thử | WER gốc | WER thử |
|---|---:|---:|---:|---:|---:|---:|
| 10.000 mẫu gốc | 6.189 | 7.010 | 461 | 181 | 29,17% | 22,88% |
| 3.849 mục từ bổ sung | 2.295 | 2.682 | 215 | 85 | 51,45% | 38,10% |
| 1.151 câu truyện | 467 | 468 | 0 | 0 | 10,58% | 10,56% |

**Chưa triển khai ứng viên.** Có thêm 1.234 mẫu đúng và mất 25 mẫu đúng. Trong 148 mục từ ngoài danh sách, số lần trả nhầm một từ trong danh sách tăng từ 5 lên 12. Phép đo này cảnh báo rủi ro thiên lệch từ điển. Cần đánh giá riêng ca đọc sai từ đích và đo p95 trên ARM64 trước khi cân nhắc áp dụng.
