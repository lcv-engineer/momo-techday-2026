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
momo-techday-2026/
├── README.md
├── Cargo.toml                   Rust workspace: 5 crate, dependency dùng chung
├── rustfmt.toml                 định dạng code (max_width 120)
├── docker-compose.yml           chạy local: db (Postgres 16), api, worker, web
├── Dockerfile                   image distroless cho api và worker
├── .env.example                 biến môi trường mẫu (LLM, AWS, Cloudflare); .env không commit
├── .github/workflows/ci.yml     CI: fmt, test, clippy, smoke test với Postgres
├── CLAUDE.md, .claude/          quy tắc và cấu hình cho Claude Code
│
├── crates/                                                              ┐
│   ├── domain/                  lõi nghiệp vụ, hàm thuần, không IO:     │
│   │                            tiền, sổ cái, nghĩa vụ góp, dự toán,    │
│   │                            khớp mã, biểu quyết, xác nhận, tất toán │
│   ├── ai/                      AI gateway, AI không có quyền ghi       │ Backend
│   │   ├── src/client.rs        LlmClient: Claude API / Bedrock /       │ (Rust)
│   │   │                        Disabled (LLM_PROVIDER=none: câu mẫu)   │
│   │   ├── src/structured.rs    structured output: schema từ struct,    │
│   │   │                        timeout, lỗi/sai khuôn → câu mẫu        │
│   │   ├── src/router.rs        agent Router (intent.route)             │
│   │   ├── src/planner.rs       agent Planner (trip.plan), chỉ chọn mục │
│   │   ├── 4 agent (chưa code)  Treasurer, Bill, Messenger, Reporter    │
│   │   ├── Guard                domain::guard (số tiền phải có trong    │
│   │   │                        câu); điều phối nằm ở api/routes/agent  │
│   │   └── tests/fixtures/      bộ thử từng agent, chạy tay (chưa có)   │
│   ├── store/                   truy cập Postgres dùng chung            │
│   │   └── src/                 ledger, periods, votes, messages, jobs, │
│   │                            schedule (lịch giờ VN), llm             │
│   ├── api/                     HTTP API (Axum)                         │
│   │   ├── src/routes/          mỗi nhóm route một file: trips, funds,  │
│   │   │                        payments, votes, agent, pay, proposals  │
│   │   └── src/rate_limit.rs    đếm tần suất bằng DynamoDB (/pay, AI)   │
│   └── worker/                  việc theo lịch (SKIP LOCKED)            │
│       └── src/jobs/            mỗi loại việc một file: remind, cash,   │
│                                period; mod.rs chọn theo jobs.kind      ┘
├── migrations/                  schema Postgres (sqlx), chạy khi api khởi động
│
├── web/                                                                 ┐
│   ├── src/app/                 Next.js App Router: màn demo            │ Frontend
│   ├── src/components/          khung điện thoại thành viên             │
│   ├── src/lib/api.ts           client gọi API, kiểu dữ liệu            │
│   └── src/lib/useAction.tsx    nút gọi API dùng chung                  ┘
│
├── scripts/smoke.sh             kịch bản E2E gọi API, dùng cho CI
├── scripts/staging.sh           staging: Compose + Cloudflare Quick Tunnel
│
├── idea-thu-quy-ai.md           ý tưởng: vấn đề, giải pháp              ┐
├── business-logic-thu-quy-ai.md luật nghiệp vụ (BL)                     │
├── tech-spec-thu-quy-ai.md      tech spec (TS): dữ liệu, API, lịch làm  │ Tài liệu
├── design-thu-quy-ai.md         kiến trúc, triển khai AWS + Cloudflare  │
├── ai-agents-thu-quy-ai.md      hệ thống 6 agent, Orchestrator, Guard   │
└── momo-techday-2026-research.md thể lệ cuộc thi                        ┘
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

Staging cho điện thoại thật mở `/pay` (Cloudflare Quick Tunnel, không cần tài khoản, địa chỉ đổi mỗi lần chạy):

```bash
bash scripts/staging.sh
docker compose -p thuquy-staging --profile staging down   # dừng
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
| Hạ tầng | PostgreSQL, Docker, GitHub Actions, AWS `ap-southeast-2` (EC2, RDS, DynamoDB, S3, Lambda), Cloudflare (Tunnel, Turnstile, Workers, Access) |
| Mô hình AI trong sản phẩm | Claude (`claude-haiku-5-5`) qua Claude API (code còn hỗ trợ Amazon Bedrock) |
| Công cụ AI dùng khi phát triển | Claude Code (hỗ trợ viết code và tài liệu) |

Tài sản có sẵn trước cuộc thi: không có. Toàn bộ mã nguồn được viết trong thời gian thi.
