# Kế hoạch nâng chất lượng nhận dạng tiếng Anh cho DHCB

Ngày lập 01/01/2027 · Mốc so sánh b524ddd · X-Speech compact, TinyASR EN · VPS ARM64 4 CPU, 24 GB RAM. Giữ giới hạn dịch vụ hiện hành 2 CPU và 3 GB RAM khi đo.

## Bản đánh giá 15.000 mẫu

Giữ nguyên 10.000 cặp đầu theo thứ tự, mã băm và văn bản. Bổ sung 3.849 MP3 mục từ có sẵn và 1.151 câu từ thư viện truyện DHCB, đọc bằng Flite SLT cục bộ. Không trộn 1.151 câu tạo mới vào thống kê MP3 có sẵn. Tổng cộng có 12.291 mục từ và 2.709 câu. Các mẫu đều là tiếng Anh tổng hợp.

Báo cáo riêng bộ cũ, hai nhóm bổ sung và tổng 15.000 mẫu. Không lấy WER của 15.000 mẫu so trực tiếp với WER của 10.000 mẫu để kết luận có tiến bộ. Kiểm tra trùng SHA-256 và văn bản chuẩn hóa, đối chiếu mã nguồn học liệu, lưu nhãn và kết quả ngoài Git. Không dùng 5.000 mẫu bổ sung để chỉnh ngưỡng.

## Ưu tiên theo dữ liệu gốc 10.000 mẫu

Nguồn đối chiếu gồm results-fixed.csv, summary-fixed.csv và empty-reasons.csv trong bộ X-Speech-10000. Giữ nguyên phép tính WER và tỷ lệ khớp hoàn toàn.

| Nhóm | Tổng | Đúng | Có chữ nhưng sai | Rỗng | WER |
|---|---:|---:|---:|---:|---:|
| Mục từ, gồm cả cụm từ | 8.442 | 5.012 | 2.970 | 460 | 51,27% |
| Câu | 1.558 | 1.177 | 380 | 1 | 6,87% |
| Chung | 10.000 | 6.189 | 3.350 | 461 | 29,17% |

Mục từ chiếm 3.430/3.811 mẫu chưa đúng. Riêng C2 có 936 mục chưa đúng, tỷ lệ khớp chỉ 42,72%. Có 102 mục từ sai nhưng giống nhau nếu chỉ giữ chữ a–z và số sau khi chuyển chữ thường. Nghe kiểm tra nhóm này để phân biệt cách viết và lỗi tách từ. Không tự động cộng điểm. Trong 461 mẫu rỗng có 425 mẫu chênh điểm quá lớn, 35 mẫu thiếu bằng chứng giọng nói và một câu vượt hai giây.

## Lịch dự kiến và sản phẩm bàn giao

Mỗi thay đổi mã có PR riêng. Thời lượng là ngày công ước tính, chưa gồm chờ phê duyệt hoặc thu giọng thật. Các ngưỡng dưới đây là đề xuất để chọn phương án, chưa phải kết quả.

| Thứ tự | Công việc | Bằng chứng cần có |
|---|---|---|
| 1 · Ngày 1–2 | Khóa bộ đo và phân loại lỗi. Tách mẫu theo họ từ, cân bằng cấp độ và độ dài. Đưa 400 mẫu từng dùng chỉnh ngưỡng vào nhóm phát triển. Chốt danh sách trước thử nghiệm. | Mã băm từng tệp, bảng phân nhóm đủ 10.000 mẫu, tái lập điểm gốc. Chạy trong môi trường riêng. Giữ bộ 10.000 làm kiểm thử hồi quy vì đã xem kết quả. |
| 2 · Ngày 3–5 | Thử từng thay đổi ở bộ giải mã, gồm độ rộng tìm kiếm, khoảng cách điểm và cách xử lý âm cuối. Đo riêng C2, từ ngắn, cụm từ, tiếng ồn và im lặng. | So sánh từng thay đổi với bản gốc trên cùng MP3, liệt kê cả mẫu sửa được và mẫu đúng bị hỏng. Giữ phương án tốt nhất đạt ngưỡng an toàn. |
| 3 · Ngày 6–7 | Thử ưu tiên từ vựng theo bài học từ danh sách có trước khi nhận âm thanh. So sánh chế độ không gợi ý và có gợi ý trên cùng mẫu. | Báo cáo hai chế độ riêng. Thử từ ngoài danh sách, từ gần âm, đọc sai từ đích và im lặng. Loại phương án làm tăng tỷ lệ chấp nhận nhầm từ đích. Không truyền đáp án đơn lẻ hay chọn danh sách theo nhãn thật. |
| 4 · Ngày 8–9 | Nếu còn thiếu mục tiêu, thử mô hình thứ hai tự host cho ca thiếu tự tin. Kiểm tra giấy phép, khả năng chạy ARM64 và bộ nhớ trước. | So sánh TinyASR, mô hình thứ hai và phối hợp. Ghi tỷ lệ gọi lần hai, p50/p95, RAM đỉnh, lỗi và quá giờ ở tải 1 và 4 yêu cầu đồng thời. Loại nếu vượt ngân sách. |
| 5 · Ngày 10 | Chốt ứng viên, chạy toàn bộ bộ đo, kiểm thử tiếng Việt, hợp đồng DHCB và X-Studio, TTS, xác thực và phương án quay lui. | Báo cáo trước/sau, kiểm thử trọng số thật, Gate và CI đạt. Chạy thử ở cổng nội bộ riêng. Nếu không đạt thì giữ b524ddd và ghi rõ điểm nghẽn. |

## Điều kiện chọn bản thử

Đo đủ 15.000 mẫu trên cùng phiên bản máy chủ. Các ngưỡng tuyệt đối bên dưới áp dụng cho bộ gốc 10.000 mẫu. Trên từng nhóm bổ sung, yêu cầu WER và tỷ lệ rỗng không tăng, tỷ lệ khớp hoàn toàn không giảm so với b524ddd.

- Mốc đầu đề xuất đạt ít nhất 65% mục từ đúng hoàn toàn, WER chung không quá 26%, rỗng không quá 4%. Với bộ gốc 10.000 mẫu cần thêm ít nhất 476 mục từ đúng ròng. Mục tiêu dài hạn là 90% mục từ và 90% câu đúng, WER dưới 10%, rỗng dưới 1%.
- Giữ ít nhất 1.177 câu đúng và không vượt 589 lỗi từ trên nhóm câu. Không sinh chữ ở 20 tín hiệu đối chứng hiện có. Mở rộng bộ đối chứng với tiếng nền và ca đọc nhầm. Không loại mẫu khó hoặc lỗi HTTP khỏi báo cáo.
- Trên cùng VPS, cùng giới hạn và tải, p95 không tăng quá 20% so với phép đo lại b524ddd. Không vượt 3 GB, không có lỗi hết bộ nhớ. Tách thời gian chờ khỏi thời gian nhận dạng. Không chạy tải lớn trên dịch vụ đang phục vụ người dùng.
- Dừng thử nghiệm nếu suy giảm chất lượng hoặc ảnh hưởng dịch vụ. Giữ ảnh container và cấu hình cũ, kiểm tra phục hồi bằng readyz, xác thực, nhận dạng và tổng hợp. Không thay cờ production trong giai đoạn lập kế hoạch.

## Nhánh riêng cho giọng học viên và chấm phát âm

Bắt đầu chuẩn bị tiêu chí ngay từ ngày 1. Chỉ sử dụng bản ghi có quyền và mục đích được duyệt. Xác định cách lưu, hạn xóa và quyền truy cập trước khi thu. Không đưa giọng người thật vào Git hay gửi dịch vụ ngoài. Tách người nói giữa tập phát triển và tập nghiệm thu. Đề xuất thí điểm 30 người, mỗi người 10 mục từ và 10 câu, báo cáo riêng theo người nói và trình độ. Nếu chưa có dữ liệu phù hợp, giữ cơ chế nhận dạng học viên hiện tại.

Sau khi có dữ liệu, hai người chấm độc lập gán nhãn phát âm, âm cuối và trọng âm rồi đối chiếu bất đồng. Thử căn chỉnh âm vị, đo tỷ lệ chấp nhận sai và từ chối sai so với người chấm. Chốt ngưỡng với phụ trách chuyên môn trước khi mở tập nghiệm thu. Không suy điểm phát âm từ độ khớp văn bản. Chỉ đề xuất chuyển lưu lượng sau khi đo giọng thật, thử quay lui và có phê duyệt triển khai riêng.

## D-032 · Huấn luyện bộ chọn ngoại tuyến, 02/01/2027

[Seigel và cộng sự](https://www.isca-archive.org/interspeech_2011/seigel11_interspeech.pdf)
nghiên cứu đặc trưng để ước lượng độ tin cậy của từ.
[Lin và cộng sự](https://arxiv.org/abs/2505.23077) nghiên cứu khi nào kích hoạt từ vựng theo ngữ cảnh.
X-Speech thử hồi quy logistic nhỏ trên danh sách giả thuyết có sẵn, không thay TinyASR.

1. Tạo 2.000 từ CMUdict riêng bằng Flite. Loại mọi từ xuất hiện trong nhãn bộ chính và đối chứng.
   Chia luân phiên hai giọng, thêm một nửa số từ vào từ điển mô phỏng trước giải mã.
2. Học từ chênh điểm log, đồng thuận bộ giải mã, khoảng cách ký tự và trạng thái từ điển.
   Khóa quy tắc trước khi đo. Không dùng nhãn, mã mẫu hoặc loại mẫu khi chọn.
3. Đo lại mốc 15.000 và từng nhóm đối chứng. Giữ nguyên các ngưỡng ở trên.
   Nếu tăng nhầm vào bài hoặc trượt điểm, loại ứng viên. Chỉ khi qua mới đo tín hiệu
   không lời, hiệu năng ARM64 và thực hiện bước 5. Không dùng điểm cho chấm phát âm.

## D-033 · Từ ngắn và đầu ra rỗng, 02/01/2027

- Bổ sung 600 từ 3–4 chữ và 400 cụm hai từ bằng Flite RMS và AWB.
  Loại các từ thuộc D-032 và toàn bộ nhãn đánh giá. Dành 1/5 mỗi nhóm
  làm tập phát triển. Cả hai giọng đều xuất hiện trong hai phần.
- Học so sánh cặp từ 2.000 mẫu D-032 và 800 mẫu mới. Nếu danh sách không
  có nhãn đúng, ưu tiên giữ nguyên. Chọn biên thắng trên 200 mẫu phát triển,
  tối đa hóa số sửa đúng trừ hai lần số đúng bị mất và năm lần số nhầm mới
  vào danh sách. Hòa thì lấy biên lớn hơn. Khóa trước khi đo hồi quy.
- Áp dụng nguyên ngưỡng D-032, kiểm thêm số phục hồi đúng từ rỗng.
  Không thay máy chủ nếu bất kỳ ngưỡng nào trượt.

## D-034 · Thử xếp hạng có điều kiện

Tách ca thiếu nhãn đúng khỏi việc học thứ tự. Đối với bản gốc rỗng,
không coi đường rỗng là đối thủ của từ có chữ. Dùng từ điển và biên thắng
để quyết định từ chối, vẫn tính đủ mọi mẫu khi chọn biên và nghiệm thu.
Thử hai chính sách cố định. Một chính sách cho phép chọn mục từ trong bài,
một chính sách chặn mọi chuyển đổi từ ngoài vào trong bài. Báo cáo cả hai
kể cả khi trượt. Dùng cùng tập phát triển đã xem, không tuyên bố độc lập.

## D-035 · Lọc đề xuất đưa từ ngoài vào bài, 02/01/2027

Dùng phát âm chính CMUdict, bỏ dấu trọng âm và tạo 800 cặp khác đúng một
âm vị cùng vị trí. Loại từ thuộc nhãn đo, tập học cũ và danh sách bài.
Mỗi cặp có một từ trong bài giả lập và một từ ngoài bài, cùng giọng Flite.
Chia theo cặp trước khi giải mã, 500 học, 150 chọn ngưỡng, 150 kiểm tra.
Giữ nguyên bộ chọn conditional D-034. Chỉ học quyết định chấp nhận khi
bản gốc ở ngoài danh sách và đề xuất ở trong danh sách.

Học hồi quy logistic trên đặc trưng điểm giải mã, đồng thuận và khoảng cách
âm vị. Chọn ngưỡng từ 0 đến 1, bước 0,05, tối đa số sửa đúng trừ hai lần
số mất đúng, không cho tăng nhầm vào bài trên phần chọn ngưỡng. Hòa lấy
ngưỡng chặt hơn. Kiểm riêng phần cuối, không dùng để chọn ngưỡng.
Đo đủ các nhóm cũ, giữ nguyên cổng, loại thêm nếu tăng nhầm trên phần cuối.

## D-036 · Đối chiếu hai bộ chọn

Kiểm tra thêm phương án đồng thuận sau khi D-035 chặn toàn bộ đề xuất.
Giữ D-032 trừ khi nó chuyển vào bài mà conditional không đồng ý, khi đó
giữ bản gốc. Không đổi ngưỡng. Đo cả D-032 trên các cặp gần âm để biết
phần thay đổi do yêu cầu đồng thuận. Đã xem kết quả D-035 nên tập này
là hồi quy khi so D-036. Hai bộ chọn dùng chung một phần dữ liệu học.

## D-037 · Học lớp âm vị trên bộ mã hóa cố định

- Đóng băng TinyASR. Tính trung bình đầu ra bộ mã hóa theo bốn khoảng
  liên tiếp. Học hồi quy ridge dự đoán âm vị đầu, cuối và các âm có mặt
  theo CMUdict từ 2.000 đoạn train của D-032. Không căn chỉnh âm vị.
- Khai thác mẫu khó từ 800 đoạn short và 1.000 đoạn near dành cho học.
  Với mỗi đoạn, lấy nhãn đúng và phương án sai trong từ điển có điểm
  giải mã cao nhất. Huấn luyện logistic phân biệt hai loại dựa vào độ
  khớp âm học. Không dùng nhãn hoặc loại mẫu khi ra quyết định.
- Chọn ngưỡng trên 200 đoạn short và 300 đoạn near phát triển. Chỉ lọc
  thay đổi từ ngoài vào bài của conditional, tối đa số sửa đúng trừ hai lần
  số đúng mất, không cho tăng nhầm vào bài. Hòa chọn ngưỡng cao hơn.
- Kiểm lại 300 đoạn near cuối, ba nhóm cũ, 20 tín hiệu không lời và toàn bộ
  15.000 mẫu. Không điều chỉnh theo kết quả hồi quy và không đổi cổng.
  Các giọng tổng hợp từng dùng ở vòng trước, chưa đánh giá người học.

## D-038 · Kết hợp với D-032

Sau D-037, thử giữ thay đổi của D-032. Khi D-032 giữ nguyên, chỉ bổ sung
đề xuất chuyển vào bài có xác nhận âm học vượt ngưỡng D-037. Không đổi
ngưỡng. Báo cáo hồi quy, không coi tập đã xem là kiểm tra độc lập.
