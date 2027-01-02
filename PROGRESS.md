# X-Speech · 02/01/2027

## Đang làm

D-037 và D-038 · [Lớp dự đoán âm vị](examples/stt-quality/README.md) học trên đầu ra TinyASR cố định. Khai thác 1.548 cặp đúng–sai. D-038 thêm ròng 258 mẫu đúng trên 15.000, không tăng số nhầm ở bốn nhóm. Bộ gốc còn thiếu 311 mục từ đúng, WER 28,19% và rỗng 4,59%. Giữ b524ddd. Cần thêm ca chuyển vào bài ở tập phát triển và đánh giá độc lập.

D-035 và D-036 · [Đã đo 800 cặp gần âm](examples/stt-quality/README.md). Chỉ 55 đề xuất cần lọc trên 1.000 đoạn học. D-035 chặn mọi chuyển đổi vào bài, D-036 tăng ròng 198 mẫu đúng trên 15.000, thấp hơn D-032. Cả hai trượt cổng. Giữ b524ddd.

D-033 và D-034 · [Xếp hạng theo cặp](examples/stt-quality/README.md) đã đo ba chế độ. Conditional tăng ròng 595 mẫu đúng trên 15.000, WER gốc 25,90% và rỗng 3,92% nhưng thiếu 70 mục từ đúng, tăng nhầm vào bài. Giữ b524ddd.

D-032 · [Thử huấn luyện bộ chọn](examples/stt-quality/README.md) trên 2.000 từ tổng hợp riêng. Bộ 15.000 thêm ròng 239 mẫu đúng, ba nhóm đối chứng không tăng số nhầm vào bài. Bộ gốc chưa đạt ngưỡng, giữ b524ddd.

[Kế hoạch nâng chất lượng STT tiếng Anh](docs/autopilot/STT-QUALITY.md) dùng mốc b524ddd. PR #79–#83 đã vào `main` (#83 tại 63eebd1): sửa từ ngắn bị bỏ trống, bộ đo 15.000 mẫu, xếp hạng lại có bảo vệ và công cụ xuất giả thuyết. [Kết quả](examples/stt-quality/README.md) chưa đạt ngưỡng triển khai: bộ 10.000 mẫu chỉ thêm 35 mục từ đúng (cần 476), 461 mẫu rỗng. Các công cụ đo không bật trên máy chủ. Bước 4 đã đo sáu mô hình nhỏ (D-031): Moonshine base.en thêm ròng 431 mục từ đúng (cần 476), WER 28,43% (cần 26%), và mọi mô hình đo đối chứng đều tăng nhầm từ ngoài bài vào danh sách. Không ứng viên nào đạt, giữ b524ddd. Bước 5 chưa chạy vì không có ứng viên.

Máy chủ giọng nói viết bằng Rust đã vào `main` qua PR 55, đổi tên từ X-STT-TTS sang X-Speech qua PR 60: một tệp chạy `xspeech`, ba cấu hình `compact` (mặc định), `bilingual`, `vi-cpu`. API, biến môi trường, tên mô hình và giọng giữ nguyên. Đã nghiệm thu bản compact trên VPS ARM64. Xem GO-NO-GO.md và trạng thái triển khai thực tế trước khi chuyển lưu lượng. Xgold nằm trong archive/xgold, không có thao tác CSDL.

Theo [kế hoạch](docs/autopilot/PLAN.md), D-024 tách kiểm tra hợp đồng, phụ thuộc và cổng phát hành. OpenAPI có ví dụ theo giọng đang cài, Schemathesis đạt 242/242 ca và không còn cảnh báo với seed 1.

Đã xóa mã Python của máy chủ. `xt.yaml`, CI, CodeQL và Dependabot đã chuyển sang Rust, chủ dự án duyệt ngày 31/12/2026.

### Bằng chứng

- D-025 giữ Sherpa 1.13.8 với ZIP 9 khi dịch. Đã bỏ sáu miễn trừ ZIP 2, `cargo audit` đạt với 264 gói và 9/9 ca trọng số thật đạt.

- [ADR 0018](docs/adr/0018-rust-server.md) có bảng đối chiếu với bản Python. [Phép đo mô hình](docs/research/models.md), [quyết định D-001 đến D-024](docs/autopilot/DECISIONS.md).
- `cargo test --features weights,accelerated`: 119 ca sau D-023, 9 ca cần trọng số, phủ 97,91% vùng mã, 100% dòng và 100% hàm trong `src/` (đo bằng cargo-llvm-cov, chưa đo theo nhánh). `cargo test` không cần trọng số.
- Schemathesis tại PR #66: 225 ca, không lỗi. Image chạy chỉ đọc, không mạng, không quyền.
- `bash scripts/dev-task.sh gate` xanh với bộ lệnh Rust, phủ 90,28% dòng tại PR #66 khi không có trọng số (ngưỡng 85%). `cargo audit` sạch, có 6 mục miễn trừ kèm lý do trong `.cargo/audit.toml`.
- Quét image: 0 mục CRITICAL. Phần kiểm hằng tuần chạy tay ngày 31/12/2026 tại 51d5d0a xanh, gồm cài bằng `scripts/install-vps.sh` rồi nói, nghe thật với trọng số.
- `.github/rulesets/main.json` chép từ ruleset đang bật của `main`, GitHub không tự đọc tệp này.
- `xt.py blueprint-status BLUEPRINT.md --run` chạy lại lệnh bằng chứng của từng mục đã tick.

## Tiếp theo

- PR #90 đã vào `main` tại 9bc466d ngày 02/01/2027: CHANGELOG có mục 0.2.0, đã gỡ phần còn lại của mô hình tiếng Việt có trọng số cấm thương mại. DHCB miễn phí nhưng nhận donate, chỉ chọn mô hình và giọng có giấy phép cho dùng thương mại.
- Cảnh báo CodeQL số 26 đã đóng là báo nhầm (giới tính của giọng tổng hợp trong danh mục).
- Nhánh `release-please--branches--main--components--xgold` (753a63a) còn trên origin. Khung không cho phiên xóa, chủ dự án xóa nếu muốn.
- Đã cài cargo-deny 0.22.3 và chạy lại bằng chứng Blueprint ngày 02/01/2027. Tag v0.2.0 trên origin trỏ đúng 3524b95.
- STT giữ b524ddd, từ điển phát âm giữ tắt.
- PR #83–#88 đã vào `main` ngày 02/01/2027. Từ điển phát âm DongLao (D-030, #88) mặc định tắt. Cần nghe duyệt từng cách đọc trước khi bật trên máy đang chạy. Kiểm thử Python của `examples/stt-quality` đã chạy trong Gate và CI (#87).
- STT cần chủ dự án: giọng người học được phép dùng và quyết định có chấp nhận tăng nhầm vào danh sách ở chế độ chỉ hiển thị hay không. Chưa đo ARM64.
- Đã thử [GPU, DHCB và X-Studio](docs/ops/local-server.md) bằng câu tự tạo. Đã đo [compact trên VPS ARM64](docs/research/models.md) với câu tự tạo. Còn xác nhận trên dữ liệu ứng dụng được phép.
- BASE-CFG-003 đã có mẫu compact và kiểm thử khớp 18 biến của máy chủ.
- D-026 áp dụng riêng Rust. Bản ghim và tag v0.2.0 khớp stable 1.101.0 ngày 01/01/2027. Đã kiểm tag có chú thích v0.2.0 tại 3524b95 ở bản clone phát hành. Khi công bố, xác nhận lại SHA của tag trên GitHub.
- T-004 và T-005 đạt trên nhánh PR #72 tại 0896ddf. Hook .husky hoạt động ở bản clone này, scripts/test-ci-checks.sh trả 0. Cả commits và [weights](https://github.com/www-donghanhcungban-org/X-Speech/actions/runs/53090465879/job/164400569047) đều SUCCESS.

## Quyết định

D-023. `xspeech smoke` từ chối danh mục thiếu giọng và báo lỗi khi bị giới hạn yêu cầu. Bản CLI mới chạy với máy chủ compact cục bộ, cả hai câu mẫu đều có 0 lỗi từ. Chưa thay tệp chạy trong thư mục cài đặt.

## Bàn giao phiên

PR #67 đã vào main tại `395ac20`. PR #61 và #62 đã gộp. Đã thực hiện bốn thay đổi chủ dự án duyệt ngày 31/12/2026.

- BASE-DEP-003. Rust 1.101.0 khớp manifest stable và rustc trong image build. CI hằng tuần so cả bản vá. Theo [chính sách Rust](https://rust-lang.org/policies/security/) ngày 01/01/2027, chỉ stable mới nhất nhận bản vá trong các bản ổn định. Không có cam kết 90 ngày cho từng bản. Chủ dự án đã duyệt D-026. Đối chiếu lại tag ngay trước phát hành.
- BASE-GATE-005. Job hằng tuần và chạy tay tải ba cấu hình vào cùng thư mục. Chạy cục bộ `cargo test --locked --features weights --test weights -- --test-threads=1` đạt 8/8. Sherpa cảnh báo bỏ qua U+032A khi thử giọng. PR #72 đã bỏ điều kiện loại trừ pull_request. Đã chạy lại với `cargo test --locked --features weights,accelerated --test weights -- --test-threads=1` và thư mục CT2 riêng, đạt 9/9 trên CPU.
- BASE-REPO-005. Hook commit-msg dùng chung quy tắc với CI, cách bật trong CONTRIBUTING.md. Từng bản clone cần bật hook.
- BASE-DEP-004. Đã loại ZIP 2 khỏi Cargo.lock. Danh sách miễn trừ trống. CI tiếp tục kiểm tra hạn và kiểm toán trên PR và hằng tuần.

T-006 đạt ngày 01/01/2027. Sau khi PR #72 vào main tại ad8fb6d, đã áp dụng ruleset 22365306 của PR #71. GitHub xác nhận bắt buộc duyệt của chủ mã, hủy duyệt cũ khi diff đổi và đủ 14 kiểm tra, gồm api-contract, weights, commits, image-scan và licenses. CODEOWNERS có 0 lỗi. Job [api-contract](https://github.com/www-donghanhcungban-org/X-Speech/actions/runs/53100255922/job/164431450011) đã qua Redocly và oasdiff cho OpenAPI 3.1.0. PR #64 và #66 bổ sung kiểm thử. PR #65 chuyển sang tự xử lý qua `pr next` và `merge-check`, không bật auto-merge GitHub.

### Kiểm tra lại ngày 01/01/2027

- T-003 đạt trên `26cf5aa` của PR #69. Ba lượt liên tiếp `bash scripts/dev-task.sh test` cùng trả 0, gồm Rust và Schemathesis. Lệnh mặc định không dùng trọng số.
- T-007 đạt với `bash scripts/test-local.sh` và [phép thử bản cài cá nhân](docs/ops/local-server.md). Chưa thay tệp chạy của dịch vụ.
- T-009 đạt ngày 01/01/2027: `xt.py blueprint-status BLUEPRINT.md --run --strict` trả 0 khi PATH có cargo-deny 0.22.3. Thiếu công cụ này thì BASE-DEP-005 đỏ. T-004 đã ghi lại bằng chứng trong `.autopilot/evidence`. Lỗi guard với Gitleaks xem [FB-008](docs/xtemplates-feedback/FB-008.md).
