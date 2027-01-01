# X-Speech · Hoàn thiện máy chủ cá nhân

Duyệt D-024. Phạm vi theo PROJECT.md, PROGRESS.md, BLUEPRINT.md và GO-NO-GO.md.
Rust 1.101.0, Linux CPU và CUDA tùy chọn. Chỉ dùng mẫu tự tạo. Giữ đường lui CPU và giọng VITS Việt.
Khi mở kế hoạch có sáu MUST. Không đánh dấu đạt bằng một lần chạy thay cho chính sách CI hoặc xác nhận của chủ dự án.
Không phát hành công khai, dùng dữ liệu thật hay thay quyền khi chưa được duyệt.

### Lát 1 — Hợp đồng và kiểm thử

- [x] `T-001` Kiểm thử yêu cầu nói theo danh mục động của máy chủ (files: docs/openapi.json, tests/contract.rs) — Gate: `bash scripts/contract-fuzz.sh`
- [x] `T-002` Loại ZIP 2 khỏi bản dịch Sherpa, xác minh mô hình và kiểm toán (files: Cargo.toml, Cargo.lock, vendor/, .cargo/audit.toml) — Gate: `cargo audit`
- [x] `T-003` Xác nhận lệnh kiểm thử ổn định ba lần cùng commit (files: PROGRESS.md) — Gate: `bash scripts/dev-task.sh test && bash scripts/dev-task.sh test && bash scripts/dev-task.sh test`

### Lát 2 — Cổng và máy đích

- [x] `T-004` BASE-REPO-005 bật hook bản clone và kiểm chứng commit-msg (files: BLUEPRINT.md) — Gate: `git config --get core.hooksPath | grep -Fx .husky && bash scripts/test-ci-checks.sh`
- [x] `T-005` BASE-GATE-005 kiểm thử đủ trọng số trên PR (files: .github/workflows/) — Gate: `gh pr checks --json name,state --jq ' .[] | select(.name=="weights") | .state' | grep -Fx SUCCESS`
- [x] `T-006` PRF-API-001 và BASE-GATE-009 bảo vệ hợp đồng và đường dẫn cổng (files: .github/rulesets/, .github/CODEOWNERS) — Gate: `gh api repos/{owner}/{repo}/rules/branches/main --jq 'any(.[]; .parameters.require_code_owner_review == true) and any(.[]; any(.parameters.required_status_checks[]?; .context == "api-contract"))' | grep -Fx true`
- [x] `T-007` Kiểm thử bản cài CPU và GPU tùy chọn trên máy cá nhân (files: docs/ops/local-server.md) — Gate: `bash scripts/test-local.sh`
- [x] `T-008` Đo trên VPS ARM64 được phép và xác nhận ứng dụng (files: docs/research/models.md) — Gate: `test "$(uname -m)" = aarch64 && xspeech smoke`
- [x] `T-009` BASE-DEP-003 đối chiếu chính sách Rust và tiêu chí 90 ngày (files: BLUEPRINT.md) — Gate: `python3 .xtemplates/scripts/xt.py blueprint-status BLUEPRINT.md --run --strict`
- [x] `T-010` BASE-REPO-006 chỉ gắn tag sau duyệt phát hành, kiểm lại GO/NO-GO (files: GO-NO-GO.md) — Gate: `python3 .xtemplates/scripts/xt.py blueprint-status BLUEPRINT.md --strict`
