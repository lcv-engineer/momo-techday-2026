# System Design: Thủ quỹ AI

Bản thiết kế hệ thống: một phần tổng thể (high level) và một phần chi tiết cho từng hệ thống con. Nguồn: `tech-spec-thu-quy-ai.md` (gọi tắt **TS**), `business-logic-thu-quy-ai.md` (**BL**) và code trên nhánh `docs/learnharness-patterns` đọc ngày 28/11/2026.

Nhãn:
- **[Code]** đã có trong code.
- **[Spec]** đã chốt trong TS/BL, chưa code.
- **[Đề xuất]** thiết kế mới trong file này, team chưa chốt.

Mỗi hệ thống con có hai tầng: **MVP** (làm tới 02/12) và **Khi scale** (sau MVP, không làm bây giờ).

---

## Phần A. Thiết kế tổng thể

### A1. Bối cảnh

```mermaid
flowchart LR
  OWNER["Chủ quỹ"] --> SYS["Thủ quỹ AI"]
  MEM["Thành viên"] --> SYS
  JUDGE["Giám khảo (điện thoại thật)"] -->|QR| SYS
  SYS -->|structured output| LLM["Claude (API hoặc Bedrock)"]
  SYS -.->|MVP: giả lập| WALLET["Ví, Quỹ, ngân hàng, Ví Trả Sau"]
```

- MVP: mọi thứ về tiền là **ví mô phỏng** trong Postgres. Không gọi hệ thống MoMo thật (TS §0 "Giả lập").
- Khi scale: ví và Quỹ MoMo là nguồn sự thật về tiền. Thủ quỹ AI chỉ gửi lệnh và đối soát. **[Đề xuất]**; MoMo có API nội bộ cho việc này hay không thì **chưa xác nhận**.

### A2. Các khối (container)

| Khối | Công nghệ | Trạng thái |
|---|---|---|
| `web` | Next.js (`web/`) | **[Code]** khung `Phone`, trang 5 ví, nút tua giờ |
| `api` | Rust, Axum (`crates/api`) | **[Code]** `/healthz`, `/sandbox`, `/sandbox/clock`, `/me`, `/transfers` |
| `worker` | Rust, Tokio (`crates/worker`) | **[Code]** vòng lặp 5 giây, `tick` trả `Ok(0)` |
| `domain` | Rust, hàm thuần (`crates/domain`) | **[Code]** `money`, `ledger` |
| `ai` | Rust (`crates/ai`) | **[Code]** `LlmClient` (Anthropic HTTP, Bedrock, Disabled), `call_structured` |
| `store` | Rust, SQLx (`crates/store`) | **[Code]** `connect`, `migrate`, `sim_now`, `balance`, `execute_transfer`, `log_llm_call` |
| Postgres 16 | `docker-compose.yml` | **[Code]** migration `0001` |

`api` và `worker` là hai tiến trình riêng, dùng chung `domain`, `ai`, `store` và một DB. Ngoài DB, chúng không giao tiếp với nhau.

### A3. Hệ thống con

`api` chia thành các hệ thống con theo nghiệp vụ. Chúng là module trong cùng một binary, không phải service riêng.

| # | Hệ thống con | Việc chính | Ghi vào bảng |
|---|---|---|---|
| B1 | Agent + AI gateway | Câu nói → intent → proposal → thẻ xác nhận | `messages` (agent), `proposals`, `llm_calls` |
| B2 | Sổ cái + ví mô phỏng | Chuyển tiền giữa các tài khoản, đồng hồ ảo | `accounts`, `transactions`, `ledger_entries`, `sandbox_sessions` |
| B3 | Quỹ + góp + đối soát | Quỹ, thành viên, kỳ, nghĩa vụ, khớp tiền, tiền mặt, chia đợt | `funds`, `fund_members`, `periods`, `obligations`, `payments` |
| B4 | Chuyến đi | Pha, kế hoạch, dự toán, danh mục giả lập, mua dịch vụ, giao kèo | `trips`, `plan_items`, `service_catalog`, `price_estimates`, `trip_options` |
| B5 | Chi + bill | Khoản chi, hóa đơn, chia bill, ngoại lệ, quẹt chung, ngân sách sống | `expenses`, `expense_present`, `expense_items`, `item_claims`, `expense_exceptions`, `receipts` |
| B6 | Biểu quyết + ngưỡng | Vote, ngưỡng, Quỹ minh bạch, chi gấp | `votes`, `ballots` |
| B7 | Tất toán + báo cáo | Số dư, xác nhận, trả tiền, tiền dư, báo cáo, Wrapped | `settlement_confirms` |
| B8 | Nhắn tin + thông báo | Tin riêng, tin nhóm, thẻ, feed, giờ yên, duyệt tin dịp tang | `messages` |
| B9 | Lịch hẹn (worker) | Các việc theo đồng hồ ảo | `jobs` |
| B10 | Giả lập bên ngoài | `/pay`, `/shop`, `/sim/bank-transfer`, Ví Trả Sau | qua B2, B3, B5 |
| B11 | Web | Bảng demo, điện thoại, các màn | — |
| B12 | Dữ liệu + eval | Seed, bill demo, bộ thử AI, số liệu | `service_catalog`, `price_estimates` (seed), `crates/ai/tests/fixtures/` |
| B13 | Nền tảng (DevOps) | Docker, CI, deploy, cấu hình, log | — |

Bảng nào có hệ thống con nào ghi vào thì lấy theo TS §4 **[Spec]**. Quy tắc: **mỗi bảng chỉ có một hệ thống con được ghi**, các hệ thống con khác chỉ đọc hoặc gọi hàm của nó **[Đề xuất]**. Ví dụ: B7 không tự cập nhật `payments`; nó gọi hàm của B3.

### A4. Ba nguyên tắc định hình kiến trúc

1. **LLM không chạm vào tiền.** Mọi việc làm thay đổi tiền đi theo đường `proposal` → người bấm xác nhận → code thực thi trong một transaction (TS §0 nguyên tắc 1, BL §10) **[Spec]**. Crate `ai` không có tool nào ghi dữ liệu (`crates/ai/src/lib.rs`) **[Code]**.
2. **Mọi con số do code tính.** LLM chỉ viết câu bao quanh. Chữ số nào trong câu LLM viết mà không có trong đầu vào thì bỏ câu đó, dùng câu mẫu **[Spec]**.
3. **LLM lỗi thì demo vẫn chạy.** `call_structured` trả về `fallback()` khi timeout, lỗi kết nối hoặc JSON sai schema **[Code]**.

### A5. Ba luồng xuyên hệ thống

**Luồng 1: một lượt nói chuyện với agent** (B1 → B3/B4/B5 → B2) **[Spec, TS §5]**
```
POST /agent/message
  → lưu câu vào messages (channel 'agent'); lưu lỗi → 500, không gọi LLM
  → ai::intent_route → {intent, params, missing[]}
  → missing không rỗng → hỏi lại (tối đa 2 lần)
  → đủ thông tin → hệ thống con phụ trách dựng proposal (số do domain tính) → thẻ xác nhận
POST /proposals/:id/confirm
  → SELECT … FOR UPDATE; status ≠ pending → 409
  → hệ thống con phụ trách thực thi trong một transaction
```

**Luồng 2: tiền vào quỹ** (B10 → B3 → B2)
- Góp từ ví: `execute_transfer` từ ví thành viên sang tài khoản `fund` **[Code + Spec]**.
- Chuyển khoản ngân hàng giả lập (`/pay/:code`, `/sim/bank-transfer`): tạo `payments`, Reconciler khớp theo `pay_code`; không khớp được thì gọi `reconcile.match`; vẫn không chắc thì vào hộp "chưa rõ" **[Spec]**.
- Tiền mặt: chỉ là một dòng `payments` có `cash_state = pending`; được tính khi chính người góp xác nhận **[Spec]**.

**Luồng 3: thời gian** (B9 → mọi hệ thống con)
- Mỗi sandbox có `clock_offset_s`; `sim_now(offset)` là "bây giờ" của sandbox đó **[Code]**.
- Tua giờ chỉ đổi `clock_offset_s`. Ở nhịp kế tiếp, worker chạy hết các `jobs` có `run_at_sim <= sim_now` **[Spec]**.

### A6. Ranh giới tin cậy

| Đầu vào | Mức tin | Xử lý |
|---|---|---|
| Header `X-Acting-User` | Chỉ tin trong sandbox | Kiểm tra user thuộc sandbox **[Code, `ctx.rs`]**; kiểm tra là thành viên quỹ **[Spec]** |
| Memo chuyển khoản, tin nhắn, ảnh bill | Không tin | Là dữ liệu, không phải lệnh; chỉ đi vào trường dữ liệu của prompt **[Spec]** |
| Đầu ra LLM | Không tin | Parse theo schema; số tiền không bao giờ lấy từ đây **[Code + Spec]** |
| `/pay`, `/shop` (không đăng nhập) | Không tin | Mã ngẫu nhiên ≥ 16 ký tự, hết hạn cùng sandbox, 30 request/phút **[Spec]** |

### A7. Kiến trúc đích khi scale **[Đề xuất]**

| Điểm | MVP | Khi scale |
|---|---|---|
| Nguồn sự thật về tiền | Sổ cái trong Postgres | Ví và Quỹ MoMo; sổ cái của mình chỉ là bản chiếu để đối soát |
| Cách triển khai | Một `api` + một `worker` | Tách Agent service (không có quyền ra lệnh tiền) và Fund core (quyền ra lệnh tiền duy nhất) |
| Lịch hẹn | Bảng `jobs` + polling | Workflow engine có timer bền (ví dụ Temporal); mỗi quỹ hoặc chuyến đi là một workflow |
| Sự kiện | Gọi hàm trực tiếp | Transactional outbox → Kafka → các consumer idempotent |
| Màn hình | Polling 1,5 giây | Push hoặc SSE |
| Dữ liệu | Một Postgres | Partition hoặc Citus theo `fund_id`; ảnh hóa đơn ở object storage |

**Ba đường nối nên làm ngay trong MVP** để sau này tách ra không phải viết lại:
1. Mọi lệnh tiền đi qua một hàm duy nhất, nhận idempotency key là `proposal.id` (xem B2).
2. Job đặt sau một trait `Scheduler` (xem B9).
3. Cấu hình route LLM (timeout, effort, câu mẫu) nằm ở một chỗ (xem B1).

### A8. Hạ tầng: AWS + Cloudflare **[Spec, TS §13]**

- Chạy khoảng 1 tháng, ngân sách $100 credit AWS, nhưng phải cho giám khảo thấy scale được (TS §13).
- Prod: một máy EC2 chạy Docker Compose (`api`, `worker`, `cloudflared`); Postgres trên RDS, chỉ RDS giữ tiền. Không dùng ALB, không dùng NAT gateway. Staging chạy local.
- DynamoDB đếm tần suất cho `/pay` và hạn mức AI (có TTL). S3 giữ ảnh hóa đơn. Lambda đọc bill bất đồng bộ: đọc ảnh từ S3, gọi Claude, ghi kết quả vào DynamoDB để `worker` chép về Postgres (TS §13).
- AWS vùng `ap-southeast-2` (Sydney): SCP của Organization chỉ cho dùng vùng này (kiểm 29/11, TS §13).
- Claude gọi thẳng Anthropic API (B1), không qua Bedrock: tài khoản AWS chưa gọi được Claude trên Bedrock (kiểm 29/11, TS §13).
- Cloudflare đứng phía trước, chỉ dùng gói free:
  - Tunnel: mở `api` prod thay cho ALB, mở staging local, cho điện thoại thật mở `/pay` (B10, B13).
  - Turnstile: chống spam `/pay`, `/shop` (B10).
  - Workers: host web (B11).
  - Zero Trust Access: khóa bảng giả lập (B13).
  - AI Gateway: tạm không dùng; muốn dùng thì `AnthropicHttp` phải đọc `base_url` từ env (TS §13).

**Lịch hẹn: giữ bảng `jobs`.** Hệ thống chỉ cần chạy khoảng 1 tháng, và bảng `jobs` là thứ duy nhất chạy được với đồng hồ ảo của demo, nên bản chạy không dùng workflow engine. Bảng dưới là đường scale trình bày với giám khảo: đổi bản cài đặt của trait `Scheduler`, không đổi logic. Giá tra ngày 28/11/2026.

| Lựa chọn | Chi phí | Hợp với backend Rust? |
|---|---|---|
| Bảng `jobs` (MVP) | $0, chạy trong Postgres sẵn có | Có |
| Temporal tự host | Không có phí bản quyền theo các nguồn đã đọc; trả tiền máy, DB và công vận hành | Chưa kiểm Temporal có Rust SDK chính thức hay không |
| Temporal Cloud | Không có gói free lâu dài; trả theo dùng, từ $50 / 1 triệu action; có credit cho startup (số tiền mỗi nguồn ghi một khác) | Như trên |
| Cloudflare Workflows (Workers Free) | 3.000 step/ngày, 100 instance chạy cùng lúc, `sleep` tối đa 365 ngày, 10 ms CPU mỗi step. Chưa xác nhận đã bắt đầu tính phí step hay chưa | Workflow chạy trên Workers (không phải Rust), gọi `api` qua HTTP; free chỉ cho 50 subrequest ra ngoài mỗi lần chạy |
| Cloudflare Workflows (Workers Paid) | Tối thiểu $5/tháng | Như trên |

Trait `Scheduler` (B9) giữ cho việc đổi sau này không đụng logic nghiệp vụ.

### A9. Sơ đồ hệ thống, tech stack và giao tiếp

Bản vẽ tay có thể kéo thả: [bảng system design](https://claude.ai/artifact/92aU4DstdkjpUpYPD4Kwha) (riêng tư, cần được chia sẻ mới mở được). Sơ đồ dưới là cùng nội dung, viết bằng mermaid để xem được ngay trên GitHub.

Nhãn mũi tên: **A** = lượt agent, **M** = tiền, **T** = thời gian, **E** = dữ liệu và eval. Nét đứt = bên ngoài hệ thống.

```mermaid
flowchart TB
  subgraph IN["KÊNH VÀO · B10 + B11"]
    WEB["Web · Next.js<br/>bảng demo · 5 điện thoại · đọc feed mỗi 1,5s"]
    PAY["/pay · /shop<br/>điện thoại thật quét QR"]
    SIM["Bảng giả lập<br/>tua giờ · CK ngân hàng"]
  end
  subgraph AG["AGENT + AI GATEWAY · B1"]
    AGENT["Agent<br/>lưu câu → intent → proposal<br/>confirm 1 lần, lần 2 → 409"]
    GW["AI gateway<br/>call_structured · timeout · câu mẫu"]
  end
  CLAUDE["Claude qua Anthropic API<br/>chỉ trả JSON"]
  subgraph DATA["DỮ LIỆU + EVAL · B12"]
    SEED["Seed Đà Lạt → dự toán 13.750.000đ"]
    BILL["Bill demo · ảnh + JSON bóc sẵn"]
    EVAL["Bộ thử · 30 · 20 · 20 · 15 ca"]
  end
  subgraph BIZ["NGHIỆP VỤ · B3–B7 · domain thuần, có test"]
    B3["B3 Quỹ + góp<br/>nghĩa vụ · đối soát · tiền mặt có xác nhận"]
    B4["B4 Chuyến đi<br/>kế hoạch · dự toán · giá từ seed"]
    B5["B5 Chi + bill<br/>đọc bill · chia đều / theo món"]
    B6["B6 Biểu quyết<br/>ngưỡng · im lặng → thông qua"]
    B7["B7 Tất toán<br/>OK / Sai chỗ này · Σ số dư = tiền quỹ"]
  end
  subgraph CORE["NỀN · B2 + B8 + B9"]
    LEDGER["B2 Sổ cái<br/>execute_transfer idempotent · sim_now"]
    MSG["B8 Nhắn tin<br/>tin riêng · nhóm · giờ yên"]
    WORKER["B9 Worker<br/>13 loại job · SKIP LOCKED"]
  end
  PG[("Postgres 16 (prod: RDS)<br/>0001 + 0002 · ảnh: S3 ở prod, bytea ≤ 2 MB ở local")]

  WEB -->|A1 nhắn agent| AGENT
  AGENT --> GW
  GW -.->|structured output| CLAUDE
  AGENT -->|A2 proposal → xác nhận → thực thi| BIZ
  PAY -->|M1 góp QR · CK giả lập| B3
  B3 -->|M2 execute_transfer| LEDGER
  WORKER -->|T1 job đến hạn| BIZ
  WORKER --> MSG
  SEED -->|E1 seed SQL| PG
  EVAL -->|E2 chấm từng route| GW
  BIZ --> PG
  CORE --> PG
```

Sáu vai agent (Router, Planner, Treasurer, Bill, Messenger, Reporter) nằm trong khối Agent + AI gateway ở trên; sơ đồ riêng ở [ai-agents-thu-quy-ai.md §3](ai-agents-thu-quy-ai.md).

**Sơ đồ triển khai prod (AWS `ap-southeast-2` + Cloudflare free + Anthropic API)** (theo TS §13):

```mermaid
flowchart LR
  USER["Giám khảo<br/>trình duyệt · điện thoại thật"]
  subgraph CF["Cloudflare (gói free)"]
    WK["Workers<br/>web Next.js (OpenNext)"]
    TS["Turnstile<br/>/pay · /shop"]
    ACC["Access<br/>khóa bảng giả lập"]
    TUN["Tunnel"]
  end
  CL["Anthropic API<br/>Claude Haiku 5.5"]
  subgraph AWS["AWS ap-southeast-2"]
    subgraph EC2["EC2 · Docker Compose · không mở cổng vào"]
      API["api (Axum)<br/>orchestrator · 6 vai agent · Guard"]
      WRK["worker<br/>job theo lịch · SKIP LOCKED"]
      CFD["cloudflared"]
    end
    RDS[("RDS Postgres<br/>db.t4g.micro · tiền chỉ ở đây<br/>sao lưu 7 ngày")]
    DDB["DynamoDB<br/>đếm tần suất · hạn mức AI<br/>kết quả đọc bill (TTL)"]
    S3["S3<br/>ảnh hóa đơn"]
    LBD["Lambda (Rust)<br/>đọc bill bất đồng bộ"]
    SM["Secrets Manager"]
  end

  USER --> WK
  USER --> TS
  WK --> TUN
  TS --> TUN
  ACC --> TUN
  TUN --> CFD --> API
  API --> RDS
  WRK --> RDS
  API --> CL
  API --> DDB
  API -->|PutObject| S3
  API -->|Invoke Event| LBD
  LBD --> S3
  LBD -.->|chưa chốt| CL
  LBD --> DDB
  WRK -->|chép kết quả bill| DDB
  API -.->|DATABASE_URL| SM
```

- EC2 và Lambda dùng IAM role, không có key dài hạn. RDS không mở ra internet.
- Một máy EC2: máy chết thì app dừng, chấp nhận vì chạy khoảng 1 tháng. Đường scale ở A7.
- Staging: cùng Docker Compose chạy local, mở ra ngoài bằng Tunnel.
- **Đã chốt 30/11:** Lambda đọc `ANTHROPIC_API_KEY` từ secret `thuquy/prod` (Secrets Manager). **Chưa kiểm:** OpenNext có chạy với Next.js 15.5.4 không. Lambda nằm trong thứ tự cắt (TS §10): cắt thì `api` gọi `receipt.extract` trực tiếp, ảnh lưu `bytea`.

**Tech stack** (phiên bản đọc từ `Cargo.toml` và `web/package.json` ngày 28/11):

| Tầng | Công nghệ |
|---|---|
| Backend | Rust · Axum 0.8 · Tokio · SQLx 0.8 · tower-http 0.6 |
| AI | Claude qua Anthropic API (reqwest 0.12) · schemars 1 · Bedrock (`aws-sdk-bedrockruntime`) còn trong code nhưng chưa dùng được |
| Model | Theo `LLM_MODEL` (`claude-haiku-5-5`) · effort low / medium |
| Dữ liệu | PostgreSQL 16 · migration bằng SQLx |
| Frontend | Next.js 15.5.4 · React 19.1 · TypeScript 5 · Tailwind 4 |
| Test | `cargo test` · proptest · clippy · `scripts/smoke.sh` (curl + jq) |
| Hạ tầng | Docker distroless · Docker Compose · GitHub Actions |
| Deploy | Prod: AWS EC2 (Docker Compose) + RDS ($100 credit) · staging: local · web: Cloudflare Workers |
| AWS khác | DynamoDB (đếm tần suất, TTL) · S3 (ảnh hóa đơn) · Lambda viết bằng Rust, dùng lại crate `ai` (đọc bill bất đồng bộ) · Secrets Manager · IAM role cho EC2 và Lambda |
| Cloudflare | Tunnel (thay ALB) · Turnstile · Workers · Access (gói free) |

**Giao tiếp giữa các khối:**

| Từ → đến | Cách | Ghi chú |
|---|---|---|
| Web → api | HTTP JSON; web chạy trên Cloudflare Workers | Bearer token sandbox + `X-Acting-User` |
| api → Web | Web gọi `GET /funds/:id/feed` mỗi 1,5 giây | Không dùng WebSocket |
| Điện thoại thật → `/pay`, `/shop` | HTTP qua Cloudflare; Tunnel khi demo local | Turnstile + 30 request/phút; mã ≥ 16 ký tự |
| api ↔ Postgres | SQLx, transaction | `confirm` khóa dòng bằng `FOR UPDATE` |
| worker ↔ Postgres | SQLx, `SKIP LOCKED` | api và worker không gọi nhau |
| api → Claude | Anthropic API, HTTPS `POST /v1/messages` | `LLM_PROVIDER=anthropic`; trả ngoài credit AWS |
| api → Bedrock | InvokeModel (AWS SDK, ký SigV4) | Chưa dùng: tài khoản chưa gọi được Claude (TS §13) |
| Hệ thống con ↔ hệ thống con | Gọi hàm Rust trong cùng binary | Mỗi bảng chỉ một chủ ghi |

**Claude trong sản phẩm:**
- Mỗi lượt chỉ một lần gọi structured output, không có vòng tool-use.
- `output_config.format` = JSON schema sinh từ struct Rust.
- Timeout theo từng route. Lỗi, refusal hay JSON sai đều chuyển sang câu mẫu.
- Số tiền không bao giờ lấy từ LLM.
- `receipt.extract` cần gửi ảnh, nhưng client chưa hỗ trợ.

**Claude Code skills khi làm** (theo `CLAUDE.md`):
- `core:no-hallucination`
- `core:ponytail`
- `core:security-audit`
- `core:git-account`
- `core:branch-and-run-local`
- `claude-api`: dùng khi viết code gọi Claude

---

## Phần B. Thiết kế từng hệ thống con

Khung chung cho mỗi hệ thống con: Trách nhiệm · Giao diện · Dữ liệu · Luồng hoặc trạng thái · Bất biến · Lỗi · Khi scale.

### B1. Agent + AI gateway

**Trách nhiệm:** hiểu câu người dùng, dựng proposal, viết câu chữ. Không bao giờ ra lệnh tiền.

**Giao diện**
- HTTP: `POST /agent/message`, `POST /proposals/:id/confirm | /cancel` **[Spec]**.
- Rust: `ai::call_structured<T>(client, system, user, max_tokens, effort, timeout, fallback) -> Outcome<T>` **[Code]**. `Outcome` gồm `value`, `fallback_used`, `latency_ms`, `error`.
- Schema đầu ra sinh từ struct Rust bằng `schemars` (`schema_of::<T>()`) **[Code]**.

**Danh sách route** (TS §5) **[Spec]**: `intent.route` (8s), `trip.plan` (10s), `plan.edit` (5s), `trip.suggest` (8s), `remind.compose` (3s), `reconcile.match` (3s), `receipt.extract` (10s), `bill.exception` (4s), `hardship.reply` (3s), `report.narrate` (5s), `wrapped.caption` (5s), `gift.suggest` (P1, 5s).

**Hợp đồng route** **[Đề xuất, chờ chốt]**. Mỗi route có 4 phần:

| Phần | Ở đâu |
|---|---|
| Schema đầu ra (struct Rust) | `crates/ai/src/routes/<route>.rs` |
| Prompt hệ thống | file trong repo nạp lúc khởi động (hướng a), hoặc hằng số Rust (hướng b) |
| Câu mẫu dự phòng | cùng chỗ với prompt |
| Ca thử | `crates/ai/tests/fixtures/` **[Spec]** |

Schema phải là struct Rust, vì `call_structured` sinh schema từ kiểu `T` **[Code]**.

**Dữ liệu:** `messages` (channel `agent`), `proposals(id, session_id, fund_id, user_id, intent, payload, status pending|confirmed|cancelled)`, `llm_calls` (+ `request`, `response` khi `LLM_CAPTURE=1`) **[Spec]**.

**Trạng thái của proposal** **[Spec]**
```
pending ──confirm (đúng user_id, FOR UPDATE)──▶ confirmed
   └────cancel────────────────────────────────▶ cancelled
confirm/cancel khi status ≠ pending → 409
```

**Bất biến**
- `proposal.payload` chỉ chứa số do `domain` tính; không có trường nào chép từ đầu ra LLM mà chưa qua kiểm tra.
- `proposal.user_id` phải là người gọi `confirm` **[Spec, TS §11]**.
- Một proposal chỉ thực thi đúng một lần **[Spec]**.

**Lỗi**
- LLM lỗi → câu mẫu; `fallback_used = true` được ghi vào `llm_calls` **[Code]**.
- Lưu dữ liệu lỗi → trả lỗi thật cho client, không che bằng câu mẫu **[Spec]**.
- Hạn mức: 200 lần gọi mỗi sandbox mỗi giờ; quá thì dùng câu mẫu **[Spec]**.
- `LlmError` hiện có các loại: `Disabled`, `Transport`, `Refusal`, `NoText`, `BadJson`, `Timeout` **[Code]**.

**Khi scale** **[Đề xuất]**
- Agent thành service riêng, không giữ trạng thái, không có quyền gọi lệnh tiền.
- LLM gateway có circuit breaker, hạn mức theo người, ngân sách chi phí, prompt cache, prompt có version.
- Lời nhắc sinh sẵn theo (dịp × lần nhắc) để giảm số lần gọi.
- Báo cáo tháng và Wrapped chạy qua Batch API.
- Eval là cổng chặn khi đổi prompt hoặc model.

### B2. Sổ cái + ví mô phỏng

**Trách nhiệm:** di chuyển tiền giữa các tài khoản, đúng và đúng một lần; cung cấp đồng hồ ảo.

**Giao diện** **[Code]**
- `store::execute_transfer(conn, NewTransfer) -> Uuid`: idempotent, khóa tài khoản nguồn.
- `store::balance(conn, AccountId) -> i64`.
- `store::sim_now(clock_offset_s) -> DateTime<Utc>`.
- `domain::ledger::transfer_postings`: tổng delta = 0, có proptest.
- `domain::money::Amount`: tính bằng đồng, luôn dương.

**Dữ liệu:** `accounts` (type `wallet|bank_sim|system`, thêm `fund` ở `0002`), `transactions`, `ledger_entries`, `sandbox_sessions` **[Code + Spec]**.

**Bất biến:** tổng mọi bút toán của một giao dịch = 0; số dư tài khoản ví không âm; cùng một khóa idempotency thì không tạo giao dịch thứ hai **[Code]**.

**Đường nối MVP** **[Đề xuất]**
- Mọi lệnh tiền phát sinh từ proposal dùng `proposal.id` (hoặc `proposal.id` + số thứ tự bước) làm khóa idempotency.
- Không có chỗ nào gọi `execute_transfer` mà không có khóa.

**Khi scale** **[Đề xuất]**
- Thay `execute_transfer` bằng lệnh gửi sang ví/Quỹ MoMo, cùng khóa idempotency.
- Mỗi ngày đối soát sổ của mình với sổ của MoMo.
- Có thêm audit log append-only.

### B3. Quỹ + góp + đối soát

**Trách nhiệm:** vòng đời quỹ, thành viên, kỳ góp, nghĩa vụ, khớp tiền vào, tiền mặt, chia đợt và lùi hạn.

**Giao diện** **[Spec]**
- HTTP: `GET /funds`, `GET /funds/:id` (bảng theo vai người xem), `POST /funds/:id/cash`, `POST /payments/:id/cash-confirm`, `POST /payments/:id/assign`, `POST /obligations/:id/need-time`, `POST /funds/:id/pact/accept`, `POST /funds/:id/leave`.
- Hàm `domain`: `obligation::status`, `installment::split`, `reconcile::match_by_code`.

**Trạng thái quỹ** (BL §6.1, cột `funds.status`) **[Spec]**
```
draft ──chủ quỹ xác nhận──▶ collecting ──khoản chi đầu tiên──▶ spending ──bấm tất toán──▶ confirming ──đủ xác nhận + đã trả──▶ closed
  │                            │
  └──────hủy (chưa có khoản chi; hoàn 100% đúng số từng người đã góp)──────────────▶ cancelled
```
Điều kiện chuyển "khoản chi đầu tiên" và "bấm tất toán" là cách tôi đọc BL §6.1 **[suy ra]**. BL chỉ liệt kê thứ tự các trạng thái.

**Trạng thái nghĩa vụ** (`domain::obligation::status`) **[Spec]**: `Unpaid → Partial → Paid`, `Over` khi góp dư hoặc trùng, `InProgress` khi đang chia đợt hoặc lùi hạn.

**Đối soát tiền vào** **[Spec]**
```
payment mới ─▶ khớp pay_code trong memo? ─có─▶ gán obligation (match = code)
                    │ không
                    ▼
            reconcile.match (LLM) ─tin cậy cao─▶ gán (match = ai)
                    │ thấp / lỗi
                    ▼
            hộp "chưa rõ" ─chủ quỹ gán─▶ (match = manual)
```

**Bất biến** **[Spec]**
- Tiền dư hoặc trùng thành tín dụng, không mất đồng nào.
- Tiền mặt `pending` không bao giờ được tính.
- Tổng các đợt chia = phần còn thiếu; không đợt nào quá hạn chốt.
- Memo chứa câu ra lệnh không đổi kết quả khớp.

**Riêng tư** **[Spec, TS §4]**
- Danh sách "ai chưa đóng" chỉ trả cho chủ quỹ.
- `arrangement`: chính người đó và chủ quỹ thấy. `bnpl_sim`: chỉ chính người đó thấy.
- Người khác chỉ thấy "đang hoàn thành phần góp".
- Không lưu lý do kẹt tiền.

**Khi scale** **[Đề xuất]**
- Tiền vào đến từ sự kiện ví/ngân hàng thật qua event bus; Reconciler là consumer idempotent.
- Quyền xem dữ liệu riêng tư chuyển xuống row-level security trong Postgres.

### B4. Chuyến đi

**Trách nhiệm:** pha của chuyến đi, kế hoạch và dự toán, gợi ý điểm đến, mua dịch vụ bằng tiền quỹ, giao kèo.

**Giao diện** **[Spec]**
- HTTP: `GET /trips/:fund_id/plan`, `POST /trips/:fund_id/phase`, `POST /plan-items/:id/purchase`.
- Route AI: `trip.plan`, `plan.edit`, `trip.suggest`.
- Hàm `domain`: `plan::estimate`, `plan::monthly_amount` (làm tròn lên 10.000đ), `plan::shortfall`, `pact::refund_on_leave`.

**Pha** (`trips.phase`, BL §7.1) **[Spec]**
```
kickoff → planning → collecting → pre_trip → traveling → settling → closed
                         └─ mua dịch vụ chạy song song trong collecting/pre_trip
```

**Dựng kế hoạch** **[Spec]**
1. `trip.plan` nhận điểm đến, số người, số ngày, budget và danh sách `service_catalog` + `price_estimates` của điểm đến.
2. LLM trả `days[]` và `items[{catalog_id?, category, qty}]`, **không có giá**.
3. Code tra giá từ danh mục, rồi `plan::estimate` (+ 10% dự phòng) và `plan::monthly_amount`.
4. Kiểm tra theo BL §7.4: 12.500.000 + 10% = 13.750.000 → 920.000đ/người/tháng (5 người, 3 tháng).

**Mua dịch vụ** **[Spec]**
- Job `purchase_ready`: số dư ≥ giá hạng mục `planned` kế tiếp → báo nhóm.
- `POST /plan-items/:id/purchase` tạo proposal; chủ quỹ duyệt; vượt ngưỡng thì vote (B6).
- Khi thực thi: chuyển từ quỹ sang nhà cung cấp giả lập (B2); `plan_items.status = purchased`; tạo `expenses` liên kết.

**Bất biến** **[Spec]**
- Giá trong kế hoạch luôn lấy từ seed, không lấy từ LLM.
- `refund_on_leave` không bao giờ âm và khớp bảng 3 dòng ở BL §7.3.
- Nội dung giao kèo do code điền từ mẫu; LLM chỉ viết một câu mở đầu.

**Khi scale** **[Đề xuất]**
- Danh mục và giá lấy từ dịch vụ vé, xe, khách sạn thật trên MoMo (cần xác nhận khả năng tích hợp).
- Mua dịch vụ thành saga: giữ chỗ → trả tiền → xác nhận, mỗi bước có bước bù.

### B5. Chi + bill

**Trách nhiệm:** khoản chi kèm hóa đơn, đọc bill, chia đều hoặc theo món, ngoại lệ qua chat, quẹt chung từ quỹ, ngân sách sống.

**Giao diện** **[Spec]**
- HTTP: `POST /funds/:id/expenses` (multipart, kèm ảnh), `POST /expenses/:id/claims`, `POST /expenses/:id/object` (phản đối khoản ứng trên ngưỡng trong 24h), `GET/POST /shop/:merchant_id`.
- Đang đi (`trips.phase = traveling`, chủ quỹ bật bằng `POST /trips/:fund_id/phase`): vote chi từ quỹ hết hạn sau 1 giờ.
- Route AI: `receipt.extract`, `bill.exception`.
- Hàm `domain`: `bill::split(items, mode, present, exceptions, claims, extras) -> Result<Vec<Share>, Questions>`, `allowance::daily`.

**Luồng một bill** **[Spec]**
```
ảnh bill ─▶ receipt.extract ─▶ món + VAT/phí/giảm giá (người dùng sửa được)
         ─▶ áp ngoại lệ đã có (expense_exceptions) + món đã nhận (item_claims)
         ─▶ bill::split
              ├─ Ok(shares) ─▶ hiện phần chia, tổng = tổng bill
              └─ Err(Questions) ─▶ agent hỏi lại trong nhóm (không tự đoán)
job claim_timeout (12h): món chưa ai nhận ─▶ chia đều cho người có mặt
```

**Bất biến** **[Spec]**
- Tổng phần chia = tổng bill.
- VAT, phí và giảm giá phân bổ theo tỷ lệ món.
- `bill.exception` chỉ **đề xuất** thay đổi; code mới là bên áp vào.
- Số trên hóa đơn lệch số nhập quá 1% → hỏi lại (BL §6.5).

**Ảnh** **[Có, 30/11]**: chỉ nhận `image/jpeg|png|webp`, tối đa 2 MB, kiểm tra magic bytes; prod lưu S3 (`receipts/<id>`), local lưu `receipts.bytes` (bytea).

**Khi scale** **[Đề xuất]**
- Ảnh chuyển sang S3 và đọc bill qua Lambda đã được đưa vào kế hoạch MVP (TS §13); nếu trễ thì quay về `bytea` + gọi trực tiếp (thứ tự cắt mục 8).
- Đọc bill chạy bất đồng bộ qua hàng đợi.
- Kho hóa đơn có tìm kiếm.

### B6. Biểu quyết + ngưỡng

**Trách nhiệm:** quyết định khi nào cần vote, đếm phiếu, Quỹ minh bạch, chi gấp.

**Giao diện** **[Spec]**
- HTTP: `POST /votes/:id/ballot`.
- Hàm `domain`: `vote::tally(eligible, ballots, now, closes_at, proposer) -> Open|Passed|Rejected|OwnerDecides`, `threshold::needs_vote(amount, balance, pct, abs, same_payee_24h)`.
- `votes.subject`: `plan|destination|expense|purchase|shortfall|pact_change|transparent_off|replacement`.

**Luật** (BL §6.5) **[Spec]**
- Ngưỡng: lớn hơn 30% số dư hoặc lớn hơn 2.000.000đ, lấy cái thấp hơn. Các khoản cùng người nhận trong 24h được cộng dồn.
- Thông qua hoặc bác sớm khi một bên > 50% số người có quyền bầu. Phiếu của người đề xuất một mình không đủ thông qua sớm.
- Hết hạn mà không ai phản đối → Passed. Có phản đối → theo đa số phiếu đã bỏ. Hòa → `OwnerDecides`.

**Bất biến:** `tally` là hàm thuần, chỉ phụ thuộc đầu vào, có test cho từng dòng luật **[Spec]**.

**Khi scale** **[Đề xuất]**: vote là một bước chờ trong workflow của quỹ, có timer hết hạn bền.

### B7. Tất toán + báo cáo

**Trách nhiệm:** tính số dư từng người, thu xác nhận, trả tiền, chia tiền dư, làm báo cáo và Wrapped.

**Giao diện** **[Spec]**
- HTTP: `GET /funds/:id/settlement`, `POST /funds/:id/settlement/confirm`, `POST /funds/:id/settle`, `GET /funds/:id/report`, `GET /funds/:id/wrapped`.
- Hàm `domain`: `settlement::balances`, `settlement::payouts`, `confirm::ready -> Ready|Waiting|Disputed`, `surplus::split` (làm tròn xuống 1.000đ, phần lẻ vào phần của chủ quỹ).
- Route AI: `report.narrate`, `wrapped.caption`.

**Luồng** (BL §6.7) **[Spec]**
```
bảng số dư ─▶ từng người bấm OK / Sai chỗ này
   ├─ có "Sai chỗ này" ─▶ Disputed ─▶ sửa ─▶ gửi lại cho người bị ảnh hưởng
   └─ tất cả OK, hoặc hết 48h không ai phản đối ─▶ Ready
Ready ─▶ chủ quỹ bấm settle ─▶ (1) hoàn tín dụng (2) hoàn số dư dương (3) nhắn riêng người số dư âm
```
`POST /settle` chỉ chạy khi `confirm::ready = Ready`.

**Bất biến** **[Spec]**
- **Σ số dư từng người = tiền quỹ còn lại.**
- Ví dụ 1 ở BL §7.7 ra +1,0tr / +1,0tr / +1,2tr / −300k (quỹ 2,9tr).
- Ví dụ 2 ra +900k / +1,4tr / −100k / +400k / +400k.
- Ví dụ quỹ cưới ở BL §6.7: mỗi người 33.000đ, phần lẻ 3.000đ.
- Mỗi người chỉ ghi được xác nhận của chính mình.

**Khi scale** **[Đề xuất]**: trả tiền là một saga, mỗi khoản có khóa idempotency riêng; báo cáo tháng chạy qua Batch API.

### B8. Nhắn tin + thông báo

**Trách nhiệm:** tin riêng, tin nhóm, thẻ (xác nhận hoặc biểu quyết), feed cho màn hình, giờ yên, duyệt tin dịp tang.

**Giao diện** **[Spec]**
- HTTP: `GET /funds/:id/feed?since=` (frontend gọi mỗi 1,5 giây), `POST /messages/:id/approve`.
- `messages` thêm `fund_id`, `card`, `status draft|sent`, `approved_by`; `to_user` NULL nghĩa là tin nhóm; kênh thêm `group`, `agent`.

**Luật** (TS §7 `remind`) **[Spec]**
- Không gửi trong khung 21:00–08:00; tối đa 3 lần nhắc.
- Dịp tang: nhắc 1 lần, tin ở `draft` cho tới khi chủ quỹ duyệt.
- Tin nhóm không bao giờ nêu tên người chưa đóng (BL D3).

**Khi scale** **[Đề xuất]**
- Notifier thành service riêng: rải giờ gửi ngẫu nhiên, giới hạn số tin mỗi người mỗi ngày, gom nhiều quỹ vào một tin.
- Gửi qua push của app; feed chuyển sang SSE hoặc push.

### B9. Lịch hẹn (worker)

**Trách nhiệm:** chạy các việc đến hạn theo đồng hồ ảo của từng sandbox.

**Hiện có** **[Code]**: vòng lặp 5 giây, `tick(pool)` trả `Ok(0)`; comment trong code ghi rằng mỗi việc sẽ lấy dòng đến hạn bằng `FOR UPDATE SKIP LOCKED`.

**Thiết kế MVP** **[Spec, TS §7]**
- `jobs(id, session_id, fund_id, kind, run_at_sim, payload, done_at)`.
- Mỗi nhịp: với từng sandbox, lấy các job có `run_at_sim <= sim_now(offset)` và `done_at IS NULL`, `FOR UPDATE SKIP LOCKED`; chạy; đặt `done_at`.
- 13 loại: `remind`, `period_open`, `progress_check`, `purchase_ready`, `lock_check`, `pact_late`, `vote_close`, `cash_reminder`, `contest_window`, `allowance`, `claim_timeout`, `settle_confirm_timeout`, `birthday_open` (P1).

**Đường nối MVP** **[Đề xuất]**
- Một trait `Scheduler { schedule(kind, fund_id, run_at, payload); cancel(...) }`. Các hệ thống con chỉ gọi trait này, không ghi thẳng vào bảng `jobs`.
- Mỗi handler idempotent: chạy lại cùng một job không gây tác dụng thêm (ví dụ: không gửi hai lần cùng một lời nhắc).

**Lỗi** **[Đề xuất]**
- Handler lỗi thì không đặt `done_at`; tăng số lần thử, lùi `run_at_sim`.
- Quá 3 lần thì ghi log lỗi và bỏ qua.

**Khi scale** **[Đề xuất]**: chỉ khi sản phẩm chạy tiếp sau cuộc thi. Lúc đó thay bảng `jobs` bằng workflow engine (so sánh ở A8); trait `Scheduler` giữ nguyên.

### B10. Giả lập bên ngoài

**Trách nhiệm:** đóng vai các hệ thống mà MVP không gọi thật.

| Giả lập | Đường vào | Gọi vào | Nhãn |
|---|---|---|---|
| Chuyển khoản ngân hàng qua QR | `GET/POST /pay/:pay_code` | B3 (tạo `payments`, `source = bank_qr`) | **[Spec]** |
| Bảng điều khiển chuyển khoản | `POST /sim/bank-transfer` (đúng mã, sai mã, thiếu, trùng) | B3 | **[Spec]** |
| Điểm bán cho quẹt chung | `GET/POST /shop/:merchant_id?fund=&as=` | B5 → B2 | **[Spec]** |
| Ví Trả Sau | `need-time {option: bnpl}` | B3 (`source = bnpl_sim`) | **[Spec]** |
| Nhà cung cấp dịch vụ | `service_catalog` (seed) | B4 → B2 | **[Spec]** |
| Tua giờ, reset | `/sandbox/clock` (≤ 2.160h), `/sandbox/reset` | B3, B2 | **[Spec]**; clock hiện giới hạn 1..336 giờ **[Code + TS §1]** |

Trên giao diện mọi giả lập đều ghi "giả lập"; không dùng logo hay tên MoMo; màu dùng tông hồng MoMo theo quyết định 01/12 (TS §8) **[Spec]**.

### B11. Web

**Hiện có** **[Code]**: `web/src/app/page.tsx`, `web/src/components/Phone.tsx`, `web/src/lib/api.ts`.

**Thiết kế MVP** **[Spec, TS §8]**
- Bảng demo: chọn 3 trong 5 điện thoại, khung chat Quỹ ở giữa, bảng điều khiển.
- Các màn: điện thoại (chat với agent + thẻ), kế hoạch, quỹ, du lịch (bản đồ SVG), bill, tất toán, Wrapped (canvas → PNG), `/pay`, `/shop`, P1.
- Trạng thái: không có store phía client giữ dữ liệu tiền. Màn hình hiển thị đúng những gì `GET /funds/:id` và `/feed` trả về **[Đề xuất]**. Lý do: quyền xem do server quyết, client không tự lọc.
- Đổi vai: mỗi điện thoại gửi `X-Acting-User` của mình (TS §2) **[Spec]**.

**Khi scale** **[Đề xuất]**: mini-app trong ứng dụng MoMo; nhận cập nhật đẩy thay cho polling.

### B12. Dữ liệu + eval

**Trách nhiệm:** dữ liệu seed, bill demo, bộ thử AI, đối chiếu số.

**Thiết kế MVP** **[Spec, TS §5]**
- **Seed:** `service_catalog`, `price_estimates` cho Đà Lạt. Ràng buộc: kế hoạch mẫu phải ra đúng dự toán 13.750.000đ.
- **Bill demo:** 2 bill in máy, mỗi bill kèm JSON bóc sẵn làm câu mẫu dự phòng cho `receipt.extract`.
- **Bộ thử** (`crates/ai/tests/fixtures/`, chạy bằng tay với `LLM_PROVIDER=anthropic`, không chạy trong CI):

  | Loại | Số ca |
  |---|---|
  | Câu lên kèo / tạo quỹ | 30 |
  | Câu ngoại lệ chia bill | 20 |
  | Memo chuyển khoản (có 5 câu cài lệnh) | 20 |
  | Bill in máy | 15 |

- **Script chấm** (Python) **[Đề xuất]**: với mỗi ca, so đầu ra với kết quả mong đợi theo từng trường của schema. Báo tỷ lệ đúng theo route, tỷ lệ `fallback_used`, độ trễ.
- **Đối chiếu số:** chuyển các ví dụ ở BL §6.7, §7.4, §7.7 thành bảng số làm đầu vào cho test của `domain` **[Đề xuất]**.

**Khi scale** **[Đề xuất]**
- Eval chạy trong CI, là cổng chặn khi đổi prompt hoặc model.
- Shadow traffic khi đổi prompt.
- Bảng sự kiện cho các chỉ số kinh doanh ở BL §3.2.

### B13. Nền tảng (DevOps)

**Hiện có** **[Code]**
- `docker-compose.yml`: `db` (postgres:16), `api` (:8080), `worker`, `web` (:3000).
- `Dockerfile` có các target `api` và `worker`; `web/Dockerfile`.
- CI (`.github/workflows/ci.yml`): `cargo fmt --check`, `cargo test --workspace`, `cargo clippy -D warnings`, smoke API trên Postgres, `npm ci`, `npm run lint`, `npm run build`.
- Cấu hình qua env (`.env.example`): `LLM_PROVIDER` (`anthropic|bedrock|none`, mặc định `none`), `LLM_MODEL` (mặc định `claude-haiku-5-5`), `ANTHROPIC_API_KEY`, `AWS_REGION`, `RUST_LOG`.
- `crates/ai/src/client.rs` cố định `DEFAULT_MODEL = "claude-haiku-5-5"`, `ANTHROPIC_VERSION = "2026-10-21"`.
- Log dạng JSON qua `tracing_subscriber` (worker).
- README ghi hạ tầng AWS (EC2, RDS, Bedrock, DynamoDB, S3, Lambda) và Cloudflare (TS §13). Trong repo **chưa có** file hạ tầng như Terraform hay CDK (kiểm tra bằng `git ls-files` ngày 28/11).

**Thiết kế MVP** **[Đề xuất]**
- Hai môi trường: staging (tích hợp hằng ngày theo các mốc ở TS §10) và prod (deploy 01/12 sau 14:00).
- Migration chạy khi `api` và `worker` khởi động (`store::migrate`, đã có trong worker **[Code]**). Không sửa `0001` nữa **[Spec]**.
- Thêm các env mới ở TS: `LLM_CAPTURE` (mặc định tắt) và hạn mức LLM; các mặc định chưa chốt ở BL §13 để ở cấu hình.
- `/healthz` kiểm tra DB và trả về model đang dùng **[Code]**.

**Khi scale** **[Đề xuất]**: hạ tầng dưới dạng code, trace xuyên suốt từ câu người dùng → LLM → proposal → lệnh tiền, SLO cho lệnh tiền và độ trễ thẻ xác nhận.

---

## Phần C. Việc còn mở

| # | Câu hỏi | Ảnh hưởng tới |
|---|---|---|
| 1 | Prompt và câu mẫu để ở file nạp lúc khởi động (a) hay hằng số Rust (b)? (b) đơn giản hơn; (a) chỉ đáng làm nếu cần sửa prompt mà không build lại | B1, B12 |
| 2 | Ngày 28/11 tạo quỹ bắt đầu từ đâu: route hoặc form tạm, hay làm luôn `intent.route`? | B1, B3, lịch ngày 28/11 |
| 3 | Merge PR #2 và #3 | Nền để bắt đầu code |
| 4 | Các đề xuất trong file này: một bảng một chủ ghi, 3 đường nối MVP, khóa idempotency từ `proposal.id`, trait `Scheduler`, cách retry job | B2, B9 |
| 5 | Kiểm tra trong app V1–V10 (BL §12) | Chỉ đổi slide và cấu hình, không đổi kiến trúc (TS §12) |
