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

## D-028 · Xếp hạng lại có điều kiện, 01/01/2027

Tham khảo [Lin và cộng sự, Interspeech 2025](https://arxiv.org/abs/2505.23077) về điều kiện kích hoạt ưu tiên ngữ cảnh và [Goel và Byrne](https://www.sciencedirect.com/science/article/pii/S0885230800901384) về chọn giả thuyết theo rủi ro. Thử nghiệm này dùng quy tắc đơn giản trên các phương án có sẵn của TinyASR. Các ngưỡng là lựa chọn thực nghiệm của X-Speech. Chưa huấn luyện mô hình mới.

```sh
python3 test_rerank.py
python3 rerank.py results.csv beam12.jsonl dictionary.txt cmu.dict replay.csv
python3 compare.py manifest.csv results.csv replay.csv
```

Chép compare.py, rerank.py và test_rerank.py từ examples/stt-quality vào bản sao thư mục dữ liệu riêng rồi chạy tại đó. Mỗi dòng JSONL có `id`, `wide` (kết quả tìm kiếm độ rộng 12) và `alternatives` (tối đa 12 cặp gồm điểm log tự nhiên và văn bản, kể cả đường rỗng). Tệp này lấy từ phép đo có ghi lại giả thuyết cuối ngay trước khi chọn đường thắng của bộ giải mã. Máy chủ production không xuất các điểm này. Danh sách rỗng giữ nguyên bản chép, dùng cho đoạn trên 2 giây, nhiều lượt nói hoặc thiếu bằng chứng giọng nói theo D-027. Chỉ nạp tệp thử nội bộ tin cậy.

`dictionary.txt` có một mục từ DHCB mỗi dòng. Dùng [CMUdict tại 7479086](https://github.com/cmusphinx/cmudict/tree/74790861f652b15e4ac49015a90074ad62a27690) làm danh sách từ tiếng Anh bổ sung. Chỉ dùng chính tả của mục từ. Từ điển này không đánh giá chất lượng phát âm. Không lấy đáp án để chọn danh sách theo mẫu. Hàm chọn chỉ nhận đầu ra, giả thuyết và hai từ điển. Kết quả là văn bản chuẩn hóa để chấm, không gồm dấu câu hay mốc thời gian.

- Giữ bản gốc nếu khớp từ điển DHCB hoặc CMUdict, có chữ số hoặc ngắn hơn ba ký tự. Với đầu ra rỗng, chỉ giữ phương án có chữ của lượt tìm rộng khi nằm trong từ điển và chênh tối đa 4 điểm log so với đường thắng.
- Với bản gốc có chữ, so với đường có chữ tốt nhất. Chỉ cân nhắc mục từ dài ít nhất 75% bản gốc, chênh tối đa 4 điểm log. Nếu thay chữ đầu thì khoảng cách chỉnh sửa ký tự không được vượt một.
- Gộp các cách viết giống nhau sau chuẩn hóa bằng điểm cao nhất. Nếu hai ứng viên hợp lệ nhất cách nhau dưới 1 điểm log thì giữ bản gốc. Chênh lệch điểm log không phải xác suất đã hiệu chuẩn.

| Phương án trên 15.000 mẫu | Đúng | Rỗng | WER | Mất mẫu đúng | Nhầm vào danh sách trên 148 mẫu ngoài |
|---|---:|---:|---:|---:|---:|
| b524ddd | 8.951 | 676 | 24,24% | 0 | 5 |
| Giữ độ rộng 4 và xếp hạng lại có bảo vệ | 9.228 | 676 | 23,20% | 0 | 5 |
| Chỉ tăng độ rộng lên 12 cho đoạn ngắn | 9.064 | 266 | 24,20% | 66 | 4 |
| Ưu tiên từ điển như lượt thử đầu | 10.160 | 266 | 19,66% | 25 | 12 |
| Thử giới hạn chênh điểm ở 2 với từ CMUdict và cấm rút ngắn | 9.808 | 435 | 21,00% | 0 | 5 |
| Giữ nguyên mọi từ đã có trong CMUdict (bản cuối) | 9.720 | 435 | 21,28% | 0 | 5 |

Đã xem lỗi trên bộ 15.000 khi thiết kế điều kiện. Kết quả trên bộ này là kiểm thử hồi quy. So với b524ddd, 709 mẫu sai có chữ và 60 mẫu rỗng chuyển thành đúng. Trong 241 mẫu từ rỗng thành có chữ, 181 mẫu còn sai. Không dùng kết quả này để chấm phát âm tự động.

### Kiểm tra ngoài bộ chính

Đo thêm bằng bộ giải mã cục bộ trên cùng PCM cho mỗi phương án. Nhóm đầu có 508 MP3 công khai trong thư mục pronunciations của DHCB, bốn bản cho mỗi từ, không trùng mã băm với bộ chính. Hai nhóm sau lấy từ tiếng Anh xuất hiện ít nhất hai lần trong thư viện truyện, dài 4–14 chữ cái, loại mục từ đã có trong bộ chính hoặc từ điển DHCB. Sắp theo SHA-256 của từ rồi lấy hai nhóm liên tiếp, mỗi nhóm 250 từ đọc bằng hai giọng Flite. Đã xem hai nhóm đầu trước khi quyết định giữ mọi từ CMUdict. Nhóm cuối dùng để kiểm tra sau quyết định đó.

| Mẫu | Đúng gốc | Đúng ưu tiên cũ | Đúng bản cuối | Đúng gốc bị mất ở bản cuối | Nhầm vào danh sách, gốc → cuối |
|---|---:|---:|---:|---:|---:|
| 508 MP3 phát âm DHCB | 444 | 459 | 455 | 0 | Không áp dụng |
| 500 ngoài danh sách, SLT và RMS | 287 | 256 | 288 | 0 | 43 → 55 |
| 500 ngoài danh sách, AWB và KAL | 226 | 191 | 230 | 1 | 33 → 46 |

Trong nhóm cuối, cách ưu tiên cũ làm mất 38 kết quả đúng và có 104 lần nhầm vào danh sách. Bản cuối giảm hai loại lỗi này nhưng vẫn làm tăng số lần nhầm vào danh sách so với máy chủ. Các lượt đọc cùng từ có liên quan với nhau. Không coi 500 lượt là 500 từ độc lập. Không đánh đồng nhầm vào danh sách với xác suất chấm nhầm một đáp án cụ thể.

**Giữ b524ddd trên máy chủ.** Chưa đạt điều kiện an toàn ngoài danh sách, chưa có phép đo p95 ARM64 cho ứng viên hoặc giọng học viên được phép sử dụng. Đề xuất tiếp theo là thử hiển thị phương án thay thế riêng cho người kiểm tra và đo nhầm lẫn giữa các cặp từ gần âm, giữ nguyên bản chép dùng chấm điểm.

### D-029 · Giải mã trực tiếp và yêu cầu xác nhận (01/01/2027)

Dùng công cụ cục bộ từ gốc kho, trong thư mục riêng chỉ chủ máy đọc được. Mỗi dòng đầu vào là mã mẫu duy nhất, không kèm phần mở rộng. Tên tệp là mã mẫu và đuôi mp3, wav hoặc pcm (mono 16 kHz, s16le). Cần FFmpeg cho MP3 và WAV. Không đưa dữ liệu hay kết quả vào Git.

```sh
umask 077
cut -d, -f1 "$DATA/manifest.csv" | tail -n +2 > "$DATA/ids.txt"
cargo run --release --locked --example stt_candidates -- "$SPEECH_MODELS" "$DATA/audio" mp3 "$DATA/paths.jsonl" < "$DATA/ids.txt"
python3 examples/stt-quality/rerank.py --confirmed "$DATA/results.csv" "$DATA/paths.jsonl" "$DATA/dictionary.txt" "$DATA/cmu.dict" "$DATA/confirmed.csv"
python3 examples/stt-quality/compare.py "$DATA/manifest.csv" "$DATA/results.csv" "$DATA/confirmed.csv"
```

Công cụ xuất đường thắng mặc định (baseline), đường thắng độ rộng 12 (wide) và điểm các đường cuối khi đủ điều kiện D-027. Trường padded dùng để phân tích riêng, chạy độ rộng mặc định sau khi thêm 0,5 giây im lặng mỗi đầu, chỉ với đoạn tối đa 1 giây. Đoạn dài hơn ghi null vì phần đệm đẩy qua giới hạn 2 giây của D-027. Cờ --confirmed so với wide của cùng lần giải mã, không phải một phép đo độc lập. Bộ chọn kiểm tra baseline nếu có. Tệp beam12.jsonl cũ vẫn dùng được. Cờ --confirmed giữ bản rỗng, xét DHCB và CMUdict ngang nhau, chỉ nhận đề xuất D-028 trùng với wide. Không dùng padded để đổi bản chép. Thử thêm khoảng lặng hoặc đổi tốc độ riêng lẻ vẫn có trường hợp nhận nhầm vào danh sách.

| Nhóm | Đúng gốc | Đúng có xác nhận | Đúng bị mất | Nhầm vào danh sách trước → sau |
|---|---:|---:|---:|---:|
| 15.000 mẫu đã khóa | 8.951 | 9.008 | 0 | 5 → 5 |
| 508 MP3 bổ sung | 444 | 444 | 0 | Không áp dụng |
| SLT và RMS | 287 | 288 | 0 | 43 → 43 |
| AWB và KAL | 226 | 226 | 0 | 33 → 33 |
| 500 lượt mới, SLT và AWB | 258 | 261 | 0 | 41 → 41 |

Bốn dòng đầu dùng lại các đường đã lưu. Dòng cuối đo trực tiếp trên 250 từ tiếp theo (vị trí 501–750 theo cách sắp xếp ở trên), mỗi từ hai giọng Flite, PCM không nén. D-028 trên nhóm này đạt 268 nhưng tăng nhầm vào danh sách lên 50. Dữ liệu tổng hợp chưa đại diện cho người học.

**Chưa đạt ngưỡng triển khai.** WER chung còn 8.461/35.244. Riêng 10.000 mẫu cũ chỉ thêm 35 mục từ đúng so với yêu cầu 476, số rỗng vẫn là 461. compare.py trả mã 1 đúng dự kiến. Không đổi API, mốc thời gian hay bản chép của máy chủ.
