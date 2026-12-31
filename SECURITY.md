# Bảo mật và vận hành nội bộ

- Báo lỗi bảo mật qua GitHub Security Advisories riêng của repo hoặc kênh riêng của người bảo trì. Gửi phiên bản, cách tái hiện tối thiểu và mức ảnh hưởng. Không kèm khóa, ghi âm thật hay nội dung riêng tư. Mục tiêu xác nhận trong 72 giờ.
- Chỉ mở loopback hoặc mạng tin cậy. Khi qua máy khác dùng TLS và giới hạn truy cập ở gateway. Dịch vụ dùng khóa chung, cần hạn mức theo ứng dụng, người dùng và giới hạn tài nguyên trước khi mở rộng truy cập. Không cấp khóa cho trình duyệt.
- Tắt access log khi vận hành. Tệp multipart có thể được hệ thống ghi tạm khi lớn. Compose dùng tmpfs, không lưu bản ghi lâu dài trong ứng dụng. Thư viện native có thể in cảnh báo âm vị hoặc nội dung gặp lỗi ra stderr. Hạn chế quyền xem, thời gian giữ và lọc trước khi xuất log. Không đưa bản ghi nhạy cảm vào hệ thống khi chưa kiểm chứng chính sách này.
- Khi cài đặt, chỉ dùng gói có nguồn và băm đã kiểm tra. Không cho người gọi chọn URL, đường dẫn hoặc trọng số tùy ý. Thư mục đã cài và model CT2 là đầu vào tin cậy của quản trị viên. Không đưa model lạ vào tiến trình.
- Khi gặp lỗi khởi động, kiểm tra khóa, quyền đọc, dung lượng, FFmpeg và phiên bản model. Provision lại vào thư mục mới nếu nghi tệp hỏng. Đo /readyz, độ trễ, RAM, lỗi 429 và 5xx theo tuyến, không ghi nội dung.
- Nếu rò khóa, chặn truy cập ở gateway, thay khóa cả hai đầu và khởi động lại. Nếu lỗi sau nâng cấp, khôi phục cặp image và thư mục model đã kiểm chứng trước đó. Tắt lựa chọn CT2, Zipformer và VieNeu theo nhu cầu. Không cần khôi phục database.
