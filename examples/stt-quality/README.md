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

### D-031 · Lượt nghe bằng mô hình thứ hai (02/01/2027)

`second_listen.py` chỉ nghe lại đoạn tối đa 2 giây khi TinyASR trả rỗng hoặc ra từ ngoài danh sách DHCB và CMUdict. Kết quả của mô hình thứ hai thay bản gốc khi có chữ. Luật được ghi ở D-031 trước khi đo. Cần sherpa-onnx 1.13.8, numpy, FFmpeg và các gói mô hình int8 giải nén từ bản phát hành `asr-models` của sherpa-onnx.

```sh
python3 test_second_listen.py
python3 second_listen.py moonshine-base "$MODELS" results.csv audio mp3 dictionary.txt cmu.dict second.csv
python3 compare.py manifest.csv results.csv second.csv
```

Đo trên x86, mỗi mô hình một tiến trình, 2 luồng, 2.228 lượt nghe lại. RAM là đỉnh của tiến trình đo, thời gian chỉ tính bước giải mã thứ hai. Đúng và rỗng tính trên 15.000 mẫu. Mốc b524ddd đúng 8.951, rỗng 676, 8.542 lỗi từ. "Không lời" là số trong 20 tín hiệu tổng hợp (im lặng, âm đơn, tiếng ồn) bị sinh chữ.

| Mô hình | Đúng | Rỗng | Lỗi từ | Mất mẫu đúng | p50 | RAM | Không lời |
|---|---:|---:|---:|---:|---:|---:|---:|
| Whisper tiny.en | 9.443 | 32 | 9.034 | 3 | 99 ms | 307 MB | 19/20 |
| Whisper base.en | 9.598 | 13 | 8.510 | 3 | 172 ms | 424 MB | 14/20 |
| Moonshine tiny.en | 9.385 | 40 | 8.719 | 3 | 25 ms | 234 MB | 0/20 |
| Moonshine base.en | 9.588 | 3 | 8.352 | 3 | 33 ms | 421 MB | 0/20 |
| Parakeet CTC 110M | 9.358 | 7 | 8.629 | 1 | 33 ms | 299 MB | 0/20 |
| Parakeet transducer 110M | 9.456 | 34 | 8.526 | 2 | 38 ms | 307 MB | 0/20 |

Số lần nhầm một từ ngoài danh sách thành từ trong danh sách, trước → sau:

| Mô hình | SLT và RMS (500) | AWB và KAL (500) |
|---|---:|---:|
| Moonshine base.en | 43 → 51 | 33 → 56 |
| Moonshine tiny.en | 43 → 51 | 33 → 61 |
| Parakeet CTC 110M | 43 → 49 | 33 → 48 |
| Parakeet transducer 110M | 43 → 53 | 33 → 65 |

**Chưa triển khai.** Tốt nhất trên bộ chính là Moonshine base.en. Trên 10.000 mẫu gốc: mục từ đúng 5.012 → 5.443 (thêm ròng 431, cần 476), rỗng 461 → 2, WER 29,17% → 28,43% (cần không quá 26%). Mọi mô hình đo đối chứng đều làm tăng nhầm vào danh sách. Đoạn dài hơn 2 giây giữ nguyên. Chưa đo trên ARM64, chưa đo cùng máy chủ trong giới hạn 3 GB, chưa có giọng người học. Giấy phép trọng số: Whisper Apache-2.0 theo thẻ Hugging Face, Moonshine tiếng Anh MIT, Parakeet CC-BY-4.0 (phải ghi công).

SHA-256 các gói đã đo:

- whisper-tiny.en `2bd6cf965c8bb3e068ef9fa2191387ee63a9dfa2a4e37582a8109641c20005dd`
- whisper-base.en `475bc7052ce299c007f6d5d5407ba8601f819a2867f6eecee510ed17df581542`
- moonshine-tiny-en-int8 `d5fe6ec4334fef36255b2a4010412cad4c007e33103fec62fb5d17cad88086f2`
- moonshine-base-en-int8 `21870cecaa2e44e4e2bf63e02d1072bed183ccd10284871353bd9d24dad14e5e`
- parakeet CTC 110M int8 `17f945007b52ccd8b7200ffc7c5652e9e8e961dfdf479cefcabd06cf5703630b`
- parakeet transducer 110M int8 `f628312e9fdf8686374cb01a69425c41732529d540860311f16f37cbc32cfe9b`

## D-032 · Học cách chọn từ trên các giả thuyết TinyASR

Chạy từ gốc kho với Python 3.10 trở lên và FFmpeg có bộ lọc Flite.
Đặt DATA trỏ tới thư mục riêng đã giải nén X-Speech-Research-15000.zip, bên ngoài Git.
Giữ nguyên giấy phép CMUdict và DHCB trong thư mục đó. Chỉ dùng dữ liệu thử nội bộ tin cậy.

```sh
set -eu
umask 077
ROOT=$PWD
cargo build --release --locked --example stt_candidates
cd "$DATA"
python3 "$ROOT/examples/stt-quality/synthesize.py"
seq 0 1999 | "$ROOT/target/release/examples/stt_candidates" "$ROOT/models" train pcm train/beams.jsonl
python3 "$ROOT/examples/stt-quality/confidence.py"
```

Tạo mới thư mục train cho mỗi lần chạy. Từ điển CMU được lọc theo chính tả ASCII
4–10 chữ, loại từng từ trong nhãn đánh giá, sắp theo SHA-256 và lấy 2.000 từ đầu.
Giọng kal16 và slt luân phiên. Từ điển huấn luyện gồm DHCB cộng hai từ đầu
mỗi nhóm bốn từ. Khi đánh giá chỉ dùng danh sách DHCB gốc cùng CMUdict.
Mô hình học lại trong bộ nhớ mỗi lần chạy. Đặc trưng không chứa nội dung từ,
mã mẫu, giọng hoặc nhãn. Nhãn đúng được dùng để tính lỗi lúc huấn luyện.

Giữ điểm cao nhất của các đường trùng nhau và bỏ đường cách đỉnh trên 5 điểm log.
Huấn luyện 20 lượt theo thứ tự cố định. Chỉ xét thay bản rỗng hoặc một từ
không có chữ số khi bộ giải mã rộng có chữ. Từ thắng phải thuộc một trong hai
từ điển, đạt điểm logistic ít nhất 0,5 và hơn hạng nhì ít nhất 0,2 nếu có.
Điểm chưa hiệu chuẩn trên người thật. Mã thoát 1 khi trượt ngưỡng ngoại tuyến.
Kết quả PASS cũng cần các bước kiểm tra tiếp theo trong kế hoạch.

### Kết quả ngày 02/01/2027

| Nhóm | Đúng trước → sau | Rỗng trước → sau | Lỗi từ trước → sau |
|---|---:|---:|---:|
| 10.000 gốc | 6.189 → 6.339 | 461 → 461 | 5.030 → 4.880 |
| 3.849 mục từ thêm | 2.295 → 2.384 | 215 → 215 | 2.024 → 1.935 |
| 1.151 câu truyện | 467 → 467 | 0 → 0 | 1.488 → 1.488 |
| Tổng | 8.951 → 9.190 | 676 → 676 | 8.542 → 8.303 |

Sửa đúng 242, làm sai 3. WER tổng 24,24% → 23,56%. Số nhầm vào danh sách
không đổi ở cả ba nhóm (5/148, 43/500, 33/500). Đây là số đếm gộp,
chưa chứng minh an toàn cho từng từ hoặc trên giọng người học.

**Loại ứng viên.** Bộ gốc thêm 150 mục từ đúng (5.012 → 5.162, cần 5.488),
WER 28,30% và rỗng 4,61%. Cả ba chỉ số trượt. Không đổi dịch vụ.
Để kiểm tra tiềm năng của danh sách, sau khi đo mới dùng nhãn chọn số lỗi
nhỏ nhất giữa bản gốc, wide và mọi đường lưu được. Trần lý thuyết trên bộ gốc
là 6.313 mục từ đúng, sàn 2.688 lỗi từ. Không thể dùng cách chọn này khi phục vụ.
Lượt tới nên thử học xếp hạng theo cặp trên cụm từ và các trường hợp rỗng,
với tập phát triển riêng trước khi thu thêm dữ liệu nghiệm thu độc lập.

## D-033 · Xếp hạng theo cặp cho từ ngắn và bản rỗng

Dùng lại thư mục riêng của D-032 có sẵn train/words.json và train/beams.jsonl.
Chạy từ gốc kho, DATA là đường dẫn tuyệt đối. Thư mục short phải chưa tồn tại.
Không dùng bản ghi người thật. Mọi tệp âm thanh, nhãn, điểm và trọng số ở ngoài Git.

```sh
set -eu
umask 077
ROOT=$PWD
cargo build --release --locked --example stt_candidates
cd "$DATA"
python3 "$ROOT/examples/stt-quality/short_fixtures.py"
seq 0 999 | "$ROOT/target/release/examples/stt_candidates" "${SPEECH_MODELS:-$ROOT/models}" short pcm short/beams.jsonl
seq -f 'control%g' 0 19 | "$ROOT/target/release/examples/stt_candidates" "${SPEECH_MODELS:-$ROOT/models}" short pcm short/controls.jsonl
python3 "$ROOT/examples/stt-quality/pairwise.py"
```

Lấy 1.400 từ CMUdict dài 3–4 chữ theo SHA-256 sau khi loại từ của D-032
và nhãn đánh giá. Đọc riêng 600 từ đầu và ghép từng cặp còn lại thành
400 cụm nhân tạo, không giả định chúng có nghĩa. Dành mỗi mẫu thứ năm làm
tập phát triển. Giọng RMS và AWB xuất hiện ở cả hai phần nên phép thử không
đo khả năng tổng quát hóa sang người nói mới. Mỗi phần có từ điển mô phỏng
riêng, bổ sung hai nhãn đầu mỗi nhóm bốn chỉ số trước khi chia theo mẫu thứ năm.

Với từng mẫu, thêm lựa chọn giữ nguyên, kể cả bản rỗng. Học hồi quy logistic
trên hiệu đặc trưng giữa lựa chọn ưu tiên và mỗi lựa chọn còn lại theo cả hai
chiều. Nếu không có đáp án đúng thì ưu tiên giữ nguyên. Chọn biên thắng từ
0, 0,25, 0,5, 1, 2, 4 theo [kế hoạch](../../docs/autopilot/STT-QUALITY.md).
Chỉ thay bằng mục trong từ điển. Khi đưa từ ngoài danh sách vào bài, yêu cầu
trùng kết quả giải mã rộng. Kiểm thêm 20 tín hiệu mới (5 độ dài, mỗi độ dài
gồm im lặng, 220 Hz, 880 Hz và nhiễu giả ngẫu nhiên). Có chữ là dừng.

## D-034 · Tách quyết định giữ nguyên khỏi xếp hạng khi thiếu đáp án

Từ thư mục DATA ở trên, chạy riêng từng lệnh. Cả ba chế độ trả 1 khi trượt
ngưỡng. Chế độ mặc định là `agreement` của D-033.

```sh
python3 "$ROOT/examples/stt-quality/pairwise.py" --policy conditional
python3 "$ROOT/examples/stt-quality/pairwise.py" --policy blocked
```

Hai chế độ mới loại đường rỗng và chỉ học thứ tự khi danh sách có nhãn đúng.
Khi đo, không dùng nhãn để lọc. Nếu chỉ còn một phương án có chữ thì không
có biên để so sánh, vẫn phải kiểm từ điển. `conditional` bỏ yêu cầu trùng
đường thắng rộng. `blocked` chặn mọi chuyển đổi từ ngoài vào trong danh sách.

### Kết quả 02/01/2027

Trong 200 mẫu phát triển, 52 bản gốc rỗng. Chỉ 5 trong 52 có đáp án trong
danh sách và không đáp án nào đứng đầu lượt rộng. Điểm phát triển và biên
được chọn lần lượt là 0 và 4 (agreement), −5 và 4 (conditional), 3 và 0
(blocked). Cả ba đều giữ im lặng trên 20 tín hiệu không lời mới.

| Chế độ | Đúng / 15.000 | Mất đúng | Lỗi từ / 35.244 | Đúng mục từ / 8.442 gốc | WER gốc | Rỗng / 10.000 | Nhầm / 148, 500, 500 |
|---|---:|---:|---:|---:|---:|---:|---|
| b524ddd | 8.951 | 0 | 8.542 | 5.012 | 29,17% | 461 | 5, 43, 33 |
| agreement | 8.951 | 0 | 8.542 | 5.012 | 29,17% | 461 | 5, 43, 33 |
| conditional | 9.546 | 14 | 7.715 | 5.418 | 25,90% | 392 | 7, 52, 46 |
| blocked | 8.897 | 144 | 8.560 | 4.967 | 29,30% | 400 | 5, 43, 33 |

**Loại cả ba.** Conditional sửa đúng 609 và làm sai 14 trên 15.000.
Trong 69 bản rỗng gốc được điền, chỉ 27 đúng. Còn thiếu 70 mục từ đúng và
tăng nhầm vào bài trên cả ba nhóm. 1.177 câu gốc đúng và 589 lỗi từ được
giữ nguyên. Nhóm mục từ bổ sung tăng từ 2.295 lên 2.484 đúng, nhóm truyện
giữ 467 đúng. Blocked điền 61 bản rỗng gốc nhưng cả 61 đều sai. Kết quả
cho thấy rủi ro khi chỉ theo dõi tỷ lệ rỗng. Chưa đo ARM64 hoặc người học.

## D-035 · Mục từ gần âm

Dùng lại DATA của D-033. Đặt SPEECH_MODELS là đường dẫn tuyệt đối nếu
trọng số ở ngoài thư mục models. Chạy từ gốc kho trên bản sao riêng.

```sh
set -eu
umask 077
ROOT=$PWD
cargo build --release --locked --example stt_candidates
cd "$DATA"
python3 "$ROOT/examples/stt-quality/near_fixtures.py"
seq 0 1599 | "$ROOT/target/release/examples/stt_candidates" "${SPEECH_MODELS:-$ROOT/models}" near pcm near/beams.jsonl
python3 "$ROOT/examples/stt-quality/near_filter.py"
```

Mỗi từ chỉ xuất hiện trong một cặp. Sắp từ theo SHA-256, ghép tham lam
hai chuỗi âm vị cùng độ dài, khác đúng một vị trí theo phát âm đầu tiên
của CMUdict sau khi bỏ chỉ số trọng âm. Giới hạn 3–9 chữ và 3–7 âm vị.
Dùng hai từ cùng giọng cho mỗi cặp, luân phiên SLT, RMS, AWB và KAL16.
Cách đọc thực tế của Flite có thể khác CMUdict. Đây là kiểm tra nhận dạng
trên âm thanh tổng hợp, không phải đánh giá phát âm của học viên.

Tạo tập học, phát triển và kiểm tra riêng theo [D-035](../../docs/autopilot/STT-QUALITY.md).
Mỗi phần thêm từ thứ nhất của mọi cặp vào danh sách DHCB cố định chung cho phần đó.
Từ thứ hai luôn ở ngoài. Khi đo các nhóm cũ, dùng nguyên danh sách DHCB.
Bộ lọc chỉ được quyền hủy đề xuất chuyển từ ngoài vào bài của conditional.
Đặc trưng gồm khoảng cách âm vị nếu có, điểm và số đường giải mã trùng,
độ dài, bản gốc rỗng và sự đồng thuận với kết quả tìm rộng.
Điểm logistic phải lớn hơn ngưỡng đã chọn. Giữ nguyên ngay khi bằng ngưỡng.
Mã thoát 1 khi chưa đạt cổng ngoại tuyến. Không xuất trọng số vào máy chủ.

### D-036 · Đồng thuận và kết quả ngày 02/01/2027

Chạy thêm từ DATA sau khi tạo xong bộ gần âm.

```sh
python3 "$ROOT/examples/stt-quality/near_filter.py" --consensus
```

D-036 giữ đề xuất D-032, trừ khi đề xuất đưa từ ngoài vào bài và
conditional D-034 không đồng ý, khi đó giữ nguyên bản chép gốc.
Đây là hai bộ chọn cùng dùng giả thuyết TinyASR, có phần dữ liệu học trùng
nhau. Đã xem số đo D-035 trước khi thử D-036.

| Bộ chọn | Đúng / 300 gần âm | Nhầm vào bài / 150 ngoài | Đúng / 15.000 | WER gốc | Rỗng / 10.000 | Nhầm / 148, 500, 500 cũ |
|---|---:|---:|---:|---:|---:|---|
| b524ddd | 33 | 20 | 8.951 | 29,17% | 461 | 5, 43, 33 |
| D-032 | 33 | 20 | 9.190 | 28,30% | 461 | 5, 43, 33 |
| D-034 conditional | 42 | 26 | 9.546 | 25,90% | 392 | 7, 52, 46 |
| D-035 | 37 | 20 | 8.950 | 29,15% | 442 | 5, 43, 33 |
| D-036 | 33 | 20 | 9.149 | 28,44% | 461 | 5, 43, 33 |

D-035 chỉ gặp 55 đề xuất đưa từ vào bài trong 1.000 đoạn học (18 đúng),
18 trong 300 đoạn phát triển và 17 trong 300 đoạn kiểm tra. Ngưỡng 1
chặn toàn bộ đề xuất loại này. Trên bộ gốc, cả 19 bản rỗng được điền
đều sai. D-036 sửa đúng 201 nhưng mất 3 trên 15.000. Hai phương án
đều qua 20 tín hiệu không lời, đều trượt ngưỡng nghiệm thu. Giữ b524ddd.

Cần tập phát triển có nhiều đề xuất chuyển vào bài hơn. Có thể khai thác
các lỗi từ một tập tổng hợp riêng, giữ cả các ca đúng làm đối chứng và
đo lại trên tập chưa dùng chọn mẫu. Không ước lượng tỷ lệ lỗi thực tế
từ tập được chọn theo lỗi.

## D-037 và D-038 · Học lớp dự đoán âm vị trên đầu ra TinyASR

Dùng lại DATA của D-035 gồm thư mục train, short, near, audio và controls
từ đúng bộ thử. Chỉ dùng dữ liệu tổng hợp nội bộ đáng tin cậy. Giữ đặc trưng
âm thanh trong thư mục riêng như bản ghi gốc. Chạy từ gốc kho trên Linux.
Dùng Python 3.12 và NumPy 2.4.2 (BSD-3-Clause) trong môi trường riêng cho
hồi quy ridge. Máy chủ không dùng NumPy.

```sh
set -eu
umask 077
ROOT=$PWD
cargo test --locked --example stt_candidates
cargo build --release --locked --example stt_candidates
BIN="$ROOT/target/release/examples/stt_candidates"
MODELS="${SPEECH_MODELS:-$ROOT/models}"
cd "$DATA"
python3.12 -m venv .acoustic-env
.acoustic-env/bin/python -m pip install numpy==2.4.2
mkdir acoustic
export OPENBLAS_NUM_THREADS=2
PY=.acoustic-env/bin/python
TOOL="$ROOT/examples/stt-quality/acoustic.py"
"$PY" "$TOOL" --prepare
for d in train short near; do
  seq 0 $(( $(wc -l < "$d/beams.jsonl") - 1 )) |
    "$BIN" "$MODELS" "$d" pcm "acoustic/$d.jsonl" --acoustic
done
"$BIN" "$MODELS" audio mp3 acoustic/results.jsonl --acoustic < acoustic/results.ids
for d in extra fresh; do
  "$BIN" "$MODELS" controls wav "acoustic/$d.jsonl" --acoustic < "acoustic/$d.ids"
done
```

Sau đó chạy riêng từng lệnh, mã thoát 1 khi trượt ngưỡng.

```sh
"$PY" "$TOOL"
"$PY" "$TOOL" --combine
```

Bước chuẩn bị kiểm SHA-256 của từng MP3 và WAV cần đọc rồi xuất ID các
đề xuất thay đổi của conditional D-034, không dùng đáp án để chọn ID.
Lần đo này cần 897 MP3 và 89 WAV. Điểm vẫn tính trên toàn bộ các nhóm.
Đoạn dài trên 2 giây hoặc không đủ 4 khung sẽ thiếu đặc trưng. Khi thiếu
tín hiệu hoặc phát âm CMUdict, bộ lọc từ chối thay đổi từ ngoài vào bài.

Lớp âm học dùng 1.998/2.000 đoạn train đủ dữ liệu. Đầu vào gồm trung bình
512 kênh trong mỗi phần tư thời gian. Chuẩn hóa theo tập học, dự đoán 108
chỉ báo âm vị đầu, cuối và âm có mặt, hệ số ridge bằng 0,25 lần số chiều.
Khai thác 1.548 cặp từ 1.800 đoạn short và near dành cho học. Mỗi cặp gồm
nhãn đúng và đường có điểm cao nhất đọc khác theo CMUdict, bỏ từ không có
phát âm. Huấn luyện logistic với độ khớp âm đầu, cuối, trung bình và nhỏ nhất.
27 đề xuất phát triển có tín hiệu, ngưỡng chọn 0,8. Không cập nhật trọng số
bộ mã hóa. D-038 ưu tiên bản sửa D-032 và chỉ bổ sung từ D-037 khi điểm
vượt ngưỡng cho một lần chuyển vào bài. Cùng tập hồi quy đã xem trước đó.

| Phương án | Đúng / 15.000 | Lỗi từ / 35.244 | Đúng mục từ / 8.442 | WER gốc | Rỗng / 10.000 | Đúng gần âm / 300 |
|---|---:|---:|---:|---:|---:|---:|
| b524ddd | 8.951 | 8.542 | 5.012 | 29,17% | 461 | 33 |
| D-032 | 9.190 | 8.303 | 5.162 | 28,30% | 461 | 33 |
| D-037 | 8.976 | 8.504 | 5.033 | 29,00% | 440 | 37 |
| D-038 | 9.209 | 8.276 | 5.177 | 28,19% | 459 | 33 |

**Loại cả hai ứng viên ngày 02/01/2027.** D-037 điền đúng 2/21 bản rỗng
gốc. D-038 điền đúng 2/2, sửa đúng 261 và làm sai 3 trên 15.000. Cả hai
giữ nguyên số nhầm vào danh sách (5/148, 43/500, 33/500, 20/150) và
không sinh chữ trên 20 tín hiệu không lời. D-038 vẫn thiếu 311 mục từ
đúng, WER và tỷ lệ rỗng đều vượt ngưỡng. Chưa đo trên giọng người học.
