# Phạm vi X-STT-TTS

Máy chủ nội bộ nhận âm thanh và trả chữ hoặc phụ đề, nhận chữ và trả âm thanh. Ưu tiên Việt–Anh, tự vận hành được trên CPU, có đường dùng trọng số cục bộ trên GPU. Không yêu cầu dịch vụ AI bên ngoài. Mốc này không chuyển lưu lượng người dùng thật.

## Nghiệm thu cho nhánh máy chủ

- X-Studio gửi JSON có giọng và tốc độ, nhận MP3 có thể giải mã lại. DHCB gửi WebM bằng multipart và nhận trường text. Thử bằng câu tự viết qua `python -m scripts.smoke`.
- Hai ngôn ngữ có giọng cục bộ. Audio im lặng được phép cho kết quả rỗng. STT dài được chia theo VAD và trả mốc trong thời lượng âm thanh.
- Không có khóa mặc định. Giới hạn thời gian tải, số byte, độ dài văn bản, thời lượng âm thanh, số tác vụ đồng thời. Lỗi không nhắc lại văn bản đầu vào.
- Có thể chạy container không nối mạng với trọng số chuẩn bị sẵn. Kiểm thử tự động không phụ thuộc tải trọng số.
- Quyết định đổi model dựa trên cùng tập kiểm thử có nhãn, đo độ trễ, nghe thử và xác nhận quyền sử dụng. Chưa tuyên bố đạt SLA production.

Ngoài phạm vi đợt này gồm đăng ký giọng, nhận dạng người nói, dịch lời nói, dịch vụ công cộng và sửa mã hai ứng dụng tiêu thụ.
