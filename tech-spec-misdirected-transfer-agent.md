# Tech Spec: Agent Chuyển Nhầm Tiền

> Ngày viết: 23/11/2026. Dựa trên [idea-misdirected-transfer-agent.md](idea-misdirected-transfer-agent.md) và thể lệ trong [momo-techday-2026-research.md](momo-techday-2026-research.md).
> Mục tiêu: build trong **1 tuần (24/11 → 30/11)**, 3 ngày cuối (01–03/12) để ổn định và làm bài nộp. Hạn nộp **23:59 03/12/2026**, nhưng nhóm sẽ nộp xong trước **12:00 03/12**.

---

## 0. Ràng buộc từ thể lệ: ảnh hưởng thế nào tới kiến trúc

| Quy định | Ảnh hưởng tới thiết kế |
|---|---|
| **Đội chỉ có 2–3 người**, người ngoài đội không được trực tiếp build | 4 vai trò DA / BE / DevOps / AI phải dồn vào ≤3 người (xem §8). Không thuê người làm FE. |
| BGK **tự dùng thử online**, không phụ thuộc máy local | Phải deploy công khai, có HTTPS. Mỗi giám khảo bấm một nút là có **sandbox riêng**, không cần đăng ký. |
| Ít nhất 3 giám khảo chấm độc lập, có thể dùng **cùng lúc** | Dữ liệu tách theo `sandbox_session`; một người bấm Reset không làm hỏng phiên của người khác. |
| **Không được sửa sản phẩm sau 03/12**, phải chạy được tới hết 11/12 | Mọi thứ phải tự chạy 8 ngày mà không cần deploy lại: model ID cố định, có fallback khi LLM lỗi, chặn chi phí, canary tự kiểm tra. |
| AI phải là **thành phần cốt lõi** | AI nằm ở 5 điểm ra quyết định (§4). Riêng phần di chuyển tiền là luật cứng, nói rõ trong slide. |
| README phải khai báo stack, thư viện OSS, **công cụ AI đã dùng**, nguồn dữ liệu | Chỉ dùng dữ liệu tổng hợp, sinh bằng script có trong repo. Ghi cả Claude Code (hoặc công cụ khác) đã dùng để viết code. |
| Cấm nộp sản phẩm làm trước cuộc thi | Repo bắt đầu từ commit đầu tiên trong tuần này. Template UI nào dùng (shadcn…) thì khai báo. |
| Hướng dẫn 1 trang A4, slide ≤10 trang, video ≤3 phút | Demo được thiết kế quanh 3 khoảnh khắc chính, mỗi cái ≤40 giây. |
| Đóng đăng ký + hạn gửi câu hỏi: **23:59 27/11** | Việc ngày 0: xác nhận đội đã có mã đội; gửi 3 câu hỏi cho BTC. |

**Không dùng logo, tên thương hiệu hay giao diện giả MoMo.** Sản phẩm là "ví mô phỏng" độc lập, slide trình bày đây là tính năng đề xuất cho MoMo. Không gọi bất kỳ API thật nào của MoMo hay ngân hàng.

---

## 1. Kiến trúc tổng thể

```mermaid
flowchart LR
  subgraph Browser["Trình duyệt giám khảo"]
    S["Điện thoại A<br/>người chuyển"]
    R["Điện thoại B<br/>người nhận"]
    C["Bảng điều khiển demo<br/>kịch bản, tua giờ, reset"]
    K["Màn CSKH<br/>thẻ vụ việc"]
  end

  subgraph Web["web: Next.js"]
  end

  subgraph API["api: Rust (Axum)"]
    L["Ledger + Transfer<br/>sổ cái kép, idempotent"]
    G["Hộ Vệ<br/>tính đặc trưng + điểm rủi ro"]
    SM["Đòi Giúp<br/>state machine vụ hoàn trả"]
    SH["Tấm Khiên<br/>luật + phân loại"]
    D["Hồ Sơ<br/>PDF tra soát, thẻ CSKH"]
    SC["Scenario engine<br/>bot 'người lạ'"]
    AI["AI Gateway<br/>prompt, schema, timeout,<br/>fallback, hạn mức"]
  end

  W["worker<br/>lịch nhắc theo đồng hồ sandbox"]
  DB[("PostgreSQL")]
  OBJ[("S3<br/>PDF, ảnh")]
  LLM["Claude<br/>(Amazon Bedrock)"]

  Browser --> Web --> API
  G & SM & SH & D --> AI --> LLM
  API --> DB
  W --> DB
  W --> SM
  D --> OBJ
```

### Nguyên tắc kiến trúc
1. **LLM không bao giờ chạm vào tiền.** LLM chỉ trả JSON theo schema cố định. Chuyển tiền, hoàn tiền, chuyển trạng thái đều do code quyết định. Không có tool nào cho LLM gọi để ghi dữ liệu.
2. **Phát hiện bằng tín hiệu, giải thích bằng LLM.** Tín hiệu bất thường được tính bằng code, nên đo được, kiểm thử được, nhanh. LLM làm phần code không làm được: đọc câu chữ tự do, soạn lời, tổng hợp hồ sơ.
3. **LLM lỗi thì demo vẫn chạy.** Route nào cũng có timeout và template dự phòng. Chất lượng câu chữ giảm, luồng nghiệp vụ không bị gián đoạn.
4. **Số liệu luôn đến từ DB, không đến từ LLM.** Trong lời nhắn và PDF, số tiền, thời điểm, mã giao dịch được code điền vào placeholder (`{{amount}}`), LLM không tự viết ra.
5. **Đồng hồ ảo cho mỗi sandbox.** `sandbox_now() = now() + clock_offset`. Nút "Tua +24h" cho giám khảo thấy được cả luồng nhắc T+24h, T+72h, T+7 ngày trong 1 phút.

### Vì sao backend viết bằng Rust
- **Đúng đắn ở phần tiền.** Kiểu dữ liệu chặt: `Amount(i64)` tính bằng đồng, không dùng float; trạng thái vụ hoàn trả là `enum`, chuyển trạng thái sai thì không compile được. SQLx kiểm tra câu SQL ngay lúc build.
- **Một struct, ba việc.** Mỗi struct Rust vừa là body của API (serde), vừa sinh JSON Schema cho structured output của LLM (schemars), vừa dùng để parse kết quả LLM trả về. Không có chỗ nào để schema bị lệch nhau.
- **Chạy 18 ngày không cần chăm.** Một binary tĩnh khoảng 20MB, RAM khoảng 30MB, không có GC hay dependency runtime. Task Fargate nhỏ hơn nên rẻ hơn, và ít lý do để crash hơn.
- **Đây cũng là câu chuyện kể với BGK** (CTO, Sr. Manager Software Engineering): "lõi tài chính viết bằng Rust, bất biến được ép bằng type system".

**Phần không viết bằng Rust:** sinh dữ liệu, huấn luyện mô hình điểm Hộ Vệ và eval vẫn dùng **Python trong thư mục `data/`**. Phần này chạy offline, không nằm trên đường phục vụ request. Kết quả xuất ra file (`guardian_weights.json`, bộ eval JSONL) để Rust đọc lúc khởi động. DA không phải học Rust.

**Rủi ro:** compile chậm, và người chưa quen Rust sẽ bị borrow checker làm chậm trong tuần đầu. Chỉ chọn Rust nếu **ít nhất P1 đã viết Rust thành thạo**. Để giảm rủi ro: dùng `cargo-chef` cache build trong Docker; tránh viết generic/async phức tạp (handler đơn giản, `Arc<AppState>`); P2 viết phần AI gateway bằng Rust theo khuôn P1 dựng sẵn ngày 24/11.

---

## 2. Tech stack

| Lớp | Lựa chọn | Lý do / ghi chú |
|---|---|---|
| Frontend | Next.js 15 (App Router) + TypeScript + Tailwind + shadcn/ui | Hai khung điện thoại đặt cạnh nhau trên desktop; trên điện thoại thật thì quét QR để mở vai người nhận. |
| Đọc to | Web Speech API (`speechSynthesis`, `vi-VN`) | Chạy trên trình duyệt, không tốn tiền. Nếu máy không có giọng tiếng Việt thì chỉ hiện chữ. |
| Backend | Rust (stable), **Axum** + **Tokio**, **serde**, **SQLx** (Postgres, `query!` kiểm tra lúc compile, `sqlx migrate`), **utoipa** (OpenAPI), `tower-http` (CORS, timeout, trace), `tower_governor` (rate limit), `tracing` | Cargo workspace: `crates/domain` (ledger, state machine, tín hiệu; không có IO), `crates/ai` (gateway LLM), `crates/api`, `crates/worker` |
| Worker | Binary riêng trong cùng workspace, vòng `tokio::time::interval(5s)` quét `refund_cases.next_action_at <= sandbox_now()` | Không cần Redis hay hàng đợi. Postgres `FOR UPDATE SKIP LOCKED` đủ cho quy mô này. |
| DB | PostgreSQL 16 | |
| So tên / số TK | `strsim` (Jaro-Winkler, Damerau-Levenshtein), `deunicode` để bỏ dấu tiếng Việt | |
| Điểm Hộ Vệ | Logistic regression huấn luyện bằng Python, xuất trọng số ra JSON; Rust tính `sigmoid(w·x + b)` | Không cần thư viện ML trong Rust |
| PDF | **Typst** CLI trong container, template `.typ` + dữ liệu JSON, gọi bằng `tokio::process::Command` | Hỗ trợ tiếng Việt tốt (nhúng font Be Vietnam Pro / Noto Sans), nhanh, không cần Chromium |
| LLM | Claude qua **Amazon Bedrock** (AWS là nhà tài trợ). Anthropic **không có SDK Rust chính thức**, nên dùng `aws-sdk-bedrockruntime` (`InvokeModel`, body theo định dạng Messages API). Dự phòng: `reqwest` gọi thẳng Claude API `/v1/messages`. | Bọc cả hai sau một trait `LlmClient` mỏng. Ngày đầu phải thử một request structured output thật trên Bedrock để chốt đúng định dạng body. |
| Structured output | `schemars` sinh JSON Schema từ struct → `output_config.format`; parse lại bằng `serde_json::from_str::<T>`; mọi struct đều `#[serde(deny_unknown_fields)]` | Parse lỗi thì coi như timeout và dùng fallback |
| Test | `cargo test` cho domain (property test bằng `proptest`: tổng mỗi giao dịch = 0, không bao giờ hoàn sai đích hay sai số tiền); `sqlx::test` cho DB | |
| Data / Eval | Python 3.12 (`data/`): pandas, scikit-learn, pytest; kết quả ghi JSON để đưa lên trang Bảng điểm | Offline, không deploy |
| IaC | Terraform | |
| CI/CD | GitHub Actions: lint, test, build image, deploy staging; prod chỉ deploy từ git tag | |

### Chọn model
- Mặc định: **`claude-opus-5-5`, `effort: low`**, dùng structured outputs (`output_config.format`). Model ID ghi cố định trong config; vì không được sửa sau 03/12 nên không dùng alias.
- Riêng Hộ Vệ cần nhanh (giám khảo đang bấm Chuyển). Sau khi đo trên staging, nếu p95 > 1,5 giây thì route này chuyển sang `claude-haiku-5-5`. Nhóm quyết định dựa trên số đo, không chọn trước.
- Bật refusal fallback và kiểm tra `stop_reason` trước khi đọc nội dung.
- Ngày đầu tiên phải kiểm tra region Bedrock nào có model này (ưu tiên `ap-southeast-1`; nếu chưa có thì dùng region US, độ trễ tăng khoảng 200ms vẫn chấp nhận được).
- Ước tính chi phí: mỗi lần gọi khoảng 1.500 token vào và 300 token ra. Theo giá Claude API ($4/$20 mỗi 1 triệu token) thì khoảng $0,012/lần, 10.000 lần khoảng $120. Giá Bedrock tính riêng, phải kiểm tra lại. Có hạn mức chi tiêu cứng (§6).

---

## 3. Mô hình dữ liệu

```
sandbox_sessions  id, token, clock_offset_s, created_at, expires_at, scenario_state jsonb
users             id, session_id, display_name, kind{personal,merchant}, created_at_sim, is_bot
accounts          id, user_id, type{wallet,bank_sim}, number, bank_code, holder_name
contacts          owner_user_id, account_id, alias            -- "Mẹ", "Nguyễn Văn An"
transactions      id, session_id, from_account, to_account, amount, memo, kind{transfer,refund},
                  refund_of_tx_id NULL, status, idempotency_key UNIQUE, precheck_id NULL, created_at_sim
ledger_entries    id, tx_id, account_id, delta               -- tổng delta của mỗi tx = 0; số dư = SUM(delta)
precheck_events   id, user_id, draft jsonb, features jsonb, score, signals text[],
                  message, decision{confirmed,edited,abandoned}, llm_latency_ms
refund_cases      id, original_tx_id UNIQUE, requester_id, channel{wallet,bank},
                  state, next_action_at, decline_reason, refund_tx_id NULL
case_events       id, case_id, type, payload jsonb, at_sim, at_real, prev_hash, hash   -- chỉ thêm, nối chuỗi hash
messages          id, session_id, from_user, to_user, channel{in_app,external_sim}, text, image_key NULL
shield_alerts     id, user_id, inbound_tx_id, message_id NULL, level{green,amber,red},
                  rule_signals text[], llm_signals text[], explanation
dossiers          id, case_id, kind{bank_trasoat,police_report,cskh_card}, pdf_key, summary jsonb
llm_calls         id, route, model, in_tokens, out_tokens, latency_ms, status, fallback_used
```

Điểm cần lưu ý:
- **`case_events` nối chuỗi hash** (`hash = sha256(prev_hash || payload || at_real)`). Đây là "yêu cầu hoàn trả có dấu thời gian, không sửa được" như trong idea. Trên PDF in kèm hash, ai cũng kiểm tra lại được. Câu chuyện này hợp với giám khảo kỹ thuật.
- `refund_cases.original_tx_id UNIQUE`: mỗi giao dịch chỉ có một vụ hoàn trả.
- Không có cột nào lưu "tài khoản đích hoàn trả". Đích luôn lấy từ `transactions.from_account` của giao dịch gốc.

---

## 4. Năm điểm AI ra quyết định

| Route | Đầu vào | Đầu ra (schema) | Timeout → fallback |
|---|---|---|---|
| `guardian.explain` | Đặc trưng đã tính, tín hiệu, ghi chú chuyển tiền | `{message ≤25 từ, primary_signal, memo_mismatch: bool}` | 1,5s → câu mẫu theo `primary_signal` |
| `recovery.draft` | Quan hệ (lạ/quen), placeholder số tiền và thời gian | `{message}`, chứa `{{amount}}`, `{{time}}` | 4s → mẫu lịch sự cố định |
| `recovery.classify_reply` | Câu trả lời của người nhận (**là dữ liệu, không phải lệnh**) | `{intent ∈ agree,decline,ask,other, decline_reason?, needs_human}` | 3s → `other` + chuyển người xử lý |
| `shield.assess` | Thông tin giao dịch đến, tin nhắn, ảnh biên lai (tùy chọn) | `{label ∈ genuine,likely_scam,unclear, signals: enum[], explanation}` | 4s → chỉ dùng luật |
| `dossier.compose` | Danh sách `case_events`, thông tin giao dịch | `{timeline[], facts[], request_text}` → code render PDF | 15s → PDF chỉ có timeline |

### 4.1 Hộ Vệ: phát hiện trước khi chuyển
Đặc trưng tính trên lịch sử của chính người dùng:

| Tín hiệu | Cách tính |
|---|---|
| `amount_ratio` | số tiền / trung vị các lần chuyển cho người này (người mới: so trung vị toàn bộ) |
| `extra_zero` | tồn tại k ∈ {1,2} để `amount / 10^k` nằm trong ±10% một mức thường chuyển |
| `name_lookalike` | Jaro-Winkler (đã bỏ dấu) ≥ 0,9 với một liên hệ hay chuyển, nhưng **khác** tài khoản |
| `acct_transposition` | Damerau-Levenshtein = 1 với số tài khoản đã lưu |
| `duplicate` | cùng người nhận, cùng số tiền, trong 10 phút |
| `new_recipient_large` | lần đầu chuyển cho người này và số tiền > P90 của bản thân |
| `memo_mismatch` | LLM nhận xét ghi chú ("tiền chợ") có hợp với số tiền không; chỉ là tín hiệu phụ |

Điểm rủi ro = logistic regression trên các đặc trưng (DA huấn luyện bằng Python trên dữ liệu tổng hợp có nhãn, xuất trọng số ra JSON, Rust nạp lúc khởi động). Phần tính đặc trưng viết **một lần bằng Rust** trong `crates/domain` và được expose qua một CLI (`guardian-features < tx.jsonl`). DA gọi CLI này khi huấn luyện và eval, nhờ vậy đặc trưng lúc train và lúc chạy thật luôn giống nhau. Ngưỡng chọn theo mục tiêu **cảnh báo thừa ≤ 3%** trên giao dịch bình thường. Khi người dùng bấm "Đúng rồi, chuyển", lưu lại mức đó cho cặp (người dùng, người nhận) để lần sau không hỏi nữa.

### 4.2 Tấm Khiên: luật cứng trước, LLM sau
`level = max(rule_level, llm_level)`. Một số luật luôn ra **đỏ**, LLM không hạ xuống được:
- tin nhắn đòi trả vào số tài khoản **khác** tài khoản đã gửi tiền (regex số TK, tên ngân hàng, so với `from_account`);
- có nhắc tới phí, lãi, "trả thêm";
- có người đòi trả nhưng **không có `refund_case` nào trong app** khớp giao dịch.

LLM thêm các tín hiệu mềm: giục gấp, giả nhân viên thu hồi nợ, giọng đe dọa, viết không dấu kiểu teencode, ảnh biên lai không khớp sổ cái. Câu "Giữ nguyên số tiền, chỉ trả bằng nút trong ứng dụng" luôn hiện, không phụ thuộc LLM.

### 4.3 Chống prompt injection
Văn bản của người nhận hoặc kẻ lừa được bọc trong `<untrusted_message>` và chỉ được phân loại vào một tập kết quả đóng. Không route nào có tool ghi dữ liệu. Lời nhắn do LLM soạn đi qua bộ lọc sau: không có số tài khoản, không có từ đe dọa hay tên điều luật (chỉ bước Hồ Sơ mới được nhắc luật), không thêm số tiền ngoài placeholder.

---

## 5. Luồng nghiệp vụ và API

### 5.1 State machine vụ hoàn trả

```mermaid
stateDiagram-v2
  [*] --> VERIFYING: Người gửi bấm "Tôi chuyển nhầm"
  VERIFYING --> REDIRECTED: người nhận là merchant / có lịch sử mua bán
  VERIFYING --> REQUESTED: hợp lệ (ví → ví)
  VERIFYING --> TRASOAT_DRAFT: kênh ngân hàng
  REQUESTED --> REMINDED_1: T+24h
  REMINDED_1 --> REMINDED_2: T+72h
  REMINDED_2 --> ESCALATED: T+7 ngày, im lặng
  REQUESTED --> REFUNDED: người nhận bấm Hoàn tiền
  REMINDED_1 --> REFUNDED
  REMINDED_2 --> REFUNDED
  REQUESTED --> DECLINED: từ chối + lý do
  REMINDED_1 --> DECLINED
  REMINDED_2 --> DECLINED
  DECLINED --> ESCALATED: agent dừng, chuyển Hồ Sơ
  TRASOAT_DRAFT --> TRASOAT_SUBMITTED: người dùng duyệt
  TRASOAT_SUBMITTED --> RESOLVED
  TRASOAT_SUBMITTED --> UNRESOLVED
  REFUNDED --> [*]
```

Mỗi lần chuyển trạng thái ghi một `case_event`. Chuyển trạng thái chỉ hợp lệ theo bảng trong code; mọi trường hợp khác trả 409.

### 5.2 API chính

```
POST /sandbox                       → tạo phiên, seed 2 người dùng + 6 tháng lịch sử, trả token
POST /sandbox/{id}/clock  {hours}   → tua đồng hồ ảo
POST /sandbox/{id}/reset
POST /sandbox/{id}/scenario/{name}  → chạy kịch bản: "stranger_500k", ...

POST /transfers/precheck   {to_account, amount, memo}           → {risk, signals, message, suggested_amount?}
POST /transfers            {to_account, amount, memo, precheck_id, idempotency_key}
GET  /accounts/me, /transactions

POST /refund-cases         {original_tx_id, reason}
GET  /refund-cases/{id}    → trạng thái + timeline + hash
POST /refund-cases/{id}/accept                 ← KHÔNG có body
POST /refund-cases/{id}/decline  {reason}
POST /refund-cases/{id}/dossier  → PDF

POST /messages             {to_user, channel, text, image?}     → lời nhắn ngoài app sẽ chạy qua Tấm Khiên
GET  /shield/alerts
GET  /ops/cases            → màn CSKH (token riêng)
GET  /scoreboard           → kết quả eval, chỉ đọc
```

`/accept` được thiết kế để không thể lợi dụng: handler nhận `Bytes` và trả 422 nếu body khác rỗng. Ở tầng type, hàm `domain::refund::accept(case, original_tx)` **không có tham số đích hay số tiền**, nên không đoạn code nào truyền sai vào được. Trong một transaction DB, server khóa dòng `refund_case`, kiểm tra trạng thái và số dư, rồi tạo giao dịch `refund` với `to = original.from_account` và `amount = original.amount`. Có idempotency theo `case_id`.

---

## 6. DevOps: chạy liên tục 03/12 → 11/12 mà không deploy lại

### Hạ tầng (AWS `ap-southeast-1`, Terraform)
- **ECS Fargate**: 3 service `web`, `api` (2 task), `worker` (1 task), đặt sau một ALB có HTTPS (ACM). Có tên miền riêng, ví dụ `chuyennham.<domain>`.
- **RDS PostgreSQL** `db.t4g.micro`, bật backup tự động. Nếu muốn rẻ hơn thì dùng Postgres chạy chung container, nhưng không khuyến nghị vì phải chạy 18 ngày.
- **S3** lưu PDF và ảnh, link có thời hạn (presigned URL).
- **Secrets Manager**: chuỗi kết nối DB, token CSKH. Bedrock gọi bằng IAM role của task, không có API key.
- **ECR**: image được đánh tag theo git SHA và `v1.0.0`.
- Chi phí ước tính cho khoảng 20 ngày: $50–90 (chưa tính LLM). Đặt **AWS Budget alarm** ở mức $100.
- Phương án dự phòng nếu tài khoản AWS bị chậm: Vercel (web) + Render/Fly (api, worker) + Neon (Postgres), cùng Docker image.

### Đảm bảo không phải sửa sau khi nộp
| Rủi ro | Biện pháp |
|---|---|
| Task bị crash | ECS health check `/healthz` (có kiểm tra DB) + tự khởi động lại; api chạy 2 task |
| LLM lỗi, quá tải, bị throttle | Timeout + template dự phòng cho từng route; log `fallback_used` |
| Bị gọi quá nhiều, tốn tiền | Hạn mức mỗi sandbox (60 lần gọi LLM/giờ, tin nhắn ≤1.000 ký tự, ảnh ≤2MB). **Ngưỡng chi tiêu ngày** đếm trong DB; vượt ngưỡng thì mọi route tự dùng template. |
| DB đầy | Cron xóa sandbox quá 48 giờ; bộ dữ liệu seed nhỏ |
| Không ai phát hiện sự cố | **Canary**: GitHub Actions chạy mỗi 15 phút một kịch bản E2E bằng Playwright (tạo sandbox → chuyển 20 triệu → thấy cảnh báo → chuyển nhầm → hoàn tiền) và báo về Discord/Telegram của đội. Thêm UptimeRobot kiểm tra `/healthz`. |
| Bị tố đã sửa bài | Bản prod = git tag `v1.0.0` = file zip nộp = image digest. Ghi digest vào README. Sau 03/12 không deploy code mới; nếu cần thì chỉ restart cùng image. |

### CI/CD
- PR: `cargo fmt --check` + `cargo clippy -D warnings` + `cargo test` (Postgres chạy dạng service container; `SQLX_OFFLINE=true` với `.sqlx/` được commit) + ruff/pytest cho `data/` + eslint + build.
- Docker: `cargo-chef` cache dependency, build `x86_64-unknown-linux-musl`, image chạy trên `distroless/static` (+ binary Typst cho api). Image khoảng 40MB.
- Task Fargate api/worker: 0,25 vCPU / 0,5GB là đủ.
- Merge vào `main` → tự deploy staging.
- `git tag v*` → deploy prod (cần bấm duyệt).
- Mỗi ngày chạy eval một lần trên staging, kết quả đăng trong PR.

---

## 7. Dữ liệu và đánh giá (DA)

### Bộ dữ liệu (sinh bằng script, có seed cố định, nằm trong repo)
1. **Lịch sử giao dịch**: 200 người dùng giả × 6 tháng. Mỗi người có 5–15 liên hệ quen với mức chuyển đặc trưng (gia đình, tiền nhà, bạn bè), cộng thêm nhiễu.
2. **Giao dịch có nhãn để eval Hộ Vệ**: khoảng 5.000 giao dịch bình thường và khoảng 600 lỗi được cài vào, chia đều 4 loại (thừa số 0, tên na ná, đảo số TK, chuyển lặp). Tên tiếng Việt được tạo sao cho có nhiều cặp dễ nhầm (An/Anh, Hùng/Hưng, Thủy/Thúy).
3. **Tin nhắn để eval Tấm Khiên**: khoảng 300 tin, gồm 150 "nhầm thật" và 150 "bẫy". Có các biến thể: không dấu, teencode, giọng Zalo, giả nhân viên thu nợ, kèm "biên lai". Đội tự viết tay khoảng 100 tin, LLM sinh thêm biến thể (ghi rõ trong README), và **người viết tay khác người viết prompt** để tránh khớp dữ liệu.
4. Chia **dev/test**. Chỉ được chỉnh prompt và ngưỡng trên tập dev. Bảng điểm chỉ công bố số trên tập test.

### Chỉ số công bố (trang `/scoreboard` + 1 slide)
| Thành phần | Chỉ số |
|---|---|
| Hộ Vệ | recall theo từng loại lỗi; **tỷ lệ cảnh báo thừa**; độ trễ p50/p95 |
| Tấm Khiên | precision và recall cho "bẫy"; **tỷ lệ đánh dấu nhầm người thật là kẻ lừa**; số luật cứng bắt được so với số LLM bắt thêm |
| Đòi Giúp | thời gian từ bấm "Tôi chuyển nhầm" tới khi có hồ sơ |
| Hệ thống | tỷ lệ phải dùng template dự phòng; chi phí trung bình mỗi vụ |

Ghi rõ "số đo trên dữ liệu tổng hợp". DA cũng chuẩn bị slide về tác động: số liệu công khai về chuyển nhầm và lừa đảo (đã có trong [evidence-problem-statement.md](evidence-problem-statement.md)), nêu giả định rõ ràng và tính theo khoảng.

---

## 8. Đội hình và kế hoạch 1 tuần

### Phân vai (thể lệ chỉ cho tối đa 3 người)
| Người | Vai chính | Vai phụ |
|---|---|---|
| **P1** | **Backend (Rust)**: ledger, transfer, state machine, API, worker; dựng khuôn workspace và review mọi PR Rust | **DevOps**: Terraform, CI/CD, canary |
| **P2** | **AI Engineer**: crate `ai` (Rust), 5 route, prompt, Tấm Khiên, PDF hồ sơ | Phần AI trong eval harness (Python) |
| **P3** | **Data Analyst**: sinh dữ liệu, mô hình điểm Hộ Vệ, eval, bảng điểm, slide tác động | **Frontend + sản phẩm**: UI, kịch bản demo, video |

Frontend là phần việc thật, dù không có trong danh sách vai trò. Nếu P3 không làm UI được thì đổi: P1 làm luôn FE, DevOps chuyển sang P3 (cấu hình theo template Terraform có sẵn).

### Lịch
| Ngày | P1 (BE + DevOps) | P2 (AI) | P3 (DA + FE) |
|---|---|---|---|
| **T2 23/11** (hôm nay) | Cargo workspace (domain/ai/api/worker), Axum skeleton, SQLx + migration đầu tiên, Dockerfile cargo-chef, docker-compose | Mở quyền Bedrock; gọi thử `InvokeModel` bằng Rust với structured output; chốt region và định dạng body | Xác nhận đăng ký + mã đội; **gửi câu hỏi cho BTC**; wireframe 4 màn; Next.js skeleton |
| **T3 24/11** | Ledger (`Amount`, double-entry), `POST /transfers` idempotent; Terraform staging | Crate `ai`: trait `LlmClient`, timeout, fallback, log `llm_calls`, hạn mức; `guardian.explain` | Script Python sinh lịch sử + seed sandbox; khung UI 2 điện thoại |
| **T4 25/11** | `/sandbox`, đồng hồ ảo, `precheck`; **deploy staging bản end-to-end đầu tiên** | Đặc trưng Hộ Vệ trong `domain` (strsim, extra_zero, duplicate) + CLI `guardian-features` | Bộ lỗi có nhãn; huấn luyện LR qua CLI + chọn ngưỡng; màn chuyển tiền + hộp cảnh báo + đọc to |
| **T5 26/11** | `refund_cases` state machine, `/accept` khép kín, `case_events` có hash | `recovery.draft`, `recovery.classify_reply`, bộ lọc đầu ra | Hộp thư người nhận, nút 1 chạm, timeline vụ việc |
| **T6 27/11** ⚠ hạn hỏi BTC | Worker nhắc theo lịch; scenario engine (bot người lạ) | `shield.assess` + luật cứng; ảnh biên lai (vision) | Viết tay 100 tin nhắn nhầm/bẫy; màn cảnh báo Tấm Khiên |
| **T7 28/11** | Kênh ngân hàng giả lập + trạng thái tra soát; CI/CD prod; canary | `dossier.compose` + PDF Typst; thẻ CSKH | Eval harness lần 1; màn CSKH; bảng điều khiển demo |
| **CN 29/11** | Kiểm thử tải nhẹ (20 sandbox chạy cùng lúc), giới hạn tần suất, budget alarm | Chỉnh prompt trên tập dev; đo p95, quyết định model cho Hộ Vệ | Trang `/scoreboard`; quay thử demo |
| **T2 30/11** | **Đóng băng tính năng.** Sửa lỗi | Sửa lỗi + chạy eval test lần cuối | Bug bash theo kịch bản giám khảo |
| T3 01/12 | Deploy prod `v0.9`, canary chạy | README: stack, OSS, công cụ AI, dữ liệu | Hướng dẫn 1 trang A4; bản nháp slide |
| T4 02/12 | Đóng gói zip; **nộp thử một bản sớm** (nộp lại được) | Rà soát an toàn (thử injection, thử lạm dụng `/accept`) | Video 3 phút; slide hoàn chỉnh |
| T5 03/12 | Tag `v1.0.0`, deploy prod, ghi digest | Kiểm tra cuối trên prod | **Nộp bản cuối trước 12:00** |

**Thứ tự cắt nếu trễ**: ảnh biên lai (vision) → kênh ngân hàng giả lập (để ở slide) → đọc to → màn CSKH (giữ bản thẻ tối thiểu). **Không cắt**: Hộ Vệ, hoàn trả khép kín, Tấm Khiên, tua giờ, canary.

### Definition of done cho 3 cảnh demo
1. Gõ 20.000.000 cho "Mẹ" → trong ≤2 giây hiện câu hỏi lại kèm gợi ý 2.000.000 → bấm Sửa → giao dịch đúng.
2. Chuyển nhầm sang ví B → "Tôi chuyển nhầm" → B thấy yêu cầu có huy hiệu → bấm Hoàn tiền → số dư A khôi phục, timeline có hash. Thử gửi `/accept` kèm `amount` bằng curl → bị trả 422.
3. Chạy kịch bản người lạ → nhận 500k + tin "trả vào STK khác kèm 50k phí" → cảnh báo đỏ, nêu đủ ba dấu hiệu. Giám khảo tự gõ thêm tin nhắn khác → vẫn được phân loại.

---

## 9. Nâng cấp thêm được gì

Xếp theo giá trị với tiêu chí chấm (Sáng tạo / Hoàn thiện / Tác động) so với công sức.

| # | Nâng cấp | Vì sao đáng làm | Công sức | Khuyến nghị |
|---|---|---|---|---|
| 1 | **Tua đồng hồ sandbox** | Không có nó thì giám khảo không thấy được luồng nhắc 24h/72h/7 ngày, tức một nửa phần "agent" | Thấp | **Bắt buộc** (đã có trong lịch) |
| 2 | **Sandbox 1 chạm + QR mở vai người nhận trên điện thoại** | Giám khảo tự thử không cần tài khoản; đúng yêu cầu "dùng thử được" | Thấp | **Bắt buộc** |
| 3 | **Màn CSKH Copilot** (thẻ vụ việc + đề xuất bước tiếp) | Đề bài là *"Future Workspace… đội ngũ fintech làm việc"*. Phần này trực tiếp trả lời câu đó, nhưng idea gốc đang để ở cuối danh sách cắt | Trung bình | **Nâng lên ưu tiên cao** |
| 4 | **Timeline có hash nối chuỗi** in trên PDF | Biến "yêu cầu có dấu thời gian" từ lời hứa thành thứ kiểm chứng được; giám khảo kỹ thuật sẽ đánh giá cao | Thấp | Làm |
| 5 | **Kiểm tra biên lai bằng ảnh** (vision): người nhận tải ảnh "biên lai chuyển nhầm" lên, agent đối chiếu với sổ cái | Nhắm thẳng chiêu lừa biên lai giả đã được báo chí nêu; demo rất ấn tượng | Trung bình | Làm nếu kịp T7 |
| 6 | **"Hỏi tên chủ TK trước khi chuyển"**: với kênh ngân hàng, mô phỏng tra tên chủ tài khoản (như truy vấn tên qua Napas) rồi so với tên trong danh bạ | Chặn nhầm người ngay tại nguồn; giá trị cao khi triển khai thật | Thấp | Làm (mô phỏng) |
| 7 | **Tín hiệu mạng lưới**: một tài khoản gửi "nhầm" cho nhiều người hoặc yêu cầu hoàn trả bất thường → gắn cờ trên màn CSKH | Thêm góc An ninh/Chống lừa đảo ở quy mô hệ thống, tăng điểm "tác động" | Trung bình | Seed sẵn một cụm để demo trên màn CSKH |
| 8 | **Mã xác minh yêu cầu**: mỗi yêu cầu hoàn trả có mã 6 ký tự; ai gọi điện tự xưng "chuyển nhầm" thì người nhận hỏi mã | Đơn giản, người lớn tuổi dễ hiểu | Thấp | Làm |
| 9 | Học từ phản hồi "Đúng rồi" | Giảm cảnh báo thừa theo thời gian; có số liệu để trình bày | Thấp | Làm (đã có trong §4.1) |
| 10 | Chế độ "người thân bảo trợ": giao dịch rủi ro cao của bố mẹ thì báo cho con | Hay, nhưng làm phình phạm vi và động tới quyền riêng tư | Cao | **Chỉ để ở slide "hướng phát triển"** |
| 11 | Trợ lý giọng nói đầy đủ | Rủi ro kỹ thuật cao trong 1 tuần | Cao | Không làm |

Nhóm nên nhấn mạnh trong slide: **"Phần chạm vào tiền là luật cứng, AI lo phần hiểu và nói"** (§1), cùng bảng điểm công khai cả tỷ lệ cảnh báo thừa. Hai điểm này trả lời trước câu hỏi "AI sai thì sao?" mà một hội đồng gồm CTO và các trưởng nhóm AI chắc chắn sẽ hỏi.

---

## 10. Câu hỏi gửi BTC (hạn 23:59 27/11)
1. Có được dùng ví và ngân hàng **mô phỏng** với dữ liệu tổng hợp không, hay cần tích hợp tài nguyên nào của BTC?
2. Có giới hạn gì khi dùng LLM thương mại bên ngoài (Claude qua AWS Bedrock) không?
3. BTC có số liệu, dù là ước lượng, về số phiếu hỗ trợ "chuyển nhầm" và tỷ lệ thu hồi không?
4. *(Thêm)* Nếu sản phẩm cần **khởi động lại** hạ tầng (cùng một bản build, không đổi code) trong khoảng 03/12–11/12 thì có bị coi là sửa bài không?
