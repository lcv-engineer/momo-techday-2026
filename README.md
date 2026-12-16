# Thủ quỹ AI

Bài dự thi MoMo Tech Contest 2026. Agent lo trọn phần việc của người thủ quỹ trên tính năng Quỹ: đòi tiền, giữ giao kèo, chi minh bạch, chốt sổ công bằng. Đây là ví mô phỏng với dữ liệu tổng hợp, không kết nối hệ thống thật của MoMo hay ngân hàng nào.

> Tên gọi khi trình bày (slide): **Trip Buddy**. Mã nguồn và giao diện app hiện vẫn dùng tên **Thủ quỹ AI**.

**Tài liệu chi tiết**

| Tài liệu | Nội dung |
|---|---|
| [idea-thu-quy-ai.md](idea-thu-quy-ai.md) | Ý tưởng: vấn đề, giải pháp |
| [business-logic-thu-quy-ai.md](business-logic-thu-quy-ai.md) | Luật nghiệp vụ (BL) và **mọi quyết định có ngày** (vd. "quyết định 03/12") |
| [tech-spec-thu-quy-ai.md](tech-spec-thu-quy-ai.md) | Tech spec (TS): dữ liệu, API, việc theo lịch |
| [design-thu-quy-ai.md §A9](design-thu-quy-ai.md#a9-sơ-đồ-hệ-thống-tech-stack-và-giao-tiếp) | Sơ đồ kiến trúc, triển khai AWS, tech stack |
| [ai-agents-thu-quy-ai.md](ai-agents-thu-quy-ai.md) | Hệ thống 6 agent, Orchestrator, Guard |
| [momo-techday-2026-research.md](momo-techday-2026-research.md) | Thể lệ cuộc thi |

Comment trong code ghi nguồn của luật theo dạng `BL §7.5`, `TS §5`, `quyết định 03/12`: mở tài liệu tương ứng để biết vì sao code làm vậy.

## Sản phẩm làm gì

Một chuyến đi nhóm đi qua 5 giai đoạn (thanh tiến trình trên màn demo, cột `trips.phase`):

| Giai đoạn | Người dùng làm | Hệ thống làm |
|---|---|---|
| 1. Lên kế hoạch (`planning`) | Nhắn một câu: "Đi Đà Lạt 3 ngày, 3tr/người, 2 tháng nữa"; chọn vé, chỗ ở, điểm; cả nhóm biểu quyết kế hoạch và mức dự phòng | Router hiểu câu, thiếu thì hỏi lại; code tra giá từ danh mục, tính dự toán và mức góp |
| 2. Tích lũy (`collecting`) | Chủ quỹ xác nhận lập quỹ; thành viên góp một chạm / QR, xin chia đợt hoặc lùi hạn | Mở kỳ góp theo lịch, nhắc riêng người chậm góp, đối soát chuyển khoản |
| 3. Chốt quỹ (`pre_trip`) | Không cần làm gì | Tới hạn chốt: tự mua vé theo kế hoạch đã duyệt, xuất vé cho từng người, nhắc giờ đi |
| 4. Đang đi (`traveling`) | Ai trả thì gửi bill; mọi người xác nhận Đúng / Tôi không dùng / Bill sai | Đọc bill, chia tiền, biểu quyết khi có tranh chấp, ngân sách sống mỗi sáng |
| 5. Tất toán (`settling` → `closed`) | Mỗi người xem số được hoàn / phải góp thêm, bấm OK | Tính số dư từng người, mở QR góp thêm, tự hoàn tiền dư về ví, viết báo cáo |

Ngoài chuyến đi, app còn có quỹ góp theo dịp (mừng cưới, sinh nhật) dùng chung phần góp, nhắc, đối soát.

## Kiến trúc

![Kiến trúc prod và đường đi của một tin nhắn agent](docs/architecture.svg)

```
 Trình duyệt (Next.js)                      AWS ap-southeast-2 (prod) / Docker Compose (local)
 ┌─────────────────┐   HTTP + polling 1,5s  ┌──────────────┐        ┌──────────────┐
 │ web/            │ ─────────────────────▶ │ api (Axum)   │ ─────▶ │ Postgres 16  │ ◀── worker (Tokio)
 │ 2 điện thoại:   │                        │ routes/*     │  SQLx  │ sổ cái, quỹ, │     jobs/*: nhắc góp,
 │ chủ quỹ, thành  │                        └──────┬───────┘        │ phiếu, bill, │     mở kỳ, chốt quỹ,
 │ viên            │                               │ ai crate        │ jobs, tin    │     tất toán…
 └─────────────────┘                               ▼                 └──────────────┘
                                          ┌──────────────────┐
                                          │ Claude (Haiku /  │  chỉ trả JSON đúng khuôn,
                                          │ Sonnet)          │  không có quyền ghi dữ liệu
                                          └──────────────────┘
```

Các crate Rust xếp theo tầng, tầng trên chỉ gọi tầng dưới:

```
api, worker      HTTP và việc theo lịch: nhận yêu cầu, kiểm quyền, gọi store
   │      └──▶ ai        gọi LLM, kiểm khuôn JSON, lỗi thì trả câu mẫu (không biết DB)
   ▼
store            mọi truy cập Postgres: sổ cái, kỳ góp, phiếu, bill, tất toán…
   ▼
domain           luật thuần (không DB, không mạng, không đồng hồ): tiền, chia bill, đếm phiếu, số dư
```

**Một tin nhắn đi qua hệ thống** (`POST /agent/message`, [crates/api/src/routes/agent.rs](crates/api/src/routes/agent.rs)):

1. Lưu câu người dùng vào `messages` **trước** khi gọi AI.
2. Agent Router ([crates/ai/src/router.rs](crates/ai/src/router.rs)) xếp câu vào một ý định cố định (lên kèo, đổi kế hoạch, chia bill, hỏi tình hình…), trả JSON đúng schema.
3. Guard ([crates/domain/src/guard.rs](crates/domain/src/guard.rs)): số tiền AI trả về phải có trong câu gốc; sai khuôn coi như AI lỗi.
4. Code dựng kết quả: thẻ kế hoạch, câu hỏi lại, hoặc **proposal**. Việc làm đổi tiền không bao giờ chạy thẳng: người dùng bấm xác nhận ([routes/proposals.rs](crates/api/src/routes/proposals.rs)) hoặc cả nhóm biểu quyết ([store/src/votes.rs](crates/store/src/votes.rs)) rồi `store` mới ghi sổ.
5. AI lỗi, quá giờ hoặc sai khuôn → câu mẫu; `LLM_PROVIDER=none` chạy toàn bộ app không cần AI.

**Việc theo lịch**: mọi thứ "tới giờ thì làm" (nhắc góp, mở kỳ, hạn chốt, nhắc giờ đi, 12 giờ xác nhận bill, 48 giờ xác nhận tất toán…) là một dòng trong bảng `jobs` với `kind` và `run_at_sim`. Worker lấy việc đến hạn (`SKIP LOCKED`) và chạy hàm tương ứng trong [crates/worker/src/jobs/mod.rs](crates/worker/src/jobs/mod.rs).

## Nguyên tắc cần giữ khi sửa code

- **AI không chạm vào tiền.** Crate `ai` không có quyền ghi; mọi số tiền, số dư, phần chia do `domain` / `store` tính. Câu AI viết (báo cáo, Wrapped) chỉ được dùng số có trong dữ liệu đầu vào ([crates/ai/src/narrate.rs](crates/ai/src/narrate.rs)).
- **Sổ cái hai bút toán.** Số dư một tài khoản = tổng `ledger_entries.delta`; mỗi giao dịch ghi đúng 2 dòng tổng bằng 0 và có khóa chống trùng (`idempotency_key`). Chuyển tiền chỉ qua `store::execute_transfer`.
- **Σ số dư từng người = tiền quỹ còn lại** (BL §7.7). Smoke test kiểm bất biến này ở nhiều bước; thêm loại khoản chi mới thì phải giữ nó.
- **Đồng hồ sandbox.** Mỗi phiên demo có đồng hồ riêng tua được. Logic nghiệp vụ dùng `ctx.session.now()` (api) hoặc `job.now` (worker), không dùng `Utc::now()`.
- **Lỗi trạng thái trả 409.** `StoreError::State("…")` (đã mua, đã đóng, quá giờ…) → HTTP 409 với câu tiếng Việt hiện thẳng lên màn hình, nên viết câu cho người dùng đọc.
- **Quyết định mới ghi vào BL** kèm ngày, và comment trong code trỏ về đó.

## Cấu trúc thư mục

```
momo-techday-2026/
├── Cargo.toml                    Rust workspace, dependency dùng chung
├── rustfmt.toml                  định dạng Rust (max_width 120)
├── docker-compose.yml            local: db (Postgres 16), api, worker, web
├── docker-compose.prod.yml       chồng lên khi chạy prod trên EC2 (RDS, Secrets Manager)
├── Dockerfile                    image distroless cho api và worker
├── .env.example                  biến môi trường mẫu; .env không commit
├── .github/workflows/            ci.yml (fmt, clippy, test, smoke, web), deploy.yml (CI xanh → EC2)
├── migrations/                   0001…0031, schema Postgres (SQLx), api tự chạy khi khởi động
├── scripts/                      smoke.sh (E2E), staging.sh, prod.sh, lambda.sh, aws-*.sh
│
├── crates/
│   ├── domain/src/               LUẬT THUẦN, có unit test
│   │   ├── money.rs, ledger.rs     kiểu tiền, bút toán
│   │   ├── plan.rs                 dự toán, mức góp, phần còn thiếu
│   │   ├── obligation.rs           trạng thái phần góp; installment.rs chia đợt
│   │   ├── reconcile.rs            khớp chuyển khoản theo mã góp
│   │   ├── vote.rs, threshold.rs   đếm phiếu; ngưỡng phải biểu quyết trước khi chi
│   │   ├── bill.rs                 chia bill (món riêng, món chung, VAT, phí, giảm giá)
│   │   ├── allowance.rs            ngân sách sống mỗi ngày khi đang đi
│   │   ├── confirm.rs, settlement.rs  xác nhận và số dư khi tất toán
│   │   └── guard.rs                kiểm đầu ra AI
│   │
│   ├── ai/src/                   AI GATEWAY (6 agent), không biết DB
│   │   ├── client.rs, structured.rs  gọi Claude API / Bedrock / tắt; schema từ struct, timeout, câu mẫu
│   │   ├── router.rs               Router: hiểu câu, chọn ý định
│   │   ├── planner.rs, plan_edit.rs  Planner: lên và sửa kế hoạch
│   │   ├── receipt.rs, bill.rs     Bill: đọc ảnh bill; ngoại lệ chia bill
│   │   ├── reconcile.rs            Đối soát: đoán khoản góp của chuyển khoản không mã
│   │   ├── research.rs             Tra cứu: điểm đến mới (Sonnet + web search)
│   │   └── narrate.rs              Reporter: viết câu quanh số liệu code đã tính
│   │
│   ├── store/src/                TRUY CẬP POSTGRES, dùng chung cho api và worker
│   │   ├── ledger.rs, periods.rs   sổ cái; kỳ góp và phần góp
│   │   ├── votes.rs, proposals.rs  biểu quyết (và hệ quả khi đóng); thẻ chờ chủ quỹ xác nhận
│   │   ├── buffer.rs               phiếu mức dự phòng, lập quỹ chuyến đi, đổi kế hoạch đã duyệt
│   │   ├── purchases.rs, tickets.rs  mua dịch vụ bằng tiền quỹ; vé từng người, khiếu nại
│   │   ├── bills.rs, bill_confirm.rs  bill và chia bill; cả nhóm xác nhận bill
│   │   ├── swipe.rs                quẹt chung từ quỹ, ngân sách sống
│   │   ├── settlement.rs, carry.rs  tất toán, tự hoàn tiền; tiền sang chuyến sau
│   │   ├── leave.rs, progress.rs   rút khỏi chuyến; kiểm tiến độ sau mỗi kỳ
│   │   ├── schedule.rs, trip_remind.rs  lịch giờ Việt Nam; nhắc giờ đi
│   │   └── jobs.rs, messages.rs, llm.rs  hàng đợi việc; tin nhắn; nhật ký gọi LLM
│   │
│   ├── api/src/                  HTTP API (Axum)
│   │   ├── routes/mod.rs           bảng route (đọc file này trước để thấy toàn bộ API)
│   │   ├── routes/*.rs             mỗi nhóm tính năng một file (xem bảng dưới)
│   │   ├── ctx.rs                  phiên sandbox + người đang thao tác (header X-Acting-User)
│   │   ├── error.rs                ApiError → mã HTTP
│   │   └── receipts.rs, rate_limit.rs, turnstile.rs  ảnh bill (S3/Postgres), giới hạn tần suất, chống bot
│   │
│   ├── worker/src/jobs/          VIỆC THEO LỊCH, mỗi loại một file; mod.rs chọn theo jobs.kind
│   └── receipt-lambda/           Lambda đọc bill: S3 → Claude → DynamoDB (tùy chọn)
│
└── web/src/
    ├── app/page.tsx              màn demo: cột nhóm, 2 điện thoại, bảng điều khiển demo
    ├── app/pay/, app/shop/       trang góp qua QR; trang quán giả lập cho quẹt chung
    ├── lib/api.ts                client gọi API + TOÀN BỘ kiểu dữ liệu (đổi API thì sửa ở đây)
    ├── lib/useAction.tsx         nút gọi API: chống bấm 2 lần, hiện câu báo
    └── components/               mỗi màn / thẻ một file (xem bảng dưới)
```

## Tìm code theo tính năng

| Tính năng | API (`crates/api/src/routes/`) | Logic (`crates/store/src/`) | Việc theo lịch (`worker/src/jobs/`) | Giao diện (`web/src/components/`) |
|---|---|---|---|---|
| Chat với agent, lên kèo | `agent.rs`, `trips.rs` | `buffer.rs` | | `MemberPhone.tsx`, `KickoffConfirm.tsx` |
| Kế hoạch, lịch trình, đổi điểm / vé | `trips.rs`, `plan_edit.rs` | `buffer.rs` | `trip_remind.rs` | `PlanView.tsx`, `SightChange.tsx`, `TransportChange.tsx`, `SwipeRow.tsx` |
| Biểu quyết | `votes.rs` | `votes.rs` | `vote_close` (trong `mod.rs`) | `FeedCard.tsx` |
| Việc chờ chủ quỹ duyệt | `proposals.rs`, `funds.rs` (feed) | `proposals.rs` | | `OwnerView.tsx` |
| Góp quỹ, nhắc góp, chia đợt | `funds.rs`, `obligations.rs`, `pay.rs`, `payments.rs` | `periods.rs`, `progress.rs` | `period.rs`, `remind.rs`, `cash.rs` | `FundView.tsx`, `NeedTime.tsx`, `QrCode.tsx` |
| Chốt quỹ, mua vé, vé của tôi, khiếu nại | `purchases.rs`, `tickets.rs` | `purchases.rs`, `tickets.rs` | `lock.rs`, `purchase.rs` | `BookingList.tsx`, `MyTickets.tsx` |
| Bill và xác nhận bill | `expenses.rs` | `bills.rs`, `bill_confirm.rs` | `bill.rs`, `bill_confirm_*` (trong `mod.rs`) | `BillView.tsx`, `BillConfirm.tsx` |
| Đang đi: quẹt chung, ngân sách sống | `swipe.rs` | `swipe.rs` | `swipe.rs` | `TravelView.tsx` |
| Tất toán, báo cáo | `settlement.rs` | `settlement.rs`, `carry.rs` | `settle.rs` | `SettleView.tsx` |
| Rút khỏi chuyến | `leave.rs` | `leave.rs` | | `PlanView.tsx` (giao kèo) |
| Sandbox, tua đồng hồ, sự cố giả lập | `sandbox.rs`, `tickets.rs` | | | `app/page.tsx` |

## Dữ liệu chính

| Nhóm | Bảng |
|---|---|
| Phiên demo, người, ví | `sandbox_sessions`, `users`, `accounts`, `group_members` |
| Tiền | `transactions`, `ledger_entries` (sổ cái), `payments` (tiền vào quỹ) |
| Quỹ và góp | `funds`, `fund_members`, `periods`, `obligations` (phần góp từng người từng kỳ) |
| Chuyến đi | `trips` (giai đoạn, ngày đi), `plan_items`, `plan_changes`, `service_catalog` (giá vé, chỗ ở, điểm), `price_tiers`, `destination_research` |
| Quyết định của nhóm | `votes`, `ballots`, `proposals`, `pending_intents` |
| Mua và vé | `tickets`, `complaints` |
| Bill | `expenses`, `expense_items`, `expense_present`, `item_claims`, `item_exclusions`, `bill_confirms`, `expense_objections`, `receipts` |
| Tất toán | `settlement_confirms`, `carry_choices`, `trip_leaves` |
| Hệ thống | `messages` (tin nhóm + tin riêng + thẻ), `jobs` (việc theo lịch), `llm_calls` (nhật ký gọi AI) |

Migration chỉ **thêm mới**, không sửa file đã chạy (SQLx kiểm checksum; sửa file cũ làm api không khởi động được).

## Quy ước code

**Rust**
- `cargo fmt` theo [rustfmt.toml](rustfmt.toml) (dòng tối đa 120); `cargo clippy --workspace --all-targets -- -D warnings` phải sạch (CI chặn).
- Mỗi file mở đầu bằng comment `//!` nói file làm gì và trỏ về luật (`BL §…`, `TS §…`, `quyết định dd/mm`). Comment và câu hiện cho người dùng viết tiếng Việt.
- SQL viết bằng `sqlx::query` / `query_as` (kiểm lúc chạy), không cần DB khi build.
- Luật không cần DB đặt ở `domain` kèm unit test; `store` chỉ đọc / ghi và gọi `domain`.

**Web (TypeScript)**
- `npx prettier --write`, `npm run lint` (ESLint), `npx tsc --noEmit` phải sạch.
- Kiểu dữ liệu API khai báo một chỗ ở [web/src/lib/api.ts](web/src/lib/api.ts), khớp JSON của route Rust.
- Mỗi màn / thẻ là một component; nút gọi API dùng `useAction` để có trạng thái bận và câu báo.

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

## Deploy prod

Một máy EC2 (`ap-southeast-2`) chạy Docker Compose: `api`, `worker`, `web` và Cloudflare Quick Tunnel. Postgres ở RDS, bí mật ở Secrets Manager, quyền AWS qua instance profile (không có access key). Security group của EC2 không mở cổng vào; vào máy bằng Session Manager.

**Dựng hạ tầng một lần**, chạy trong AWS CloudShell. Biến shell mất khi CloudShell hết phiên, nên chạy liền một lượt.

```bash
export AWS_REGION=ap-southeast-2
VPC=$(aws ec2 describe-vpcs --filters Name=is-default,Values=true --query 'Vpcs[0].VpcId' --output text)
ACCOUNT=$(aws sts get-caller-identity --query Account --output text)

# 1. DynamoDB đếm tần suất (TS §13). Đã tạo ngày 29/11; bảng đã có thì bỏ qua bước này.
aws dynamodb create-table --table-name thuquy-rate-limit \
  --attribute-definitions AttributeName=key,AttributeType=S --key-schema AttributeName=key,KeyType=HASH \
  --billing-mode PAY_PER_REQUEST
aws dynamodb wait table-exists --table-name thuquy-rate-limit
aws dynamodb update-time-to-live --table-name thuquy-rate-limit \
  --time-to-live-specification Enabled=true,AttributeName=ttl

# 2. Security group: EC2 không mở cổng vào; RDS chỉ nhận 5432 từ EC2
EC2_SG=$(aws ec2 create-security-group --group-name thuquy-ec2 --description "thuquy EC2 no inbound" \
  --vpc-id "$VPC" --query GroupId --output text)
RDS_SG=$(aws ec2 create-security-group --group-name thuquy-rds --description "thuquy RDS from EC2 only" \
  --vpc-id "$VPC" --query GroupId --output text)
aws ec2 authorize-security-group-ingress --group-id "$RDS_SG" --protocol tcp --port 5432 --source-group "$EC2_SG"

# 3. RDS Postgres 16, một AZ, không public. Giữ sao lưu 1 ngày: Free plan của AWS từ chối 7 ngày (TS §13)
DB_PASS=$(head -c 24 /dev/urandom | od -An -tx1 | tr -d ' \n')   # 48 ký tự hex, không cần escape trong URL
aws rds create-db-subnet-group --db-subnet-group-name thuquy --db-subnet-group-description "thuquy default VPC" \
  --subnet-ids $(aws ec2 describe-subnets --filters Name=vpc-id,Values="$VPC" --query 'Subnets[].SubnetId' --output text)
aws rds create-db-instance --db-instance-identifier thuquy-prod --engine postgres --engine-version 16 \
  --db-instance-class db.t4g.micro --allocated-storage 20 --storage-type gp3 --storage-encrypted \
  --master-username app --master-user-password "$DB_PASS" --db-name thuquy --db-subnet-group-name thuquy \
  --vpc-security-group-ids "$RDS_SG" --no-publicly-accessible --no-multi-az --backup-retention-period 1
aws rds wait db-instance-available --db-instance-identifier thuquy-prod   # vài phút
DB_HOST=$(aws rds describe-db-instances --db-instance-identifier thuquy-prod \
  --query 'DBInstances[0].Endpoint.Address' --output text)

# 4. Secrets Manager: DATABASE_URL + ANTHROPIC_API_KEY (dán key khi được hỏi, không hiện ra màn hình)
read -rsp "ANTHROPIC_API_KEY: " ANTHROPIC_API_KEY; echo
aws secretsmanager create-secret --name thuquy/prod --secret-string "$(jq -n \
  --arg db "postgres://app:$DB_PASS@$DB_HOST:5432/thuquy" --arg key "$ANTHROPIC_API_KEY" \
  '{DATABASE_URL: $db, ANTHROPIC_API_KEY: $key}')"
unset DB_PASS ANTHROPIC_API_KEY

# 5. IAM role cho EC2: Session Manager + đúng các quyền app dùng (TS §13)
aws iam create-role --role-name thuquy-ec2 --assume-role-policy-document \
  '{"Version":"2012-10-17","Statement":[{"Effect":"Allow","Principal":{"Service":"ec2.amazonaws.com"},"Action":"sts:AssumeRole"}]}'
aws iam attach-role-policy --role-name thuquy-ec2 --policy-arn arn:aws:iam::aws:policy/AmazonSSMManagedInstanceCore
aws iam put-role-policy --role-name thuquy-ec2 --policy-name app --policy-document "{\"Version\":\"2012-10-17\",\"Statement\":[
  {\"Effect\":\"Allow\",\"Action\":[\"dynamodb:UpdateItem\",\"dynamodb:GetItem\"],\"Resource\":\"arn:aws:dynamodb:$AWS_REGION:$ACCOUNT:table/thuquy-rate-limit\"},
  {\"Effect\":\"Allow\",\"Action\":\"secretsmanager:GetSecretValue\",\"Resource\":\"arn:aws:secretsmanager:$AWS_REGION:$ACCOUNT:secret:thuquy/prod-??????\"}]}"
aws iam create-instance-profile --instance-profile-name thuquy-ec2
aws iam add-role-to-instance-profile --instance-profile-name thuquy-ec2 --role-name thuquy-ec2
sleep 15   # instance profile mới cần vài giây mới dùng được

# 6. EC2 Ubuntu 24.04 ARM. Hop limit 2: container trong Docker cần thêm 1 bước mạng để tới IMDSv2 lấy credential.
AMI=$(aws ssm get-parameter --name /aws/service/canonical/ubuntu/server/24.04/stable/current/arm64/hvm/ebs-gp3/ami-id \
  --query Parameter.Value --output text)
ROOT_DEV=$(aws ec2 describe-images --image-ids "$AMI" --query 'Images[0].RootDeviceName' --output text)
cat > user-data.sh <<'EOF'
#!/bin/bash
fallocate -l 4G /swapfile && chmod 600 /swapfile && mkswap /swapfile && swapon /swapfile
echo '/swapfile none swap sw 0 0' >> /etc/fstab
apt-get update && apt-get install -y docker.io docker-compose-v2 docker-buildx git jq unzip
cd /tmp && curl -fsSL https://awscli.amazonaws.com/awscli-exe-linux-aarch64.zip -o awscliv2.zip \
  && unzip -q awscliv2.zip && ./aws/install
usermod -aG docker ubuntu
EOF
aws ec2 run-instances --image-id "$AMI" --instance-type t4g.small \
  --iam-instance-profile Name=thuquy-ec2 --security-group-ids "$EC2_SG" \
  --metadata-options HttpTokens=required,HttpPutResponseHopLimit=2 \
  --block-device-mappings "DeviceName=$ROOT_DEV,Ebs={VolumeSize=30,VolumeType=gp3}" \
  --user-data file://user-data.sh \
  --tag-specifications 'ResourceType=instance,Tags=[{Key=Name,Value=thuquy-prod}]' \
  --query 'Instances[0].InstanceId' --output text
```

**Lần đầu trên EC2:** EC2 → chọn `thuquy-prod` → Connect → chọn **SSM Session Manager** → Connect (đợi vài phút sau khi máy chạy để user-data cài xong). Đừng chọn EC2 Instance Connect: cách đó cần cổng 22 mà security group cố ý không mở.

```bash
sudo -iu ubuntu
ssh-keygen -t ed25519 -N "" -f ~/.ssh/id_ed25519 && cat ~/.ssh/id_ed25519.pub
# Dán public key vào GitHub → repo → Settings → Deploy keys → Add deploy key (không tick "Allow write access").
ssh-keyscan github.com >> ~/.ssh/known_hosts
git clone git@github.com:lcv-engineer/momo-techday-2026.git && cd momo-techday-2026
cat > .env <<'EOF'
LLM_PROVIDER=anthropic
LLM_MODEL=claude-haiku-5-5
AWS_REGION=ap-southeast-2
RUST_LOG=info
RATE_LIMIT_TABLE=thuquy-rate-limit
EOF
# Build lần đầu khoảng 10 phút (đo 29/11). Chạy nền để tab Session Manager có ngắt cũng không dừng build.
nohup bash scripts/prod.sh > ~/deploy.log 2>&1 &
tail -f ~/deploy.log   # thấy dòng "api: …" và "web: …" thì Ctrl+C (app vẫn chạy)
```

**Tự deploy (CI/CD):** mỗi lần workflow `ci` xanh trên `main`, workflow `deploy` assume role `thuquy-github-deploy` bằng OIDC (không access key) và gửi lệnh SSM để EC2 chạy `scripts/prod.sh`; job in ra địa chỉ api, web và gọi thử `/healthz`. Log build nằm ở `~/deploy.log` trên EC2. Dựng một lần: CloudShell → Upload file `scripts/aws-deploy.sh` → `bash aws-deploy.sh`, rồi chạy hai lệnh `gh variable set …` nó in ra ở máy mình. Chưa đặt biến `AWS_DEPLOY_ROLE` thì job deploy tự bỏ qua. Deploy tay: Actions → deploy → Run workflow.

**Deploy tay qua Session Manager:** `sudo -iu ubuntu`, rồi `cd momo-techday-2026 && nohup bash scripts/prod.sh > ~/deploy.log 2>&1 & tail -f ~/deploy.log` (tự `git pull` nhánh `main`). Kiểm tra từ máy mình: `bash scripts/smoke.sh <địa chỉ api>`.

**Kiểm tra prod có gọi Claude và DynamoDB thật không:**
- `curl <địa chỉ api>/healthz` trả `"model":"claude-haiku-5-5"` (không phải `none`).
- Trên EC2: `DB=$(aws secretsmanager get-secret-value --secret-id thuquy/prod --region ap-southeast-2 --query SecretString --output text | jq -r .DATABASE_URL); docker run --rm postgres:16 psql "$DB" -c "select route, model, fallback_used, error, input_tokens, output_tokens from llm_calls order by id desc limit 5;"; unset DB`. Gọi thật thì `fallback_used = f` và có token.
- Trong CloudShell: `aws dynamodb scan --table-name thuquy-rate-limit --query 'Items[].[key.S,n.N]' --output text` có khóa `llm#…` hoặc `pay#…`.

**Bill: S3 + Lambda** (TS §13). Ảnh bill lên S3, Lambda đọc bill bất đồng bộ, worker chép kết quả từ DynamoDB về Postgres.
1. Trên máy có Docker: `bash scripts/lambda.sh` → `target/lambda/receipt.zip` (Amazon Linux 2023, x86_64).
2. CloudShell → Actions → Upload file: tải lên `receipt.zip` và `scripts/aws-bill.sh`, rồi `bash aws-bill.sh receipt.zip`. Script tạo bucket riêng tư `thuquy-receipts-<account>`, role + hàm `thuquy-receipt` (đọc `ANTHROPIC_API_KEY` từ secret `thuquy/prod`), thêm policy `bill` cho role `thuquy-ec2`. Chạy lại để cập nhật mã Lambda.
3. Trên EC2 thêm hai dòng script in ra (`RECEIPTS_BUCKET=…`, `RECEIPT_LAMBDA=…`) vào `.env`, rồi chạy lại `scripts/prod.sh`.
4. Kiểm tra: gửi một bill ở màn Bill; trong CloudShell `aws logs tail /aws/lambda/thuquy-receipt --since 10m`; trên EC2 `llm_calls` có dòng `receipt.extract` với token.

**Snapshot RDS thủ công** (sao lưu tự động chỉ giữ 1 ngày), chạy trước các mốc quan trọng như buổi TechDay:
`aws rds create-db-snapshot --db-instance-identifier thuquy-prod --db-snapshot-identifier thuquy-prod-<tên-mốc>`.

Quick Tunnel đổi địa chỉ mỗi khi container `cloudflared` khởi động lại (kể cả khi reboot EC2): chạy lại `scripts/prod.sh` để build lại web với địa chỉ mới, và cập nhật QR/link đã gửi.

## Kiểm thử

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                       # unit test: domain, store, api, ai
bash scripts/smoke.sh http://localhost:8080  # 40 kịch bản E2E gọi API thật (cần api + worker đang chạy)
cd web && npx tsc --noEmit && npm run lint && npm run build
```

`scripts/smoke.sh` là tài liệu sống của luồng nghiệp vụ: mỗi bước in một dòng mô tả (vd. `23) Kết thúc chuyến → bảng số dư tự gửi…`) rồi kiểm kết quả. Đọc file này là cách nhanh nhất để hiểu một tính năng chạy từ đầu đến cuối. Chạy smoke với `LLM_PROVIDER=none` để kết quả không phụ thuộc AI. Thêm migration thì build lại cả `api` lẫn `worker` (worker từ chối chạy khi thấy migration lạ).

CI ([.github/workflows/ci.yml](.github/workflows/ci.yml)) chạy fmt, clippy, unit test, smoke test với Postgres, lint và build web (build có kiểm kiểu TypeScript) trên mỗi lần đẩy code; workflow `deploy` chỉ chạy khi CI xanh trên `main`.

## Dữ liệu (khai báo theo thể lệ)

- Mọi người dùng, giao dịch và tin nhắn đều là **dữ liệu tổng hợp**. Seed nằm trong `crates/api/src/routes/sandbox.rs`.
- Không dùng dữ liệu cá nhân thật. Tên người là tên tiếng Việt phổ biến được ghép ngẫu nhiên.

## Công nghệ, thư viện mã nguồn mở, công cụ AI

| Loại | Dùng |
|---|---|
| Backend | Rust, Axum 0.8, Tokio, SQLx 0.8, serde, schemars, reqwest, aws-sdk (Bedrock, S3, Lambda, DynamoDB, Secrets Manager) |
| Frontend | Next.js 15, React 19, TypeScript, Tailwind CSS 4 (khởi tạo bằng `create-next-app`) |
| Dữ liệu | PostgreSQL 16 (local: Docker; prod: Amazon RDS) |
| Hạ tầng | Docker Compose, GitHub Actions, AWS `ap-southeast-2` (EC2, RDS, Secrets Manager, SSM, DynamoDB, S3, Lambda), Cloudflare (Tunnel, Turnstile) |
| Mô hình AI trong sản phẩm | Claude qua Claude API (code còn hỗ trợ Amazon Bedrock): `claude-haiku-5-5` mặc định (Router, Planner, Bill, Đối soát, Reporter), `claude-sonnet-5-5` cho Tra cứu điểm đến mới |
| Công cụ AI dùng khi phát triển | Claude Code (hỗ trợ viết code và tài liệu) |

Tài sản có sẵn trước cuộc thi: không có. Toàn bộ mã nguồn được viết trong thời gian thi.
