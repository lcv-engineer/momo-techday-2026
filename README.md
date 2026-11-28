# Thủ quỹ AI

Bài dự thi MoMo Tech Contest 2026. Agent lo trọn phần việc của người thủ quỹ trên tính năng Quỹ: đòi tiền, giữ giao kèo, chi minh bạch, chốt sổ công bằng. Đây là ví mô phỏng với dữ liệu tổng hợp, không kết nối hệ thống thật của MoMo hay ngân hàng nào.

- Ý tưởng: [idea-thu-quy-ai.md](idea-thu-quy-ai.md)
- Business: [business-logic-thu-quy-ai.md](business-logic-thu-quy-ai.md)
- Tech spec (bản nháp): [tech-spec-thu-quy-ai.md](tech-spec-thu-quy-ai.md)
- Sơ đồ kiến trúc, triển khai AWS và tech stack: [design-thu-quy-ai.md §A9](design-thu-quy-ai.md#a9-sơ-đồ-hệ-thống-tech-stack-và-giao-tiếp)
- Hệ thống AI agent (6 vai, Orchestrator, Guard): [ai-agents-thu-quy-ai.md](ai-agents-thu-quy-ai.md)
- Thể lệ cuộc thi: [momo-techday-2026-research.md](momo-techday-2026-research.md)

## Cấu trúc

```
crates/
  domain/   lõi nghiệp vụ, không có IO: Amount, sổ cái
  ai/       AI gateway: trait LlmClient (Claude API / Amazon Bedrock), structured output, timeout, câu mẫu dự phòng
  store/    truy cập Postgres dùng chung cho api và worker
  api/      HTTP API (Axum): sandbox nhóm 5 người, đồng hồ ảo, chuyển tiền
  worker/   chạy các việc theo lịch theo đồng hồ sandbox (chưa có việc nào)
migrations/ schema Postgres (sqlx)
web/        Next.js: màn demo
scripts/    smoke.sh: kịch bản E2E dùng cho CI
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
export DATABASE_URL=postgres://app:app@localhost:5432/thuquy
cargo run --bin api      # cổng 8080, tự chạy migration
cargo run --bin worker
cd web && npm install && npm run dev
```

`LLM_PROVIDER=none` (mặc định) không gọi LLM, mọi câu chữ dùng câu mẫu. Để bật Claude: `LLM_PROVIDER=anthropic` + `ANTHROPIC_API_KEY`, hoặc `LLM_PROVIDER=bedrock` với credential AWS.

## Kiểm thử

```bash
cargo test --workspace
bash scripts/smoke.sh http://localhost:8080
cd web && npm run lint && npm run build
```

## Dữ liệu (khai báo theo thể lệ)

- Mọi người dùng, giao dịch và tin nhắn đều là **dữ liệu tổng hợp**. Seed nằm trong `crates/api/src/routes/sandbox.rs`.
- Không dùng dữ liệu cá nhân thật. Tên người là tên tiếng Việt phổ biến được ghép ngẫu nhiên.

## Công nghệ, thư viện mã nguồn mở, công cụ AI

| Loại | Dùng |
|---|---|
| Backend | Rust, Axum, Tokio, SQLx, serde, schemars, reqwest, aws-sdk-bedrockruntime |
| Frontend | Next.js, React, Tailwind CSS (khởi tạo bằng `create-next-app`) |
| Hạ tầng | PostgreSQL, Docker, GitHub Actions, AWS (EC2, RDS, Bedrock, DynamoDB, S3, Lambda), Cloudflare (Tunnel, Turnstile, Workers, Access) |
| Mô hình AI trong sản phẩm | Claude (`claude-opus-5-5`) qua Amazon Bedrock / Claude API |
| Công cụ AI dùng khi phát triển | Claude Code (hỗ trợ viết code và tài liệu) |

Tài sản có sẵn trước cuộc thi: không có. Toàn bộ mã nguồn được viết trong thời gian thi.
