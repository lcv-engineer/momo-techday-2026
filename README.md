# Agent chuyển nhầm tiền

Bài dự thi MoMo Tech Contest 2026 (chủ đề Trợ lý AI + Chống lừa đảo). Đây là ví mô phỏng với dữ liệu tổng hợp, không kết nối hệ thống thật của MoMo hay ngân hàng nào.

- Ý tưởng: [idea-misdirected-transfer-agent.md](idea-misdirected-transfer-agent.md)
- Tech spec: [tech-spec-misdirected-transfer-agent.md](tech-spec-misdirected-transfer-agent.md)

## Cấu trúc

```
crates/
  domain/   lõi nghiệp vụ, không có IO: Amount, sổ cái, state machine hoàn trả, tín hiệu Hộ Vệ, chuỗi hash bằng chứng
            + CLI guardian-features cho DA
  ai/       AI gateway: trait LlmClient (Claude API / Amazon Bedrock), structured output, timeout, câu mẫu dự phòng
  store/    truy cập Postgres dùng chung cho api và worker
  api/      HTTP API (Axum)
  worker/   chạy nhắc T+24h, T+72h, chuyển hồ sơ T+7 ngày theo đồng hồ sandbox
migrations/ schema Postgres (sqlx)
web/        Next.js: hai điện thoại (người chuyển / người nhận) + bảng điều khiển demo
data/       Python, chạy offline: sinh dữ liệu tổng hợp, huấn luyện điểm Hộ Vệ, eval
scripts/    smoke.sh: kịch bản E2E dùng cho CI và canary
```

## Chạy local

Cần Docker:

```bash
cp .env.example .env
docker compose up --build
```

Mở <http://localhost:3000>, bấm **Bắt đầu demo**.

Không có Docker: cần Rust stable, Node 22, Postgres 16.

```bash
export DATABASE_URL=postgres://app:app@localhost:5432/chuyennham
cargo run --bin api      # cổng 8080, tự chạy migration
cargo run --bin worker
cd web && npm install && npm run dev
```

`LLM_PROVIDER=none` (mặc định) không gọi LLM, mọi câu chữ dùng câu mẫu. Để bật Claude: `LLM_PROVIDER=anthropic` + `ANTHROPIC_API_KEY`, hoặc `LLM_PROVIDER=bedrock` với credential AWS.

## Kiểm thử

```bash
cargo test --workspace
bash scripts/smoke.sh http://localhost:8080
cd data && pip install -r requirements.txt && pytest -q
cd web && npm run lint && npm run build
```

## Dữ liệu (khai báo theo thể lệ)

- Mọi người dùng, giao dịch và tin nhắn đều là **dữ liệu tổng hợp**. Script nằm trong `data/` và `crates/api/src/routes/sandbox.rs`, dùng seed cố định.
- Không dùng dữ liệu cá nhân thật. Tên người là tên tiếng Việt phổ biến được ghép ngẫu nhiên.

## Công nghệ, thư viện mã nguồn mở, công cụ AI

| Loại | Dùng |
|---|---|
| Backend | Rust, Axum, Tokio, SQLx, serde, schemars, strsim, deunicode, sha2, reqwest, aws-sdk-bedrockruntime |
| Frontend | Next.js, React, Tailwind CSS (khởi tạo bằng `create-next-app`) |
| Data | Python, NumPy, scikit-learn, pytest |
| Hạ tầng | PostgreSQL, Docker, GitHub Actions, AWS (ECS Fargate, RDS, S3) |
| Mô hình AI trong sản phẩm | Claude (`claude-opus-5-5`) qua Amazon Bedrock / Claude API |
| Công cụ AI dùng khi phát triển | Claude Code (hỗ trợ viết code và tài liệu) |

Tài sản có sẵn trước cuộc thi: không có. Toàn bộ mã nguồn được viết trong thời gian thi.
