# X-Speech · 31/12/2026

## Hiện tại

Máy chủ giọng nói viết bằng Rust đã vào `main` qua PR 55, đổi tên từ X-STT-TTS sang X-Speech qua PR 60: một tệp chạy `xspeech`, ba cấu hình `compact` (mặc định), `bilingual`, `vi-cpu`. API, biến môi trường, tên mô hình và giọng giữ nguyên. Chưa triển khai production. Xgold nằm trong archive/xgold, không có thao tác CSDL.

Đã xóa mã Python. `xt.yaml`, CI, CodeQL và Dependabot đã chuyển sang Rust, chủ dự án duyệt ngày 31/12/2026.

## Bằng chứng

- [ADR 0018](docs/adr/0018-rust-server.md) có bảng đối chiếu với bản Python. [Phép đo mô hình](docs/research/models.md), [quyết định D-001 đến D-021](docs/autopilot/DECISIONS.md).
- `cargo test --features weights,accelerated`: 104 ca, 9 ca cần trọng số, phủ 100% dòng và 100% hàm trong `src/` (đo bằng cargo-llvm-cov, chưa đo theo nhánh). `cargo test` không cần trọng số.
- Schemathesis: 226 ca, không lỗi. Image chạy chỉ đọc, không mạng, không quyền.
- `bash scripts/dev-task.sh gate` xanh với bộ lệnh Rust, phủ 87% dòng khi không có trọng số (ngưỡng 85%). `cargo audit` sạch, có 6 mục miễn trừ kèm lý do trong `.cargo/audit.toml`.
- Quét image: 0 mục CRITICAL. Phần kiểm hằng tuần chạy tay ngày 31/12/2026 tại 51d5d0a xanh, gồm cài bằng `scripts/install-vps.sh` rồi nói, nghe thật với trọng số.
- `.github/rulesets/main.json` chép từ ruleset đang bật của `main`, GitHub không tự đọc tệp này.
- `xt.py blueprint-status BLUEPRINT.md --run` chạy lại lệnh bằng chứng của từng mục đã tick.

## Còn mở trước khi phục vụ thật

- Thử trên GPU thật. Đo tốc độ trên VPS ARM64 (CI đã dịch và chạy ca thử trên ARM64). Tích hợp thật trong DHCB, X-Studio với dữ liệu được phép.
- Người sửa `.env.example`: đổi `SPEECH_PROFILE` sang `compact`, bổ sung biến mới theo bảng trong README (BASE-CFG-003).
- Bỏ miễn trừ `zip` 2.6.1 khi `sherpa-onnx-sys` nâng lên `zip` 9.
- 8 mục MUST còn mở trong BLUEPRINT.md: bản Rust ghim đã cũ (BASE-DEP-003), ca thử với trọng số chưa chạy trong CI (BASE-GATE-005), hook tên commit chưa bật ở máy (BASE-REPO-005), `api-contract` chưa bắt buộc trong ruleset (PRF-API-001), `.env.example` (BASE-CFG-003), người duyệt và hạn của ngoại lệ lỗ hổng (BASE-DEP-004), bắt buộc người duyệt khi đổi cấu hình cổng (BASE-GATE-009), phát hành phiên bản (BASE-REPO-006). PR #43 là bản phát hành Xgold cũ, không dùng để phát hành máy chủ.

## Bàn giao 31/12/2026

Nhánh `claude/ci-gaps` xếp trên PR 61, mới có ghi chú này, chưa có mã. Merge PR 61 trước (CI xanh, lượt rà sạch), rồi `git merge origin/main` vào nhánh. Chủ dự án đã duyệt các việc sau ngày 31/12/2026:

1. **Rust 1.101.0 (BASE-DEP-003):** đổi `rust-toolchain.toml` từ 1.100.1. Cho Dockerfile kiểm `rustc --version` của image nền khớp bản ghim, nhớ thêm `rust-toolchain.toml` vào `.dockerignore`. Siết bước so phiên bản trong `checks.yml`, hiện cho lệch hai bản.
2. **Ca thử với trọng số (BASE-GATE-005):** thêm job hằng tuần chạy `xspeech models` cho ba cấu hình vào một thư mục, đặt `SPEECH_MODELS`, rồi `cargo test --locked --features weights --test weights`. Lệnh này chạy 8 ca. Ca thứ chín cần `--features accelerated` và `SPEECH_CT2_DIR` trỏ tới một Whisper dạng CTranslate2.
3. **Tên commit ở máy (BASE-REPO-005):** cho `.husky/commit-msg` dùng chung luật với `scripts/check-commits.sh`, bỏ phụ thuộc `archive/xgold/node_modules`, ghi `git config core.hooksPath .husky` vào CONTRIBUTING.
4. **Sáu ngoại lệ `zip` (BASE-DEP-004):** thêm mã CVE, lý do, người duyệt (chủ dự án) và hạn 31/03/2027 vào `.cargo/audit.toml`, kèm script báo đỏ khi quá hạn, chạy cạnh `cargo audit`. OSV ghi: 0429 là CVE-2026-115909, 0545 là CVE-2026-115906, 0548 là CVE-2026-115905. 0367, 0368, 0369 chỉ có mã GHSA.

Việc của chủ dự án: thêm `api-contract`, `commits`, `image-scan`, `licenses` vào ruleset của `main` rồi chép lại `.github/rulesets/main.json` (PRF-API-001), và sửa `.env.example` (BASE-CFG-003). Phát hành phiên bản (BASE-REPO-006) làm sau cùng.

Độ phủ 100% ở trên đo tại PR 55, chưa đo lại sau PR 56 và 58.
