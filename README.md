# Thủ quỹ AI

> Bài dự thi **MoMo Tech Contest 2026** ("Imagine the Future Workspace: Human Centered, AI Powered"), chủ đề **Trợ lý AI** (trợ lý tài chính / thanh toán).

Thủ quỹ AI là một AI agent làm thay phần việc của **người thủ quỹ nhóm**, xây trên tính năng Quỹ của MoMo: đòi tiền, đối soát, chi minh bạch, chia bill, chốt sổ công bằng.

Đây là **ví mô phỏng với dữ liệu tổng hợp**, không kết nối hệ thống thật của MoMo hay ngân hàng nào.

## Vấn đề

Người Việt góp tiền chung rất thường xuyên: mừng cưới, quà sếp, họp lớp, đi du lịch. Người đứng ra thu là người khổ nhất:

- phải nhắc từng người, ngại đòi vì sợ mất lòng;
- phải dò sao kê xem ai đã đóng, đóng thiếu hay đóng trùng;
- một khoản chi mập mờ là cả nhóm nghi ngờ;
- sau chuyến đi lại ngồi cộng trừ ai ăn gì, ai ứng bao nhiêu.

MoMo đã có **Quỹ** để giữ tiền chung. Phần **làm việc** (nhắc, đối soát, giải trình, chia, tất toán) vẫn do người thủ quỹ tự làm bằng tay. Thủ quỹ AI lấp đúng phần đó.

## Sản phẩm làm gì

**Ví dụ chính: một chuyến đi Đà Lạt, từ lúc lên kèo tới lúc hoàn tiền dư.**

1. **Lên kèo bằng một câu:** "Nhóm 5 người đi Đà Lạt 3 ngày 2 đêm, budget 3tr/người, đi sau 3 tháng" → AI lên kế hoạch, code tính dự toán và mức góp mỗi tháng → cả nhóm vote.
2. **Góp tiền:** bằng ví MoMo, QR ngân hàng hoặc tiền mặt. Tiền mặt chỉ được tính khi người góp xác nhận.
3. **Nhắc riêng, khéo:** nhắc từng người chưa đóng, giọng hợp với dịp, đóng đủ thì tự ngừng. Không bao giờ nêu tên người chưa đóng trước cả nhóm.
4. **Người đang kẹt tiền:** được chia đợt hoặc lùi hạn một cách kín đáo. Agent không bao giờ tự mời vay.
5. **Chi minh bạch:** khoản chi kèm hóa đơn; khoản lớn phải cả nhóm biểu quyết.
6. **Trong chuyến:** chụp bill → AI đọc từng món → chia đều hoặc theo món. Ngoại lệ gõ ngay trong khung chat của Quỹ ("t với Bình uống bia thôi"); món nào không rõ thì agent hỏi lại.
7. **Tất toán:** mỗi người bấm "OK" hoặc "Sai chỗ này", rồi hoàn tiền dư và xem Trip Wrapped.

Các dịp khác (cưới, tang, sinh nhật) dùng chung lõi. Agent tự nhận ra dịp từ câu tạo quỹ và đổi giọng, đổi luật theo dịp. Ví dụ dịp tang: mọi tin nhắn phải được chủ quỹ duyệt trước khi gửi.

## AI hoạt động thế nào

Ba nguyên tắc không thương lượng:

1. **AI không chạm vào tiền.** AI chỉ trả JSON theo khuôn. Mọi việc làm đổi tiền đều đi qua *đề xuất → người bấm xác nhận → code thực thi đúng một lần*.
2. **Mọi con số do code tính.** Giá, dự toán, phần chia đều do code tính. Câu AI viết ra mà có con số không nằm trong dữ liệu đầu vào thì bị thay bằng câu mẫu.
3. **AI lỗi thì sản phẩm vẫn chạy.** Mỗi lần gọi AI có timeout riêng và câu mẫu dự phòng.

```mermaid
flowchart TB
  U["Tin nhắn người dùng"] --> O
  E["Sự kiện hệ thống<br/>job đến hạn · tiền vào · ảnh bill"] --> O
  O["Orchestrator (code)<br/>lưu câu trước khi gọi AI · chọn agent · nạp dữ liệu theo quyền"]
  O <--> DB[("Postgres<br/>bộ nhớ chung · ý định đang chờ")]
  O --> AG["6 agent<br/>mỗi agent gọi Claude 1 lần, trả JSON đúng khuôn, không có quyền ghi"]
  AG <--> LLM["Claude qua Anthropic API<br/>structured output · timeout theo từng route"]
  AG --> G["Guard (code)<br/>đúng khuôn · số tiền, ngày phải có trong đầu vào · quyền xem"]
  G -.->|AI lỗi| F["Câu mẫu dự phòng"]
  G --> PR["Proposal: đổi tiền<br/>người bấm xác nhận → code thực thi đúng 1 lần"]
  G --> MS["Tin nhắn, gợi ý: không đổi tiền<br/>gửi ngay; dịp tang chờ chủ quỹ duyệt"]
```

| Agent | Intent | Việc hẹp |
|---|---|---|
| **Router** | `intent.route` | Hiểu người dùng muốn gì (7 ý định cố định); không chắc thì hỏi lại |
| **Planner** | `trip.plan`, `plan.edit`, `trip.suggest` | Chọn hạng mục, không ghi giá; code tra giá |
| **Treasurer** | `reconcile.match`, `hardship.reply` | Khớp chuyển khoản; khoản "AI khớp" phải được chủ quỹ duyệt |
| **Bill** | `receipt.extract`, `bill.exception` | Đọc ảnh hóa đơn, chỉ đề xuất; mơ hồ thì hỏi lại trong nhóm |
| **Messenger** | `remind.compose`, `gift.suggest` | Viết lời nhắc; không nêu tên người chưa đóng |
| **Reporter** | `report.narrate`, `wrapped.caption` | Viết quanh số do code tính sẵn |

Chi tiết: [ai-agents-thu-quy-ai.md](ai-agents-thu-quy-ai.md).

## Kiến trúc

```mermaid
flowchart LR
  U["Người dùng<br/>web · điện thoại quét QR"] --> CF["Cloudflare<br/>Workers · Tunnel · Turnstile"]
  CF --> API["api (Rust/Axum)<br/>Orchestrator · 6 vai AI · Guard"]
  API --> DB[("Postgres<br/>sổ cái · tiền chỉ ở đây")]
  W["worker<br/>nhắc, hạn, việc theo lịch"] --> DB
  API --> LLM["Claude<br/>qua Anthropic API"]
  API --> AUX["DynamoDB · S3 · Lambda<br/>đếm tần suất · ảnh bill · đọc bill"]
```

- **Prod:** AWS `ap-southeast-2`. Một máy EC2 chạy Docker Compose (`api`, `worker`, `cloudflared`), Postgres trên RDS. Cloudflare (gói free) đứng phía trước, nên không phải mở cổng nào vào AWS.
- **Local:** cùng Docker Compose, một lệnh là chạy.
- Sơ đồ đầy đủ, sơ đồ triển khai AWS và cách các khối giao tiếp: [design-thu-quy-ai.md §A9](design-thu-quy-ai.md).

## Tech stack

| Loại | Dùng |
|---|---|
| Backend | Rust, Axum 0.8, Tokio, SQLx 0.8, serde, schemars, reqwest, aws-sdk-dynamodb |
| Frontend | Next.js 15.5, React 19.1, TypeScript 5, Tailwind CSS 4 (khởi tạo bằng `create-next-app`) |
| Dữ liệu | PostgreSQL 16 (prod: Amazon RDS), migration bằng SQLx |
| Hạ tầng | Docker, Docker Compose, GitHub Actions, AWS (EC2, RDS, DynamoDB, S3, Lambda, Secrets Manager), Cloudflare (Tunnel, Turnstile, Workers, Access) |
| Mô hình AI trong sản phẩm | Claude gọi thẳng Anthropic API (mặc định `claude-haiku-5-5`, đổi bằng `LLM_MODEL`); structured output |
| Kiểm thử | `cargo test`, proptest, clippy, `scripts/smoke.sh` |
| Công cụ AI dùng khi phát triển | Claude Code (hỗ trợ viết code và tài liệu) |

Tài sản có sẵn trước cuộc thi: không có. Toàn bộ mã nguồn được viết trong thời gian thi.

## Trạng thái

Đang xây dựng, hạn MVP là 02/12/2026.

**Đã có trong code:**
- sandbox nhóm 5 người và đồng hồ ảo;
- sổ cái ví;
- tạo quỹ qua đề xuất → xác nhận;
- góp từ ví và qua trang `/pay`;
- luật nghiệp vụ lõi (nghĩa vụ góp, dự toán, tất toán).

Các phần còn lại theo kế hoạch ở [tech-spec §10](tech-spec-thu-quy-ai.md).

## Tài liệu

- Ý tưởng: [idea-thu-quy-ai.md](idea-thu-quy-ai.md)
- Business (nguồn sự thật về nghiệp vụ): [business-logic-thu-quy-ai.md](business-logic-thu-quy-ai.md)
- Tech spec: [tech-spec-thu-quy-ai.md](tech-spec-thu-quy-ai.md)
- System design (kiến trúc, triển khai AWS, tech stack): [design-thu-quy-ai.md](design-thu-quy-ai.md)
- Hệ thống AI agent: [ai-agents-thu-quy-ai.md](ai-agents-thu-quy-ai.md)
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
│   │                            khớp mã, biểu quyết, ngưỡng, chia đợt,  │
│   │                            xác nhận, tất toán                      │
│   ├── ai/                      AI gateway, AI không có quyền ghi       │ Backend
│   │   ├── src/client.rs        LlmClient: gọi thẳng Anthropic API;     │ (Rust)
│   │   │                        LLM_PROVIDER=none: câu mẫu              │
│   │   ├── src/structured.rs    structured output: schema từ struct,    │
│   │   │                        timeout, lỗi/sai khuôn → câu mẫu        │
│   │   ├── src/router.rs        agent Router (intent.route, 8s)         │
│   │   ├── src/planner.rs       agent Planner (trip.plan), chỉ chọn mục │
│   │   ├── 4 agent (chưa code)  Treasurer, Bill, Messenger, Reporter    │
│   │   ├── Guard                domain::guard (số tiền phải có trong    │
│   │   │                        câu); điều phối nằm ở api/routes/agent  │
│   │   └── tests/fixtures/      bộ thử từng agent, chạy tay (chưa có)   │
│   ├── store/                   truy cập Postgres dùng chung            │
│   │   └── src/                 ledger, periods, votes, proposals,      │
│   │                            purchases, messages, jobs, llm,         │
│   │                            schedule (lịch giờ VN)                  │
│   ├── api/                     HTTP API (Axum)                         │
│   │   ├── src/routes/          mỗi nhóm route một file: trips, funds,  │
│   │   │                        payments, obligations, purchases, votes,│
│   │   │                        agent, pay, proposals                   │
│   │   └── src/rate_limit.rs    đếm tần suất bằng DynamoDB (/pay, AI)   │
│   └── worker/                  việc theo lịch (SKIP LOCKED)            │
│       └── src/jobs/            mỗi loại việc một file: remind, cash,   │
│                                period, lock, purchase; mod.rs chọn     │
│                                theo jobs.kind                          ┘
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

`LLM_PROVIDER=none` (mặc định) không gọi LLM, mọi câu chữ dùng câu mẫu. Để bật Claude: `LLM_PROVIDER=anthropic` + `ANTHROPIC_API_KEY`.

## Kiểm thử

```bash
cargo test --workspace
bash scripts/smoke.sh http://localhost:8080
cd web && npm run lint && npm run build
```

## Dữ liệu (khai báo theo thể lệ)

- Mọi người dùng, giao dịch và tin nhắn đều là **dữ liệu tổng hợp**. Seed nằm trong `crates/api/src/routes/sandbox.rs`.
- Không dùng dữ liệu cá nhân thật. Tên người là tên tiếng Việt phổ biến được ghép ngẫu nhiên.
