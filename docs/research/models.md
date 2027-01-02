# Chọn STT và TTS chạy tại chỗ cho X-Studio và DHCB

Ngày đối chiếu và thử nghiệm 31/12/2026. Chỉ xét mô hình có đường suy luận cục bộ trên CPU hoặc GPU. Không tính dịch vụ đám mây vào danh sách. Bảng phản ánh các nguồn đã thu thập và các gói hiện có trên máy. Mã nguồn mở, quyền với trọng số, dữ liệu huấn luyện, danh tính người đọc và quyền phát hành audio là các câu hỏi riêng.

## So sánh ngày 31/12/2026 với dữ liệu có nhãn

**Kết luận.** Trên CPU, dùng TinyASR để nhận dạng tiếng Việt, Whisper Turbo cho tiếng Anh và DongLao-TTS để đọc. TinyASR và DongLao tốt nhất hoặc ngang nhóm tốt nhất trong các phép đo dưới đây, nhẹ nhất và có giấy phép cho phép dùng thương mại. Cấu hình mặc định `compact` đóng gói cả ba. Giọng vẫn cần người nghe duyệt trước khi xuất bản.

### Nhận dạng

Tập kiểm thử [FLEURS](https://huggingface.co/datasets/google/fleurs) (CC BY 4.0), 100 câu khác nhau rải đều, bỏ câu có chữ số vì mỗi mô hình viết số một kiểu. Tiếng Việt dài 1.287 giây, tiếng Anh 980 giây. WER tính theo đơn vị cách nhau bằng khoảng trắng, bỏ hoa thường và dấu câu. Thời gian gồm FFmpeg và VAD, không gồm HTTP.

| Mô hình | Ngôn ngữ | Câu | Luồng | WER | CER | RTF | RAM đỉnh | Giấy phép trọng số |
|---|---|---:|---:|---:|---:|---:|---:|---|
| **TinyASR `vi`** | Việt | 100 | 1 | **5,17%** | 2,92% | 0,073 | 222 MiB | Apache-2.0 |
| Zipformer 30M INT8 | Việt | 100 | 1 | 5,93% | 2,97% | 0,030 | 325 MiB | CC BY-NC-ND 4.0 |
| VietASR 68M INT8 | Việt | 100 | 1 | 6,95% | 4,23% | 0,034 | 373 MiB | Apache-2.0 |
| Whisper Turbo INT8 | Việt | 16 | 2 | 16,54% | 8,94% | 0,479 | 1.718 MiB | MIT |
| TinyASR `en-es-it-pt` | Anh | 100 | 1 | 9,50% | 4,34% | 0,033 | 207 MiB | Apache-2.0 |
| TinyASR `en-es-it-pt` | Anh | 50 | 2 | 10,14% | 4,33% | 0,020 | 208 MiB | Apache-2.0 |
| Whisper Turbo INT8 | Anh | 50 | 4 | **6,91%** | 3,71% | 0,435 | 2.091 MiB | MIT |

- Các lượt chạy song song trên máy 4 CPU nên RTF chỉ để so tương đối. Whisper chỉ có 16 câu, sai số lớn.
- Chênh lệch dưới 1 điểm giữa ba mô hình đầu chưa chắc có ý nghĩa thống kê với 100 câu. FLEURS là giọng đọc, chưa đại diện cho học viên, tiếng ồn hay điện thoại.
- Zipformer nêu có dùng FLEURS khi huấn luyện. TinyASR nêu dữ liệu chính là YODAS v3. Tác giả TinyASR công bố WER 6,8% trên toàn bộ FLEURS tiếng Việt.
- **Với tiếng Anh, Whisper Turbo chính xác hơn TinyASR** trên cùng 50 câu (6,91% so với 10,14%) nhưng chậm hơn khoảng 20 lần. TinyASR sai chủ yếu ở tên riêng và từ hiếm. Cấu hình mặc định dùng Whisper cho tiếng Anh. Đặt `SPEECH_ENGLISH_STT=tinyasr` nếu cần nhanh và nhẹ.
- TinyASR bỏ mất một phần câu khi bản ghi rất nhỏ tiếng. Máy chủ tự tăng âm lượng khi đỉnh dưới 0,1. Trên 100 câu, WER tiếng Anh giảm từ 9,50% xuống 8,73%, tiếng Việt từ 5,17% xuống 5,07%. Khi hạ đỉnh xuống 0,005, tiếng Anh giảm từ 12,33% xuống 9,14% và số câu bị cắt giảm từ 4 xuống 0. Nhiễu trắng, nhiễu trầm và tiếng ù ở bốn mức âm lượng không sinh ra chữ. Các dòng TinyASR trong bảng đo trước khi có bước này.
- Bước tăng âm lượng cũng áp dụng cho Whisper: trên cùng 50 câu tiếng Anh, WER giảm từ 6,91% xuống 5,62%.
- WER tiếng Anh bao gồm khác biệt cách viết số, ví dụ “one-hundred percent” và “100%”.
- TinyASR trả danh sách rỗng với 5 giây im lặng và 5 giây nhiễu trắng.
- Môi trường thử tự thay tệp Whisper Turbo bằng bản đã tối ưu. Số trong bảng đo với tệp gốc (đặt `SANDBOX_SHERPA_ONNX_WHISPER_FILES=0`).

### Tổng hợp tiếng Việt

Mười câu tự viết, có số, ngày tháng, tên riêng và từ khó, 2 CPU cho mỗi tiến trình. “Nghe lại” là tỷ lệ âm tiết sai khi TinyASR và Zipformer chép lại tám câu không có chữ số. Đây là thước đo độ rõ, **không phải độ tự nhiên**. Cần người nghe trước khi xuất bản.

| Mô hình | Nghe lại (TinyASR / Zipformer) | RTF | Một câu 12 âm tiết | RAM đỉnh | Tần số | Giấy phép |
|---|---:|---:|---:|---:|---:|---|
| **DongLao v1** (GGUF, Rust) | 0,0% / 2,8% | **0,110** | **0,24 s** | **198 MiB** | 24 kHz | MIT |
| VieNeu v3 Nano | 0,0% / 0,0% | 0,420 | 1,18 s | 575 MiB | 24 kHz | Apache-2.0 |
| VieNeu v3 Turbo INT8 | 0,0% / 0,9% | 0,608 | 1,63 s | 906 MiB | 48 kHz | Apache-2.0 |
| Supertonic 3 INT8 | 0,9% / 0,9% | 0,306 | 1,61 s | 330 MiB | 44,1 kHz | OpenRAIL-M |
| ZeroTTS | 0,9% / 2,8% | 1,114 | 3,85 s | 1.561 MiB | 48 kHz | MIT |
| VAIS (cấu hình `bilingual`) | 27,1% / 29,0% | 0,079 | 0,18 s | 261 MiB | 22,05 kHz | CC BY 4.0 |

- Giọng Nam `an-duyen` của DongLao đạt 1,9% / 3,7%, RTF 0,126.
- Supertonic đọc chậm: 62 giây cho phần nội dung mà các mô hình khác đọc trong 30–38 giây. Giấy phép OpenRAIL-M cho phép dùng thương mại kèm danh sách mục đích bị cấm, trong đó có yêu cầu nói rõ nội dung do máy tạo.
- Tiếng Anh, bốn câu: DongLao RTF 0,09 và Kokoro INT8 RTF 1,01. TinyASR chép đúng cả hai.

### Chạy thật cấu hình `compact`

Máy chủ HTTP trong không gian mạng chỉ có loopback, 2 luồng: sẵn sàng sau 1,4 giây, RAM đỉnh 346 MiB cho cả hai ngôn ngữ.

| Người dùng đồng thời | TTS trung vị / lâu nhất | STT trung vị / lâu nhất |
|---:|---:|---:|
| 1 | 0,33 / 0,38 s | 0,43 / 0,51 s |
| 2 | 0,63 / 0,65 s | 0,84 / 0,86 s |
| 4 | 1,21 / 1,31 s | 1,69 / 1,75 s |

Mỗi mức 16 yêu cầu, một câu ngắn hoặc một tệp FLEURS. Trước khi có hàng đợi, mức 4 người dùng có yêu cầu chờ tới 8,9 giây.

Hai bảng trên đo với riêng TinyASR (`SPEECH_ENGLISH_STT=tinyasr`). Mặc định nạp thêm Whisper cho tiếng Anh, 2 luồng mỗi mô hình, RAM đỉnh là 2.541 MiB.

| Tình huống | Trung vị | Lâu nhất |
|---|---:|---:|
| Câu tiếng Việt, máy rảnh | 0,52 s | |
| Câu tiếng Việt trong lúc Whisper đang chạy | 0,56 s | 2,10 s |
| Câu tiếng Anh, máy rảnh | 3,80 s | |

Khi tắt hàng đợi và gửi ba câu tiếng Anh cùng lúc, Whisper xử lý một câu, TinyASR làm thay một câu trong 0,2 giây và câu thứ ba nhận 429.

### Mười ứng viên để chọn

| Loại | Ứng viên | Nên dùng khi | Lưu ý |
|---|---|---|---|
| STT | **TinyASR** | Mặc định cho CPU, phụ đề cần mốc từng từ | Dự án mới, build từ mã Rust |
| STT | VietASR 68M | Cần nhẹ CPU hơn TinyASR và giữ runtime Sherpa | Không có dấu câu |
| STT | Zipformer 30M | Chỉ nghiên cứu hoặc phi thương mại | CC BY-NC-ND 4.0 |
| STT | Cohere Transcribe 2.0 Nano | Có GPU hoặc cần 14 ngôn ngữ | Chưa đo ở đây. Tác giả công bố WER 5,54% trên FLEURS Việt, Apache-2.0 |
| STT | Whisper large-v3 qua CT2 | GPU, âm thanh trộn nhiều ngôn ngữ | Chưa đo trên GPU |
| TTS | **DongLao v1** | Mặc định cho CPU, Việt và Anh, 655 giọng | 24 kHz |
| TTS | VieNeu v3 Turbo | Lời đọc dài cho video, 48 kHz | Cần tiến trình riêng |
| TTS | VieNeu v3 Nano | Độ rõ cao, RAM vừa | Tác giả ghi là bản xem trước |
| TTS | Supertonic 3 | Muốn 44,1 kHz trong runtime Sherpa | Nhịp chậm, OpenRAIL-M |
| TTS | ZeroTTS | Có GPU, cần 48 kHz và MIT | Chậm hơn thời gian thực trên 2 CPU |

Đã xem xét và loại: F5-TTS Vietnamese, ZipVoice Vietnamese, wav2vec2-250h, ChunkFormer CTC, Gipformer (đều cấm thương mại), Kokoro-Vietnamese (Apache-2.0 nhưng không nêu nguồn giọng, chưa đo) và Parakeet Vietnamese (giấy phép riêng của NVIDIA, cho phép thương mại, chưa đo).

## Quyết định theo công việc

| Tình huống | Dùng để bắt đầu | Đối chứng đáng thử | Tiêu chí quyết định |
|---|---|---|---|
| DHCB, câu Việt ngắn | TinyASR trong cấu hình compact | Zipformer 150M, Eliana 2, ViStreamASR | Bỏ sót từ cuối, sai thanh điệu, độ trễ trên máy đích |
| DHCB, học tiếng Anh | Whisper Turbo trong cấu hình mặc định, TinyASR nếu cần nhanh. Giọng Anh của DongLao | Whisper Turbo và Kokoro, Distil-Whisper, Parakeet, KittenTTS | Âm cuối, tên riêng, giọng Anh/Mỹ, người Việt nói tiếng Anh |
| X-Studio, tạo phụ đề | Whisper đa ngữ với VAD. Khi có GPU thử large-v3 và turbo cùng CT2 | PhoWhisper, Qwen3-ASR, ChunkFormer, căn chỉnh thêm bằng WhisperX | Sai tên, chữ số, độ lệch mốc và thời gian biên tập |
| X-Studio, lời đọc Việt dài | DongLao. Thử nghe VieNeu v3 Turbo qua adapter nội bộ | ZeroTTS trên CPU, VoxCPM2 và MOSS-TTS v1.5 trên GPU | Đọc đủ câu, ngữ điệu nhất quán, âm sắc và quyền thương mại |
| Máy yếu, ngoại tuyến | Cấu hình compact với `SPEECH_ENGLISH_STT=tinyasr` | Kokoro-Vietnamese-Lite và VieNeu Nano | RAM thực tế, thời gian khởi động, nhịp đọc số và chữ viết tắt |

### Mức sẵn sàng của từng nhóm

- **Đã chạy trên CPU và có API** gồm TinyASR và DongLao Việt/Anh (mặc định), STT Whisper Turbo Việt/Anh và Zipformer 30M Việt tùy chọn, bộ tách tiếng Silero, TTS VAIS Việt và Kokoro Anh. Dùng giọng nháp trước khi nghe duyệt.
- **Đã chạy đối chứng** có STT Whisper Small INT8. Chưa cung cấp trong API.
- **Đã có phần kết nối** gồm STT CT2 (đã chạy thật trên CPU với Whisper tiny, chưa chạy CUDA) và, bằng dữ liệu mô phỏng, TTS VieNeu v3 Turbo chạy tiến trình riêng. Chưa đánh giá chất lượng giọng, độ trễ và VRAM của hai tuyến này.
- **Đủ thông tin để lập danh sách thử tiếp** gồm STT TinyASR cho tiếng Anh, Eliana và Zipformer 150M cho tiếng Việt, TTS VieNeu Nano cho CPU, VoxCPM2 hoặc MOSS-TTS cho GPU. Kiểm quyền từng gói trước khi thử trên dữ liệu thật. Các bảng bên dưới tách phép đo nội bộ khỏi điểm công bố của bên khác.

Chưa có mô hình thắng trên tất cả tiêu chí. Đặc biệt, các kết quả STT có thể thay đổi khi đổi giọng, nguồn âm thanh, cách chuẩn hóa số, ngôn ngữ ép buộc hoặc cách cắt câu. Không xếp hạng TTS chỉ theo khả năng một mô hình STT nghe lại giọng tổng hợp.

## Đo trên CPU thực tế

Zipformer 30M đã gỡ khỏi máy chủ (D-012) vì trọng số cấm dùng thương mại. Các số đo của nó giữ lại để so sánh.

Số đo dưới đây lấy từ bản Python trước [ADR 0018](../adr/0018-rust-server.md). Bản Rust dùng cùng mô hình và cùng thư viện suy luận, hai lượt smoke cho tốc độ và RAM gần như nhau.

Linux x86-64, CPU báo Xeon Platinum 8573C, hạn mức 4 CPU và 16 GiB RAM, 2 luồng suy luận mỗi model. CTranslate2 báo 0 GPU CUDA. Python 3.13.18, sherpa-onnx và sherpa-onnx-core 1.13.8, NumPy 2.6.0. Đã thử Sherpa 2.0.4, bản này bỏ frontend âm vị tích hợp của VITS nên câu Việt không tạo được mẫu âm thanh. Chọn 1.13.8 cho gói hiện tại. Không nâng riêng một trong hai thư viện.

Dùng HTTP loopback, một yêu cầu tại một thời điểm, thời gian gồm đọc body phía server, FFmpeg, Silero, suy luận và nhận kết quả. Không tính khởi động. Cùng bốn tệp Việt, tổng 10,041 giây. Lượt 1 xen kẽ hai model theo tệp, lượt 2 chạy hết một model trước bằng `xspeech benchmark`. RTF là số giây xử lý chia số giây âm thanh. Dưới 1 nghĩa là xử lý nhanh hơn thời lượng tệp.

| STT | Lượt 1 | Lượt 2 | RTF lượt 2 | Yêu cầu lâu nhất lượt 2 |
|---|---:|---:|---:|---:|
| Zipformer 30M INT8 | 2,846 s | 3,320 s | 0,331 | 1,051 s |
| Whisper Turbo INT8 | 49,198 s | 49,144 s | 4,894 | 16,079 s |

Chỉ có 4 tệp nên p95 theo hạng gần nhất trùng cực đại. Máy chia sẻ tài nguyên với các tác vụ khác. Tỷ lệ trên đây không dự báo công suất production. RTF dưới 1 cũng chưa chứng minh API phát trực tiếp.

| Đầu vào của lượt 1 | Zipformer | Whisper | Ghi chú |
|---|---:|---:|---|
| MP3 VAIS, 2,351 s | 0,589 s | 12,992 s | Cả hai khớp 12/12 âm tiết sau chuẩn hóa |
| WAV 0, 3,74 s | 0,924 s | 16,354 s | Hai bản khác phần mở đầu |
| WAV 1, 2,40 s | 0,577 s | 10,827 s | Chênh “khống chế” và “không chế” |
| WAV 2, 1,55 s | 0,756 s | 9,025 s | Chênh “âm lượng” và “ông lược” |

Ba WAV nằm trong `test_wavs` của gói Zipformer, không kèm nhãn chuẩn. Không tính chúng vào WER. Chỉ một tệp có lời chuẩn là MP3 từ câu “Xin chào các bạn. Hôm nay chúng ta cùng học tiếng Việt.”. Một lần khác khi tạo lại audio trong Docker không nối mạng, Zipformer nghe thành “thiến Việt”. Runtime VITS cũng cảnh báo bỏ qua dấu âm vị U+032A. Cần nghe và đánh giá trên nhiều lần chạy trước khi dùng cho luyện phát âm hoặc xuất bản.

- **Kiểm thử Việt và Anh qua WebM.** Ở lần đầu dùng 3 luồng, VAIS tạo MP3 2,351 s trong 1,490 s. Kokoro af_heart tạo MP3 3,888 s trong 27,387 s. Đổi thành WebM/Opus để thử đường MediaRecorder. Whisper nhận đúng 11/11 từ Anh, câu Việt bị cắt cuối. Sau khi thêm 0,5 s đệm cho Whisper và chạy lại trên MP3, nhận đủ câu Việt và Anh. Trên máy này, riêng Kokoro có thể vượt thời hạn DHCB khi đọc dài.
- **Kiểm thử tiếng Anh nói tự nhiên.** Whisper nhận đúng toàn bộ câu trong tệp 8 kHz dài 4,825 s theo `test_wavs/trans.txt` của chính gói Whisper, sau khi bỏ hoa thường và dấu câu. Thời gian một lượt 21,810 s.
- **Giới hạn.** Đã thử CPU, không có số đo GPU, tải đồng thời cao, MOS hoặc WER tổng thể. CT2 có kiểm thử hợp đồng chọn thiết bị và nạp từ đĩa. VieNeu có kiểm thử hợp đồng PCM với phản hồi mô phỏng. Chưa chạy hai backend này với trọng số thật.

### Cấu hình CPU theo tải

Dùng Zipformer 30M nhận dạng đúng bốn tệp như trên, sau đó dùng VAIS tạo một MP3 từ câu Việt có nhãn. Mỗi cấu hình chạy trong tiến trình Linux mới. Bảng dưới đo trực tiếp trong tiến trình, có FFmpeg và VAD, không gồm HTTP. Nạp là một lần khởi tạo Engine. RAM là RSS đỉnh của tiến trình chính qua `ru_maxrss` sau cả ba lượt, không cộng tiến trình FFmpeg. Hai cột cuối là trung vị ba lượt. Máy chia sẻ tài nguyên nên mức chênh nhỏ cần được kiểm lại.

| Cấu hình | Luồng | Nạp | RAM đỉnh | STT 4 tệp | TTS 1 câu |
|---|---:|---:|---:|---:|---:|
| Song ngữ + Zipformer | 2 | 26,175 s | 1.601 MiB | 2,211 s | 1,299 s |
| Chỉ Việt | 2 | 4,887 s | 334 MiB | 2,832 s | 1,716 s |
| Chỉ Việt | 1 | 3,824 s | 331 MiB | 1,437 s | 0,586 s |
| Chỉ Việt | 3 | 6,248 s | 333 MiB | 3,936 s | 2,192 s |

Ở hai luồng, bỏ Whisper và Kokoro giảm 79% RAM đỉnh và 81% thời gian nạp. Sau khi nạp, hai luồng cho kết quả chậm hơn bản song ngữ trong lần đo này. Một luồng cho thời gian tốt nhất trong ba mức đã thử ở cấu hình chỉ Việt. Văn bản của cả bốn tệp giống nhau qua các lượt. Không suy diễn điểm chất lượng TTS từ thời gian chạy. Đo lại cấu hình một luồng với `xspeech profile` cho RAM đỉnh 333 MiB, trung vị STT 1,489 giây và TTS 0,665 giây. Cùng phép đo một luồng trên máy chủ song ngữ có bật Zipformer đạt 1.594 MiB, nạp 22,897 giây, STT 1,313 giây và TTS 0,471 giây. Lợi ích chính của cấu hình thuần Việt là tiết kiệm RAM và thời gian nạp.

- **DHCB thuần Việt** có thể thử `vi-cpu` với một luồng sau khi kiểm quyền Zipformer. Bốn gói cần thiết sau giải nén chiếm khoảng 117 MiB trên máy này. Chọn một tiến trình để tránh nhân bản bộ nhớ.
- **DHCB có bài tiếng Anh** cần cấu hình song ngữ. Dùng Zipformer cho câu Việt khi được phép và Whisper cho câu Anh. Thử TinyASR tiếng Anh khi có trọng số đã kiểm tra.
- **X-Studio** giữ song ngữ để xuất phụ đề và thoại hai tiếng. Dùng VAIS cho bản nháp, so sánh mù với VieNeu Turbo trên bản dựng cuối. Trên GPU thử CT2 FP16 với cùng tập và kiểm tra số, tên, thanh điệu trước khi đổi cấu hình. Không có số đo GPU tại đây.

### Thử thêm Whisper Small INT8

Dùng gói `sherpa-onnx-whisper-small` trong [danh mục ASR](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models), bộ mã hóa và giải mã INT8, cùng Silero, hai luồng và benchmark HTTP như Turbo. Một lượt hết 27,095 giây, RTF 2,698, yêu cầu lâu nhất 8,650 giây. Trên câu tổng hợp duy nhất có nhãn, cần 4 phép sửa trên 12 âm tiết, gồm thiếu “Việt” ở cuối. Đây là phép đo bằng phiên bản thử cục bộ. Giữ Turbo trong máy chủ mặc định. Không xếp hạng Small cho các giọng còn lại từ một câu.

## STT chuyên tiếng Việt và đa ngữ

Dữ liệu tham khảo trước khi thử cục bộ lấy từ [vi-asr-bench](https://github.com/nhathoang0110/vi-asr-bench) và [bảng offline full](https://github.com/nhathoang0110/vi-asr-bench/blob/main/results/tables/vi-asr-suite-v1.md), quy tắc 1.2. Dưới đây là 26 ứng viên cho suy luận bằng trọng số cục bộ, cần kiểm tra quyền từng bản trước khi chọn. Tên checkpoint gần giống nhau không đảm bảo chung thuật toán, dữ liệu hay giấy phép.

- A là trung bình WER theo âm tiết trên tám tập thông dụng. B là trung bình của ba nhóm nói chuyên ngành hoặc ngoài miền, gồm y tế, khối bốn lĩnh vực có giáo dục và Speech-MASSIVE. Càng thấp càng ít lỗi. WER có thể vượt 100% do chèn thêm từ.
- Cột “Luồng” đánh dấu hệ thống qua cả điều kiện streaming và giới hạn 400 triệu tham số của bảng gốc. Cột “Trùng nguồn” cho biết ít nhất một tập có nguồn cũng dùng huấn luyện theo tác giả. Dấu gạch ngang nghĩa là không thấy đánh dấu trong bảng, không chứng minh chắc chắn không trùng.
- Đây là **kết quả do bên lập benchmark báo cáo**. Nhóm này cũng công bố Eliana, ghi chưa chạy lại toàn bộ bằng adapter phát hành. Đặc biệt, điểm Whisper trên vài tập có nhiều lỗi chèn. Phải thử lại trên audio thật với VAD, không áp trực tiếp cho bản INT8 trong server.

| Checkpoint | A (%) | B (%) | Luồng | Trùng nguồn | Đánh giá sử dụng |
|---|---:|---:|:---:|:---:|---|
| eliana-asr-2.0-vi | 4.19 | 14.40 | Có | Có | Thử cả streaming, nguồn tập A có giao huấn luyện |
| zipformer-30m-rnnt-6000h | 4.56 | 15.07 | — | Có | Ưu tiên CPU Việt. Đã thử gói ONNX INT8 |
| gipformer-1.5 | 4.70 | 13.80 | — | Có | CC BY-NC 4.0, tách thử nghiệm |
| eliana-asr-1.0-vi | 4.70 | 16.44 | Có | Có | Đối chứng cho bản 2.0 |
| zipformer-150m-cr-ctc-rnnt-6000h | 4.73 | 13.93 | — | Có | Ứng viên cho bài học có thuật ngữ |
| vietnote-zipformer-78m-streaming | 5.51 | 15.77 | Có | Có | Đánh giá hội thoại, kiểm quyền model |
| chunkformer-rnnt-large-vie | 5.92 | 18.37 | — | — | Thử ghi âm dài và ngắt câu |
| chunkformer-large-vie | 6.27 | 19.37 | — | Có | Đối chứng theo thời lượng |
| phoasr-whisper-small | 6.33 | 22.82 | — | Có | Mã và trọng số BSD-3-Clause-Clear |
| viegem-asr | 6.36 | 19.15 | Có | Có | Đo độ trễ theo luồng |
| vietasr-zipformer-68m | 6.47 | 17.30 | — | — | Thêm vào nhóm CPU Việt |
| zipformer-30m-rnnt-streaming-6000h | 6.59 | 18.93 | Có | Có | Bản streaming riêng, khác bản tích hợp |
| phowhisper-large | 6.65 | 20.86 | — | — | Đối chứng giọng vùng miền trên GPU |
| qwen3-asr-1.7b | 6.77 | 17.06 | — | — | Đối chứng đa ngữ trên GPU |
| phowhisper-medium | 7.08 | 22.18 | — | — | Đổi bộ nhớ lấy chất lượng |
| cohere-transcribe-03-2026 | 7.19 | 18.98 | — | — | Xác minh điều khoản checkpoint trước khi thử |
| erax-wow-turbo-v1.1 | 8.19 | 22.75 | — | — | Thử riêng tiếng Việt |
| phowhisper-small | 8.76 | 25.91 | — | — | Thử trên CPU hoặc GPU nhỏ |
| parakeet-ctc-0.6b-vi | 8.83 | 25.51 | — | Có | Bản tiếng Việt, khác dòng TDT |
| qwen3-asr-0.6b | 9.61 | 21.28 | — | — | Đối chứng giảm bộ nhớ |
| wav2vec2-large-vi-vlsp2020 | 10.57 | 29.82 | — | — | Mốc CTC tiếng Việt |
| viet-asr-86m | 12.63 | 21.54 | — | — | Mã và model được công bố Apache-2.0 |
| wav2vec2-base-vietnamese-250h | 12.75 | 32.10 | — | Có | Mốc CTC nhẹ |
| nemotron-3.5-asr-streaming-0.6b | 15.43 | 27.25 | — | — | Cần đo riêng độ trễ streaming |
| whisper-large-v3-turbo | 28.72 | 81.21 | — | — | Mốc song ngữ, kiểm tra lặp từ và im lặng |
| whisper-large-v3 | 37.30 | 103.50 | — | — | Đối chứng GPU, rà hallucination |

### TinyASR, DongLao và VieNeu

Ba dòng này đã được đo với trọng số thật ở mục [So sánh ngày 31/12/2026](#so-sánh-ngày-31122026-với-dữ-liệu-có-nhãn) đầu trang. Bản trước ghi TinyASR chưa có tiếng Việt vì chỉ xét các gói `tiny-asr` do Sherpa-ONNX chuyển đổi. [Repo gốc](https://github.com/dkaraush/tinyasr) có gói `vi` riêng.

### Kiểm tra chéo và điều kiện thay đổi

- [Whisper](https://github.com/openai/whisper/tree/86098128c0b4f24f0e2aa2994de830614b474227) công bố MIT cho code và trọng số. Tiny, base, small, medium phù hợp khi cần giảm tài nguyên, tránh biến thể .en khi đọc Việt. Large-v3 khoảng 1,55 tỉ tham số và Turbo 809 triệu. Ước lượng VRAM PyTorch của tác giả lần lượt khoảng 10 và 6 GB, không dùng làm số đo cho CT2. [faster-whisper](https://github.com/SYSTRAN/faster-whisper) chạy CPU INT8 hoặc GPU, còn [whisper.cpp](https://github.com/ggml-org/whisper.cpp) là phương án native và Apple Silicon. [Distil-Whisper](https://github.com/huggingface/distil-whisper) cần chọn đúng checkpoint tiếng Anh.
- [PhoWhisper](https://github.com/VinAIResearch/PhoWhisper/tree/b06f1937995cfee75b9e4ad3e2ae0798faf1a562) tinh chỉnh từ 844 giờ tiếng Việt. Tác giả công bố WER VIVOS 4,67% cho large và 6,33% cho small. Khác số liệu bảng trên do quy trình đánh giá. Repo BSD-3-Clause, chưa kiểm chứng riêng quyền checkpoint. [PhoASR](https://github.com/Qualcomm-AI-research/PhoASR) nêu rõ BSD-3-Clause-Clear cả trọng số.
- [Zipformer](https://github.com/k2-fsa/sherpa/blob/59d2325cda9a328edb2feed441cb0a728de42205/docs/source/onnx/pretrained_models/offline-transducer/zipformer-transducer-models.rst) bản thử là hynt/Zipformer-30M-RNNT-6000h, gói ngày 09/02/2026, dạng offline, thường trả chữ hoa thiếu dấu câu. Trang mô hình ghi CC BY-NC-ND 4.0, do đó tắt mặc định và không dùng cho kênh thương mại. [Gipformer](https://github.com/ggroup-ai-lab/gipformer/tree/4c76b74162785c42c3409769ea545e28a24846c0) CC BY-NC 4.0. [ChunkFormer](https://github.com/khanld/chunkformer), [ViStreamASR](https://github.com/nguyenvulebinh/ViStreamASR) và [Viet-ASR](https://github.com/dangvansam/viet-asr/tree/e580088c8bfd68dcbc321467489c125e8e3dabf3) đáng so cho audio dài, hội thoại và khôi phục dấu câu.
- [Qwen3-ASR](https://github.com/QwenLM/Qwen3-ASR/tree/7c6daf77a2421100f5fb066495372c00129d39ff) có tiếng Việt và Anh ở cả 0.6B lẫn 1.7B. Danh sách ngôn ngữ của ForcedAligner hẹp hơn, chưa có tiếng Việt. [VibeVoice-ASR](https://github.com/microsoft/VibeVoice) đáng thử cho ghi âm nhiều người, cần xác nhận tiếng Việt theo checkpoint và VRAM. [Omnilingual ASR](https://github.com/facebookresearch/omnilingual-asr) phù hợp khảo sát mở rộng ngôn ngữ.
- [Moonshine](https://github.com/moonshine-ai/moonshine) có bản Việt cũ không streaming chịu điều khoản phi thương mại. [Vosk](https://github.com/alphacep/vosk-api) có hỗ trợ Việt, đáng thử thiết bị nhỏ. [Parakeet](https://github.com/huggingface/transformers/blob/main/docs/source/en/model_doc/parakeet.md), [Voxtral Realtime](https://github.com/huggingface/transformers/blob/main/docs/source/en/model_doc/voxtral_realtime.md) và [FunASR](https://github.com/modelscope/FunASR) cần xác nhận đúng biến thể trước khi đánh giá ngôn ngữ.
- [Silero](https://github.com/snakers4/silero-vad) MIT tách tiếng nói trước ASR. [WhisperX](https://github.com/m-bain/whisperX) dùng căn chỉnh bổ sung. [pyannote.audio](https://github.com/pyannote/pyannote-audio) tách người nói. Hai bước sau chưa tích hợp và cần xem quyền từng checkpoint, đặc biệt khi xử lý giọng học viên.

## TTS theo nhóm phần cứng

Cột phần cứng là hướng thử nghiệm. Các dòng không ghi đã chạy dựa trên tài liệu dự án, chưa đo ở đây. Không suy quyền phát hành giọng chỉ từ giấy phép repo.

| Họ mô hình | Đường chạy nên thử | Nhận xét và giới hạn |
|---|---|---|
| [Mimic 3 VAIS](https://github.com/MycroftAI/mimic3-voices/tree/b239a9084e21fbaa7ac78ea6e31f5de1c31c8f42/voices/vi_VN/vais1000_low) | CPU ONNX, đã chạy | CC BY 4.0, một giọng low. Cần nghe lại phụ âm và số. Có [chuẩn hóa Việt bằng FST](https://github.com/k2-fsa/sherpa-onnx/blob/22dbc2a3728837a5880203d713cdfa122dd39f75/scripts/piper/vi/vietnamese-tn/build.py) |
| [Kokoro 82M](https://github.com/hexgrad/kokoro/tree/dfb907a02bba8152ca444717ca5d78747ccb4bec) | CPU INT8, đã chạy | Apache-2.0 cho trọng số. Chọn bốn giọng Anh trong [bảng giọng v1](https://github.com/k2-fsa/sherpa-onnx/blob/22dbc2a3728837a5880203d713cdfa122dd39f75/scripts/kokoro/v1.0/generate_voices_bin.py). Không dùng giọng Anh thay giọng Việt |
| [VieNeu v3 Turbo và Nano](https://github.com/pnnbao97/VieNeu-TTS/tree/63aead5deb7b21c1301c6e4dcd6be1edf19a1bbb) | CPU ONNX hoặc GPU cho Turbo, CPU cho Nano | Turbo 48 kHz có adapter. Nano nhẹ hơn. Repo Apache-2.0 nhưng roadmap ghi personal use, cần làm rõ quyền preset và trọng số trước xuất bản |
| [ZeroTTS](https://github.com/zeroweight-ai/ZeroTTS/tree/1cfc9267c0a13c6be2989c7df2deacfc399c2d6c) | CPU rồi GPU | Ưu tiên thử Việt. Code và trọng số MIT, codec Apache-2.0. ZeroBench-TTS có điều khoản riêng. WER 1,03% do tác giả dùng PhoWhisper chấm, chưa phải điểm nghe tự nhiên |
| [Kokoro-Vietnamese-Lite](https://github.com/loanhviet/kokoro-vietnamese-distill) | CPU | Tác giả công bố 9,2 MB, Apache-2.0 cho code và model. Kiểm tra chi tiết từ mượn và giọng vùng miền |
| [VoxCPM2](https://github.com/OpenBMB/VoxCPM) | GPU | 2B, 48 kHz, có Việt trong 30 tiếng. Công bố code và trọng số Apache-2.0. Thử lời kể dài, cùng người đọc qua nhiều cảnh |
| [MOSS-TTS v1.5](https://github.com/OpenMOSS/MOSS-TTS) | GPU | Có Việt trong bản 1.5, hỗ trợ điều khiển khoảng nghỉ, công bố Apache-2.0 cho model. Đo VRAM và độ ổn định |
| [VietVoice](https://github.com/nguyenvulebinh/VietVoice-TTS) | CPU/GPU theo cấu hình | Có nhãn Bắc, Trung, Nam. Repo MIT, kiểm giấy phép trọng số và từng giọng |
| [LEMAS-TTS](https://github.com/LEMAS-Project/LEMAS-TTS) | GPU | Có Việt, repo CC BY 4.0. Xác minh quyền checkpoint cụ thể |
| [Kani-TTS-Vie](https://github.com/pnnbao97/Kani-TTS-Vie) | GPU | Bản chuyên Việt. Repo Apache-2.0, cần đo tên riêng và thuật ngữ |
| [vietTTS](https://github.com/NTT123/vietTTS) | CPU/GPU | Mốc đối chứng tiếng Việt với HiFi-GAN. Chưa xác minh đầy đủ quyền tài sản |
| [Piper](https://github.com/OHF-Voice/piper1-gpl/blob/30dbae43de808be99772ec9b5563dde1b3cec483/docs/LICENSING.md) | CPU | Kiểm tra riêng từng MODEL_CARD. Gói VAIS medium của Sherpa dựa trên Lessac. VIVOS ghi CC BY-NC-SA, 25hours_single ghi Unknown. Không chọn cho kênh kiếm tiền |
| [V-TTS](https://github.com/tronghieuit/v-tts) và [Viet-TTS](https://github.com/dangvansam/viet-tts) | CPU/GPU | V-TTS CC BY-NC 4.0. Viet-TTS Apache cho mã, hạn chế phi thương mại với model và audio |
| [F5-TTS](https://github.com/SWivid/F5-TTS) và [bản tinh chỉnh Việt](https://github.com/nguyenthienhy/F5-TTS-Vietnamese) | GPU | Code gốc MIT, trọng số gốc CC BY-NC. Kiểm tra cả model nền trước khi dùng bản tinh chỉnh |
| [Fish Speech](https://github.com/fishaudio/fish-speech), [Higgs Audio](https://github.com/boson-ai/higgs-audio), [ChatTTS](https://github.com/2noise/ChatTTS) | GPU | Điều khoản cộng đồng hoặc nghiên cứu tùy bản. S2-Pro, Higgs v3 và ChatTTS không nằm trong cấu hình xuất bản |
| [Qwen3-TTS](https://github.com/QwenLM/Qwen3-TTS), [OpenVoice V2](https://github.com/myshell-ai/OpenVoice), [MeloTTS](https://github.com/myshell-ai/MeloTTS) | GPU hoặc CPU tùy engine | Có tiếng Anh. Danh sách ngôn ngữ bản gốc đã đọc không xác nhận tiếng Việt. Khác Qwen3-ASR |
| [Pocket TTS](https://github.com/kyutai-labs/pocket-tts), [NeuTTS Mini](https://github.com/neuphonic/neutts), [KittenTTS](https://github.com/KittenML/KittenTTS) | CPU | Đáng đo cho phản hồi Anh ngắn và thiết bị yếu. Chưa có cơ sở chọn làm giọng Việt |
| [XTTS v2](https://github.com/coqui-ai/TTS/blob/dev/docs/source/models/xtts.md), [Chatterbox](https://github.com/resemble-ai/chatterbox), [GPT-SoVITS](https://github.com/RVC-Boss/GPT-SoVITS) | GPU | Không dựa vào nhãn đa ngữ để suy tiếng Việt. Xác minh model và quyền giọng cụ thể. README Chatterbox ghi tình trạng lưu trữ |
| [Spark-TTS](https://github.com/SparkAudio/Spark-TTS), [Zonos](https://github.com/Zyphra/Zonos), [Bark](https://github.com/suno-ai/bark), [Dia2](https://github.com/nari-labs/dia2) | GPU | Đối chứng hội thoại tiếng Anh. Cần kiểm tra độ trung thành lời thoại trước khi dùng cho bài học |

### Quy trình quyết định bản dùng thật

1. Chọn tập mới có quyền sử dụng, cân bằng ba miền, câu ngắn, đoạn kể dài, số tiền, ngày tháng, tên, mã trộn Việt–Anh, tiếng ồn, khoảng lặng và micro điện thoại. Tách người nói giữa tập điều chỉnh và tập đánh giá. Không chép dữ liệu học viên vào Git.
2. Giữ nguyên tệp qua các model. Ghi CPU, GPU, số luồng, kiểu số, phiên bản model, thời gian nạp lần đầu, RAM/VRAM đỉnh. Đo nhiều lượt sau khởi động ở tải 1, 2 và 4, báo cả lỗi 429 và timeout. So WER, CER, chèn lời trên im lặng và trễ mốc phụ đề. Script hiện tính khoảng cách chỉnh sửa theo đơn vị cách nhau bằng khoảng trắng, giữ dấu Việt và chữ số. Chưa tính CER hay chuẩn hóa số thành chữ.
3. Thử TTS bằng cùng nội dung và mức âm lượng. Xáo thứ tự, giấu tên model, nghe chấm 1–5 cho độ rõ, tự nhiên và nhất quán. Ghi riêng lỗi mất từ, đồng âm, sai dấu, tiếng nổ và nhịp nghỉ. Lặp nhiều lần vì audio sinh lại có thể khác nhau. Không chọn bằng tần số lấy mẫu hoặc WER vòng kín.
4. Chỉ đổi provider khi vượt kiểm tra quyền và hơn bản hiện hành trên tiêu chí của từng ứng dụng. Khi chưa đạt, giữ bản cũ và không tự gửi bản ghi ra ngoài.

## Đo compact trên VPS ARM64

Ngày 01/01/2027, image ARM64 từ `3524b95` trên Oracle Linux 9, Podman rootless, giới hạn tiến trình trên hai lõi, 3 GiB RAM, một yêu cầu cùng lúc, một luồng suy luận. Đã đối chiếu SHA-256 của tám tệp compact. Dịch vụ chỉ nghe qua loopback. Chạy `xspeech smoke` một lượt với hai câu tự tạo, không tính thời gian khởi động.

| Ngôn ngữ | Giọng | Âm thanh (s) | Tổng hợp (s) | Nhận dạng (s) | Lỗi từ |
|---|---|---:|---:|---:|---:|
| Việt | dl-bich-tinh | 3,024 | 1,720 | 0,393 | 0/12 |
| Anh | dl-nora-grant | 4,944 | 2,403 | 0,344 | 0/11 |

Qua [adapter DHCB](../../examples/dhcb.mjs), gọi `generateAudio` rồi gửi MP3 vào `transcribeAudio`. Tiếng Việt mất 2.049 ms và 434 ms, tiếng Anh 2.398 ms và 341 ms. Hai câu đều được nhận dạng đúng khi bỏ qua dấu câu và chữ hoa. Truy vấn danh sách mô hình thiếu khóa trả HTTP 401. Lượt thử không dùng dữ liệu học viên. Mẫu quá nhỏ để ước lượng p95 hay độ chính xác trên giọng người thật.

### D-030 · Kiểm tra từ điển phát âm cục bộ, 01/01/2027

Đo qua HTTP cục bộ với DongLao F16, giọng `my-duyen` và `anna`, WAV tốc độ 1. Mỗi nhóm có bốn mục từ và mười mẫu câu. Mỗi câu tổng hợp ba lượt với cùng hạt ngẫu nhiên. Lượt đầu đọc nguyên văn khi tắt từ điển. Lượt thứ hai đọc cùng văn bản khi bật từ điển. Lượt đối chiếu đọc câu đã viết ra cách phát âm khi tắt từ điển.

| Nhóm | Trùng từng byte với lượt đối chiếu khi tắt | Khi bật |
|---|---:|---:|
| Tên địa danh viết liền, không dấu | 0/40 | 40/40 |
| Từ Anh trong câu Việt | 0/40 | 40/40 |
| Chữ viết tắt trong câu Anh | 0/40 | 40/40 |
| Số kèm đơn vị trong câu Việt | 40/40 | 40/40 |
| Từ Anh không có trong từ điển riêng | 40/40 | 40/40 |

Phép đo xác nhận cách thay văn bản, không chứng minh giọng tự nhiên hơn. Bộ chuẩn hóa sẵn có đã đọc được cả bốn đơn vị trong phép thử. Cần nghe duyệt từng mục và các ngữ cảnh dễ đọc nhầm trước khi bật. Kiểm thử trọng số trong `tests/weights.rs` đối chiếu thêm chuỗi âm vị trực tiếp cho mục từ riêng và giọng khác không có quy tắc.
