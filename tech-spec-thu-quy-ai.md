# Tech Spec: Thủ quỹ AI

> Viết 27/11/2026, cập nhật 28/11/2026 theo bản business mới. **Nguồn sự thật về nghiệp vụ là [business-logic-thu-quy-ai.md](business-logic-thu-quy-ai.md)** (viết tắt "BL §x"). Spec này chỉ nói *làm thế nào*. Chỗ nào lệch nhau thì theo BL.
> **Hạn MVP: 02/12/2026.** Còn 5 ngày tính cả hôm nay (T7 28/11 → T4 02/12). Thể lệ: [momo-techday-2026-research.md](momo-techday-2026-research.md).
> Quy ước: **[Có sẵn]** đã có trong repo sau PR #3 (đã đọc và chạy). **[Mới]** phải làm.

---

## 0. Phạm vi MVP

| Mức | Hạng mục | BL | "Xong" nghĩa là |
|---|---|---|---|
| **Lõi** | Tạo quỹ bằng lời, góp ví + QR + tiền mặt có xác nhận, đối soát, nhắc riêng theo dịp, chi + hóa đơn, Quỹ minh bạch + biểu quyết (hết hạn không ai phản đối = đồng ý), báo cáo, tất toán có bước "OK / Sai chỗ này" | §6 | Chạy thật end-to-end, có câu mẫu dự phòng khi LLM lỗi |
| **P0** | Du lịch: lên kèo bằng một câu → kế hoạch + dự toán → vote → lập quỹ với mức góp tự tính → tích lũy hằng tháng → mua dịch vụ bằng tiền quỹ → trước chuyến (thiếu tiền) → đang đi (chụp bill, chia đều / theo món, ngoại lệ qua chat) → tất toán | §7.1–7.7 | Chạy thật, tua được đồng hồ theo tháng |
| **P0 wow** | Giao kèo, bản đồ hành trình, quẹt chung từ quỹ, ngân sách sống, Trip Wrapped | §7.2–7.3, §7.6, §7.8 | Chạy thật trong demo |
| **Người kẹt tiền** | Chia đợt → lùi hạn → Ví Trả Sau (giả lập); bảng chung chỉ hiện "đang hoàn thành phần góp" | §8.3 | Chạy thật trong demo |
| **P1 cơ bản** | Dịp (cưới, tang, sinh nhật) do agent suy từ câu tạo quỹ, sửa trên thẻ xác nhận, không có nút đổi dịp; tang: chủ quỹ duyệt tin trước khi gửi; gia đình: một màn báo cáo làm sẵn; sinh nhật: ẩn với người được tặng; kho hóa đơn | §8 | Mỗi mục một màn hoặc một hành động |
| **Giả lập** | Khung chat của Quỹ (trong MoMo, không thay Zalo, BL §6.2), danh mục dịch vụ và giá (vé xe, homestay, vé tham quan), Ví Trả Sau, ngân hàng | §6.2, §7.5 | Ghi rõ "giả lập" trên giao diện |
| Ngoài phạm vi | Zalo thật, đặt vé thật, cho vay thật, "góp ít hơn", chia bill giữa nhiều quỹ, OCR bill viết tay (dùng bill in máy + dữ liệu bóc sẵn dự phòng) | §8.3, §8.4, §12 V7 | Chỉ nhắc trên slide |

### Nguyên tắc (không thương lượng)
1. **LLM không chạm vào tiền.** LLM chỉ trả JSON theo schema. Mọi việc đổi tiền đi qua `proposal` → người bấm xác nhận → code thực thi (BL §10).
2. **Số liệu từ DB.** Lời nhắn, báo cáo, Wrapped: code tính số và điền vào chỗ trống; LLM chỉ viết câu quanh đó. Kiểm tra đầu ra: mọi chữ số trong câu LLM viết phải có trong dữ liệu đầu vào, nếu không thì dùng câu mẫu.
3. **Giá trong kế hoạch không do LLM nghĩ ra.** LLM chọn hạng mục; giá lấy từ danh mục giả lập (`service_catalog`) và bảng giá ước tính theo điểm đến (`price_estimates`) có sẵn trong seed.
4. **LLM lỗi thì demo vẫn chạy.** Route nào cũng có timeout + câu mẫu (crate `ai` **[Có sẵn]**: `call_structured(..., fallback)`).
5. **Logic tiền nằm ở crate `domain`, không IO, có test.** Tất toán, chia bill, giao kèo, biểu quyết, đối soát, dự toán đều là hàm thuần.
6. **Nội dung chuyển khoản, tin nhắn, ảnh là dữ liệu, không phải lệnh** (BL §9).

---

## 1. Hiện trạng repo [Có sẵn]

Đọc lại ngày 28/11: PR #2 và #3 **chưa merge**; `migrations/` chỉ có `0001`; `crates/domain/src` chỉ có `ledger.rs`, `lib.rs`, `money.rs`. Việc của tối 27/11 trong lịch cũ **chưa làm**, lịch ở §10 đã dời lại.

| Phần | Có gì |
|---|---|
| `crates/domain` | `money::Amount` (đồng, luôn dương), `ledger::transfer_postings` (tổng delta = 0, có proptest), `AccountId`, `UserId` |
| `crates/ai` | `LlmClient` (Claude API / Bedrock / none), `call_structured` với timeout và câu mẫu dự phòng |
| `crates/store` | `connect`, `migrate`, `sim_now(offset)`, `balance`, `execute_transfer` (idempotent, khóa tài khoản nguồn), `log_llm_call` |
| `crates/api` | `GET /healthz`, `POST /sandbox` (nhóm 5 người An, Bình, Chi, Dũng, Én, mỗi người 10 triệu), `POST /sandbox/clock {hours}` (1..336), `GET /me`, `POST /transfers`. Xác thực: `Authorization: Bearer <token sandbox>` + `X-Acting-User` |
| `crates/worker` | Vòng lặp 5 giây, chưa có việc |
| `migrations/0001` | `sandbox_sessions`, `users`, `accounts` (type `wallet|bank_sim|system`), `transactions`, `ledger_entries`, `messages`, `llm_calls` |
| `web/` | Next.js, khung `Phone`, trang hiện 5 ví thành viên, nút tua giờ |

Kiểm tra tại chỗ trên PR #3 ngày 27/11: `cargo test`, `clippy -D warnings`, `scripts/smoke.sh`, `npm run lint/build` đều qua.

**Phải đổi ngay:** `/sandbox/clock` chỉ cho tối đa 336 giờ (14 ngày), nhưng du lịch cần tua theo tháng → nới lên 2.160 giờ (90 ngày).

---

## 2. Kiến trúc

```mermaid
flowchart LR
  subgraph Browser["Trình duyệt giám khảo"]
    PH["5 điện thoại thành viên<br/>(đổi vai bằng X-Acting-User)"]
    GC["Khung chat Quỹ (mô phỏng)"]
    CP["Bảng điều khiển demo<br/>tua giờ · giả lập CK ngân hàng · reset"]
  end
  PAY["/pay/[code] và /shop/[id]<br/>mở bằng điện thoại thật qua QR"]

  subgraph API["api (Axum)"]
    AG["Agent: intent → proposal → confirm"]
    FC["Fund core: quỹ, thành viên, kỳ, nghĩa vụ, chia đợt"]
    RC["Reconciler + tiền mặt có xác nhận"]
    PL["Trip: kế hoạch, dự toán, mua dịch vụ, giao kèo"]
    EX["Chi + bill + biểu quyết + ngoại lệ"]
    ST["Tất toán có xác nhận · báo cáo · Wrapped"]
    CAT["Danh mục dịch vụ giả lập"]
  end
  D["domain (hàm thuần, có test)"]
  AI["ai (LLM gateway)"]
  W["worker: việc theo lịch"]
  DB[("Postgres")]
  LLM["Claude"]

  Browser --> API
  PAY --> API
  AG --> AI --> LLM
  FC & RC & PL & EX & ST --> D
  PL --> CAT
  API --> DB
  W --> DB
```

- Frontend polling 1,5 giây (`/funds/:id/feed`), không cần WebSocket.
- Ảnh hóa đơn tối đa 2 MB (trình duyệt nén ảnh lớn hơn). Prod: S3 + Lambda đọc bill (§13). Local (không đặt `RECEIPTS_BUCKET`): lưu `bytea` trong Postgres, `api` gọi `receipt.extract` trực tiếp ở nền **[Có, 30/11]**.
- Mỗi quỹ là một `account` loại `fund`. Góp = chuyển ví thành viên → ví quỹ qua `execute_transfer` **[Có sẵn]**. Chi và mua dịch vụ = ví quỹ → ví điểm bán / nhà cung cấp giả lập.
- Tiền mặt **không** đi qua sổ cái ví; chỉ là dòng `payments` có `cash_state`, và chỉ được tính khi `confirmed`.

---

## 3. Lõi nghiệp vụ trong `domain` [Mới]

Mỗi module là hàm thuần. Cột "Test" là bất biến hoặc ví dụ phải có test (proptest khi có thể).

| Module | Hàm chính | BL | Test |
|---|---|---|---|
| `obligation` | `status(due, paid_confirmed, arrangement) -> Unpaid/Partial/InProgress/Paid/Over` | §6.3 | Dư/trùng thành tín dụng, không mất đồng nào; tiền mặt `pending` không được tính |
| `installment` | `split(remaining, parts, first_due, lock_date) -> Vec<(amount, due)>` | §8.3 | Tổng các đợt = phần còn thiếu; không đợt nào quá hạn chốt; làm tròn 1.000đ, phần lẻ vào đợt cuối |
| `reconcile` | `match_by_code(memo, codes)`; quyết định khớp/"chưa rõ" theo độ tin cậy | §6.3 | Memo chứa câu ra lệnh không đổi kết quả |
| `vote` | `tally(eligible, ballots, expired) -> Open/Passed/Rejected/OwnerDecides`; `tally_options(eligible, counts, expired)` | §6.5 | **Không đóng sớm** (02/12): còn `Open` tới khi mọi người có quyền đã bầu hoặc hết hạn; rồi: không ai phản đối → Passed; có phản đối → đa số phiếu đã bỏ; hòa → `OwnerDecides` |
| `threshold` | `needs_vote(amount, balance, pct, abs, same_payee_24h)` | §6.5 | Cộng dồn chống chia nhỏ |
| `plan` | `estimate(items, buffer_pct) -> total`; `monthly_amount(total, people, months)` làm tròn lên 10.000đ; `shortfall(total, collected, purchased)` | §7.4, §7.5 | Ví dụ BL §7.4: 11.575.000 + 10% = 12.732.500 → 850.000đ/người/tháng (5 người, 3 tháng) |
| `bill` | `split(items, mode, present, exceptions, claims, extras) -> Result<Vec<Share>, Questions>` | §7.6 | Tổng phần chia = tổng bill; VAT/phí/giảm giá theo tỷ lệ món; món riêng chưa ai nhận → trả `Questions`, không tự đoán; món không ai nhận sau hạn → chia đều người có mặt |
| `settlement` | `balances(contribs, advances, shares) -> Vec<Balance>`; `payouts(balances, fund_balance)` | §7.7 | **Σ số dư = tiền quỹ còn lại**; ví dụ 1 BL §7.7 ra +1,0tr/+1,0tr/+1,2tr/−300k (quỹ 2,9tr); ví dụ 2 ra +900k/+1,4tr/−100k/+400k/+400k |
| `confirm` | `ready(members, confirms, deadline, now) -> Ready/Waiting/Disputed` | §6.7, §13 | Tất cả OK → Ready; hết 48h không ai "Sai chỗ này" → Ready; có "Sai chỗ này" → Disputed |
| `surplus` | `split(surplus, contribs, mode)`, làm tròn xuống 1.000đ, phần lẻ cho chủ quỹ | §6.7 | Ví dụ quỹ cưới BL §6.7 ra 33.000đ/người, lẻ 3.000đ |
| `pact` | `refund_on_leave(paid, any_purchase, my_share_nonrefundable, has_replacement)` | §7.3 | Đúng bảng 3 dòng ở BL §7.3; không bao giờ âm |
| `allowance` | `daily(remaining_on_site, days_left, people)`, làm tròn xuống 10.000đ | §7.6 | Không âm |

---

## 4. Dữ liệu: `migrations/0002_funds.sql` [Mới]

Không sửa `0001` nữa (đã sửa một lần ở PR #3). Mọi thay đổi từ giờ là migration mới.

```sql
ALTER TABLE accounts DROP CONSTRAINT accounts_type_check,
  ADD CONSTRAINT accounts_type_check CHECK (type IN ('wallet','bank_sim','system','fund'));
ALTER TABLE messages ADD COLUMN fund_id UUID, ADD COLUMN card JSONB,   -- thẻ xác nhận / biểu quyết
  ADD COLUMN status TEXT NOT NULL DEFAULT 'sent',                       -- draft (chờ chủ quỹ duyệt, dịp tang) | sent
  ADD COLUMN approved_by UUID NULL;
ALTER TABLE messages ALTER COLUMN to_user DROP NOT NULL;              -- NULL = tin vào nhóm
-- + mở rộng CHECK channel thêm 'group', 'agent' (câu người dùng gửi agent, §5)
ALTER TABLE llm_calls ADD COLUMN request JSONB, ADD COLUMN response JSONB,  -- request/response chỉ ghi khi LLM_CAPTURE=1 (§5)
  ADD COLUMN input_tokens INT, ADD COLUMN output_tokens INT;               -- luôn ghi, để tính chi phí LLM mỗi quỹ (§13)

funds(id, session_id, owner_id, account_id, kind one_off|trip|family|birthday, title,
      occasion happy|neutral|sensitive, transparent bool, vote_pct int, vote_abs bigint,
      split_mode equal|items, deadline_sim, honoree_id NULL,
      status draft|collecting|spending|confirming|closed|cancelled,
      surplus_mode by_share|equal|roll|keep, created_at_sim)
fund_members(fund_id, user_id, role owner|co|member, pact_accepted_at NULL,
             spend_enabled bool, daily_limit bigint NULL, left_at NULL)
periods(id, fund_id, no, due_at_sim)                              -- quỹ một lần: 1 dòng
obligations(id, period_id, user_id, amount_due, due_at_sim, pay_code UNIQUE,
            arrangement NULL|installment|deferred,                -- chia đợt: tách thành nhiều dòng
            parent_id NULL)                                       -- dòng gốc khi chia đợt
payments(id, fund_id, source wallet|bank_qr|cash|bnpl_sim, amount, memo, payer_name, payer_user_id NULL,
         tx_id NULL, obligation_id NULL, match code|ai|manual|none, confidence real NULL,
         cash_state pending|confirmed|disputed NULL, cash_reminders int DEFAULT 0, created_at_sim)
trips(fund_id, phase kickoff|planning|collecting|pre_trip|traveling|settling|closed,
      origin, destination NULL, people int, days int, budget_per_person bigint,
      depart_sim NULL, return_sim NULL, collect_day int, monthly_amount, lock_days, buffer_pct,
      alert_pct, plan jsonb NULL, pact jsonb NULL)
plan_items(id, fund_id, category transport|stay|food|activity|buffer, name, est_amount,
           catalog_id NULL, refundable bool, status planned|purchased|cancelled, expense_id NULL)
service_catalog(id, kind bus|flight|stay|ticket, destination, name, price, refundable bool)   -- seed, giả lập
price_estimates(destination, category, per_person_per_day)                                   -- seed, giả lập
trip_options(id, fund_id, destination, est_per_person, reason, source agent|member)          -- khi chưa có điểm đến
expenses(id, fund_id, created_by, payer fund|member, advanced_by NULL, amount, category, merchant,
         receipt_id NULL, no_receipt_reason NULL, plan_item_id NULL, split equal|items,
         status draft|voting|approved|rejected|paid|contested, tx_id NULL, created_at_sim)
expense_present(expense_id, user_id)                              -- người có mặt; mặc định cả nhóm
expense_items(id, expense_id, name, qty, price, kind shared|personal)
item_claims(item_id, user_id)
expense_exceptions(id, expense_id NULL, user_id, raw_text, parsed jsonb, applied bool)   -- "t không uống bia"
receipts(id, fund_id, mime, bytes bytea, extracted jsonb NULL)
votes(id, fund_id, subject plan|destination|expense|purchase|shortfall|pact_change|transparent_off|replacement,
      subject_id, closes_at_sim, status open|passed|rejected|owner_decides)   ballots(vote_id, user_id, choice)
settlement_confirms(fund_id, user_id, status ok|dispute, note NULL, at_sim)
proposals(id, session_id, fund_id NULL, user_id, intent, payload jsonb,
          status pending|confirmed|cancelled, created_at)
jobs(id, session_id, fund_id, kind, run_at_sim, payload jsonb, done_at NULL)
```

`0005_purchase_ready.sql` **[Có]**: `plan_items.ready_notified_at`. Chia đợt: dòng gốc giữ số phải góp và nhận tiền, mỗi đợt là dòng con (`parent_id`) chỉ để lên lịch nhắc; mọi truy vấn tổng chỉ lấy dòng gốc. `0003_vote_proposer.sql` **[Có]**: `votes.proposer_id` (ghi người đề xuất; từ 02/12 không còn dùng khi đếm phiếu). P1 thêm ở migration sau nếu cần: `users.birthday`.

**Không lưu:** lý do kẹt tiền của thành viên (chỉ lưu lựa chọn, BL §8.3). **Không lộ:** `payments.source = 'bnpl_sim'` và `obligations.arrangement` chỉ trả về cho chính người đó; chủ quỹ thấy `arrangement` (chia đợt / lùi hạn) nhưng không thấy `bnpl_sim`; người khác chỉ thấy "đang hoàn thành phần góp".

---

## 5. Agent và các route AI [Mới]

### Luồng một lượt
```
POST /agent/message {fund_id?, text}
  → lưu câu vào messages (channel 'agent') TRƯỚC khi gọi LLM; lưu lỗi → 500, không gọi LLM
  → ai::intent_route (structured) → {intent, params, missing[]}
  → missing không rỗng: trả câu hỏi lại (tối đa 2 lần, BL §6.2)
  → đủ: code dựng proposal (mọi số do code tính) → thẻ xác nhận
POST /proposals/:id/confirm → code thực thi trong một DB transaction
```
Không dùng vòng lặp tool-use: một lần gọi structured output mỗi lượt là đủ, rẻ, dễ có câu mẫu.

- **Lỗi lưu dữ liệu không được che bằng câu mẫu.** Câu mẫu chỉ dùng khi *LLM* lỗi (nguyên tắc 4). Lưu câu người dùng hoặc lưu proposal thất bại → trả lỗi thật cho client, không hiện thẻ rỗng hay thẻ mẫu. (Học từ learnharness: lưu đầu vào trước khi suy luận; lưu thất bại thì không suy luận.)
- **Xác nhận chỉ chạy một lần.** `confirm` / `cancel` khóa dòng `proposals` bằng `SELECT … FOR UPDATE` trong cùng transaction; chỉ chạy khi `status = 'pending'`, nếu không trả **409**. Lý do: 5 điện thoại cùng một trình duyệt, giám khảo có thể bấm hai lần. `execute_transfer` idempotent **[Có sẵn]** nhưng confirm còn ghi các bảng khác.

### Intent
`intent.route` trả về một trong các giá trị (enum đóng): `create_fund`, `kickoff_trip`, `edit_plan`, `book_items`, `bill_exception`, `need_time`, `query_status`, `other`. Tin nhắn trong khung chat của quỹ du lịch đang đi cũng đi qua route này để bắt ngoại lệ chia bill.

### Danh sách route
| Route | Vào | Ra (schema) | Timeout | Câu mẫu khi lỗi |
|---|---|---|---|---|
| `intent.route` | câu người dùng, tên thành viên, quỹ đang mở | `{intent, occasion, title, amount_per_member, deadline_days, destination, origin, people, days, budget_per_person, depart_in_months, split_mode, missing[]}` **[Có, 29/11]**; hạn và ngày đi tính tương đối từ `today` trong đầu vào. Chưa có: `total`, `honoree`, `members[]` | 8s (4s quá ngắn với Haiku 5.5: 2/5 lần quá giờ, đo 29/11) | Form thủ công |
| `trip.plan` | điểm đến, số người, số ngày, budget, **danh sách `service_catalog` + `price_estimates` của điểm đến** | `{days[{title, activities[]}], items[{catalog_id?, category, qty}]}`. Giá do code tra từ danh mục, LLM không ghi giá | 10s | Kế hoạch mẫu theo điểm đến |
| `plan.edit` | kế hoạch hiện tại, câu sửa ("bỏ canyoning, thêm BBQ") | `{remove[], add[{catalog_id?, category, name, amount?}]}` **[Có, 02/12]**: chỉ chủ kèo, chỉ khi đang vote kế hoạch; xác nhận xong xóa phiếu, vote lại 24h. `amount` chỉ khi người dùng ghi trong câu (Guard), ngoài danh mục mà không có số thì hỏi lại. Lịch trình theo ngày giữ nguyên | 5s | Sửa tay trên màn kế hoạch (bỏ / thêm từ danh mục / tự ghi số tiền) |
| `trip.suggest` | số người, budget, số ngày, mùa, nơi đi, **danh sách điểm đến seed** | `{options[3]{destination, reason}}`; chi phí ước tính do code tính | 8s | 3 điểm đầu trong seed |
| `remind.compose` | dịp, lần nhắc 1–3, `{{amount}}`, `{{deadline}}` | `{text}` | 3s | 3 dịp × 3 mức = 9 câu |
| `reconcile.match` | memo, tên người chuyển, số tiền, nghĩa vụ chưa khớp | `{obligation_id?, confidence}` | 3s | Vào "chưa rõ" |
| `receipt.extract` (ảnh) | ảnh bill | `{merchant, total, extras{vat, service, discount}, items[{name, qty, price, kind_guess shared|personal}], date}` | 10s | Dữ liệu bóc sẵn của bill demo, hoặc nhập tay |
| `bill.exception` | câu ngoại lệ, tên thành viên, các bill gần nhất và món của chúng | `{user_ids[], effect exclude_items|exclude_expense|claim_items, item_ids[], expense_id?, ambiguous bool}` | 4s | Agent hỏi lại bằng nút chọn |
| `hardship.reply` | tin riêng của thành viên | `{wants_help: bool}` | 3s | Nút chọn cố định |
| `report.narrate` | số liệu báo cáo | `{summary, highlights[]}` | 5s | Chỉ bảng số |
| `wrapped.caption` | số liệu Wrapped | `{lines[]}` | 5s | Câu mẫu |
| `gift.suggest` (P1) | ngân sách, sở thích | `{ideas[]}` | 5s | Danh sách seed |

- `bill.exception` chỉ **đề xuất** thay đổi; code kiểm mã, tính thử phần chia mới bằng `domain::bill::split` và trả thẻ xác nhận (proposal `bill_exception`) cho người nhắn **[Có, 02/12]**. Bấm Xác nhận thì code kiểm lại mã với bill hiện tại, áp, rồi báo phần chia mới cho người liên quan. `ambiguous = true` → agent hỏi lại trong nhóm (ví dụ 2 bún bò mà một người nhận), không tự đoán.
- Giao kèo **không do LLM viết**: code điền mẫu từ thông tin quỹ (BL §7.3); LLM chỉ viết một câu mở đầu.
- Dịp tang: `remind.compose` tạo tin ở `status = 'draft'`; chỉ gửi khi chủ quỹ duyệt (BL §6.4).
- **Kiểm tra số trong đầu ra:** mọi chữ số trong câu LLM viết phải xuất hiện trong dữ liệu đầu vào, nếu không thì dùng câu mẫu (nguyên tắc 2).
- **Ghi lại lời gọi LLM để gỡ lỗi:** `LLM_CAPTURE=1` (mặc định tắt) thì `log_llm_call` **[Có sẵn, phải mở rộng]** ghi thêm `request` (prompt + dữ liệu đầu vào) và `response` (đầu ra thô) vào `llm_calls`. Không ghi header, khóa API hay bytes ảnh (chỉ ghi `receipt_id`). Ghi thất bại không làm hỏng route (giống hiện tại: chỉ `eprintln!`). Dữ liệu có thể chứa tin riêng: không bật trên prod khi demo.
- **Hạn mức chi phí:** tối đa 200 lần gọi LLM mỗi sandbox mỗi giờ, quá thì dùng câu mẫu. Đếm qua bảng `llm_calls` **[Có sẵn]**.
- **Bộ thử:** 30 câu lên kèo / tạo quỹ, 20 câu ngoại lệ chia bill, 20 memo chuyển khoản (có 5 câu cài lệnh), 15 bill in máy (BL §12 V7). Lưu ở `crates/ai/tests/fixtures/`, chạy với `LLM_PROVIDER=anthropic` bằng tay, không chạy trong CI.

---

## 6. API [Mới]

Mọi route dưới đây cần `Bearer` + `X-Acting-User` như hiện tại, và kiểm tra người gọi là thành viên của quỹ.

```
POST /agent/message                  POST /proposals/:id/confirm | /cancel
POST /trips                          (form lên kèo thủ công, cũng là đường dự phòng khi Router lỗi)
GET  /funds                          GET  /funds/:id            (bảng trạng thái theo vai người xem)
GET  /funds/:id/feed?since=          (tin nhóm + tin riêng + thẻ, cho polling)

Quỹ và góp
POST /funds/:id/pact/accept
POST /funds/:id/cash {user_id, amount}        POST /payments/:id/cash-confirm {ok}   (chỉ người góp)
POST /payments/:id/assign {obligation_id}     (chủ quỹ gán khoản "chưa rõ")
POST /obligations/:id/need-time {option: installment|defer|bnpl, parts?: 2|3}   (bnpl chưa làm)
POST /funds/:id/leave

Du lịch
GET  /trips/:fund_id/plan                     POST /trips/:fund_id/phase {to}   (chủ quỹ; chỉ sang pha kế tiếp: collecting → pre_trip → traveling → settling)
POST /plan-items/:id/purchase                 (tạo proposal mua; chủ quỹ duyệt; vượt ngưỡng → vote)

Chi, bill, biểu quyết
POST /funds/:id/expenses (multipart: image, amount, payer member|fund, no_receipt_reason)   GET /funds/:id/expenses
GET  /expenses/:id                            GET  /expenses/:id/receipt   (ảnh, content-type đã kiểm)
PUT  /expenses/:id/items                      (sửa tay món + phần phụ, khuôn như receipt.extract; người gửi, chủ quỹ, đồng quản lý)
POST /expenses/:id/claims {item_ids[], excluded_item_ids[], present}   (phần của chính người gọi, thay lựa chọn cũ)
POST /expenses/:id/cancel                     (người gửi hủy, ví dụ bill trùng; bill quỹ đã chi thì không)
POST /expenses/:id/object                     (phản đối khoản ứng trên ngưỡng trong 24h; người đã góp, không phải người ứng)
POST /votes/:id/ballot {choice}
POST /messages/:id/approve                    (chủ quỹ duyệt tin dịp tang)

Tất toán
GET  /funds/:id/settlement                    (bảng số dư, mỗi người chỉ thấy chi tiết của mình)
POST /funds/:id/settlement/confirm {status: ok|dispute, note?}
POST /funds/:id/settle                        (chỉ chạy khi domain::confirm::ready = Ready)
POST /funds/:id/settlement/resend             (chủ quỹ gửi lại bảng sau khi sửa: xóa xác nhận cũ, hạn 48h mới)
GET  /funds/:id/report                        GET  /funds/:id/wrapped

Không cần đăng nhập (mở bằng điện thoại thật qua QR, chỉ là mô phỏng):
GET/POST /pay/:pay_code                       (góp như chuyển khoản ngân hàng)
GET/POST /shop/:swipe_code                    (điểm bán mô phỏng cho quẹt chung; mã quẹt riêng mỗi thành viên)
GET  /funds/:id/swipe                         (ngân sách sống, mã quẹt + hạn mức của mình; chủ quỹ thấy từng người)
POST /funds/:id/members/:user_id/swipe {enabled, daily_limit?}   (chủ quỹ bật / tắt quẹt chung)
POST /expenses/:id/swipe-approve              (thành viên khác duyệt khoản quẹt vượt hạn mức)
POST /funds/:id/settlement/carry {choice}     (keep = giữ phần dư cho chuyến sau, defer = trừ phần thiếu vào chuyến sau, null = như thường)
POST /trips {..., carry_from?}                ("Chuyến sau đi đâu?": quỹ mới nhận phần giữ lại của quỹ đã tất toán)

Bảng điều khiển:
POST /sim/bank-transfer {fund_id, memo, amount, payer_name}
POST /sandbox/clock {hours ≤ 2160}            POST /sandbox/reset
```

`/pay` và `/shop` dùng mã ngẫu nhiên dài (≥ 16 ký tự), hết hạn cùng sandbox, giới hạn 30 request/phút mỗi mã.

---

## 7. Worker [Mới]

Mỗi việc là một dòng trong `jobs`, lấy bằng `FOR UPDATE SKIP LOCKED` theo `run_at_sim <= sim_now(offset)`.

| Việc | Khi nào | Làm gì | BL |
|---|---|---|---|
| `remind` | Theo lịch nhắc của từng nghĩa vụ (gồm từng đợt khi chia đợt) | Gửi nhắc riêng nếu chưa đủ; bỏ qua 21:00–08:00; tối đa 3 lần; dịp tang 1 lần và tạo tin `draft` chờ chủ quỹ duyệt | §6.4 |
| `period_open` | Ngày góp hằng tháng | Tạo kỳ + nghĩa vụ, trừ tín dụng, lên lịch `remind` | §7.2 |
| `progress_check` | Sau mỗi hạn kỳ | Dưới 80% lộ trình → báo nhóm (không nêu tên); cập nhật bản đồ | §7.2 |
| `purchase_ready` | Sau mỗi khoản góp | Số dư ≥ giá hạng mục `planned` kế tiếp → báo "đủ tiền đặt X rồi" kèm nút tạo proposal mua | §7.5 |
| `lock_check` | Hạn chốt tiền | Đã tích + đã mua < dự toán → báo còn thiếu, mở vote phương án; nhắc riêng người còn nợ | §7.5 |
| `pact_late` | Trễ 2 kỳ liên tiếp | Hỏi riêng "còn đi không?" kèm chia đợt / lùi hạn | §7.3 |
| `vote_close` | `closes_at_sim` | `domain::vote::tally`; hết hạn không ai phản đối → thông qua; hòa → báo chủ quỹ quyết | §6.5 |
| `cash_reminder` | 24h và 48h sau khi ghi tiền mặt | Nhắc người góp xác nhận (tối đa 2 lần). **Không tự tính** khoản chưa xác nhận | §6.3 |
| `contest_window` | 24h sau chi gấp / ứng trước trên ngưỡng | Đóng cửa sổ phản đối | §6.5, §7.6 |
| `allowance` | 07:00 mỗi ngày khi đang đi | Báo ngân sách sống | §7.6 |
| `claim_timeout` | 12h sau khi bill có món chưa ai nhận | Món chưa ai nhận → chia đều cho người có mặt | §7.6 |
| `receipt_result` | Ngay sau khi gửi bill (khi có Lambda), hỏi lại mỗi 5 giây, tối đa 60 giây giờ thật | Chép kết quả Lambda từ DynamoDB (`receipt#<id>`) về `receipts.extracted` + `expense_items`, ghi `llm_calls`; quá hạn → nhập tay | §7.6 |
| `settle_confirm_timeout` | 48h sau khi gửi bảng số dư | `domain::confirm::ready`; Ready → mở nút tất toán cho chủ quỹ | §6.7, §13 |
| `birthday_open` (P1) | 10 ngày trước sinh nhật | Mở kỳ, ẩn với người có sinh nhật | §8.2 |

Tua đồng hồ xong, worker chạy hết các việc đến hạn ở nhịp kế tiếp, nên tua 1 tháng là thấy ngay kỳ góp mới và các lời nhắc.

---

## 8. Màn hình (web) [Mới]

| Màn | Nội dung |
|---|---|
| **Bảng demo** | 5 điện thoại thành viên (chọn 3 để hiện), khung chat Quỹ ở giữa, bảng điều khiển: tua +1 ngày / +1 tuần / +1 tháng, giả lập chuyển khoản ngân hàng (đúng mã, sai mã, thiếu, trùng), phiên mới |
| **Điện thoại** | Ô chat với agent (gõ hoặc nói qua Web Speech API `vi-VN`), thẻ xác nhận, thẻ biểu quyết, hộp tin riêng, nút góp 1 chạm, "Tôi cần thêm thời gian" → chia đợt / lùi hạn / Ví Trả Sau (giả lập) |
| **Kế hoạch** | Lịch trình theo ngày, bảng dự toán theo hạng mục (giá "giả lập", dự phòng 10%), cột "đặt trên MoMo", mức góp tự tính, nút vote, ô nhắn sửa kế hoạch |
| **Quỹ** | Tiến độ (không nêu tên người chưa đóng; người chia đợt hiện "đang hoàn thành phần góp"), danh sách đã đóng, tiền mặt "chờ xác nhận", khoản chi kèm hóa đơn, huy hiệu Quỹ minh bạch, thẻ "đủ tiền đặt X"; chủ quỹ thấy thêm hộp "chưa rõ", ai chưa đóng, tin dịp tang chờ duyệt |
| **Du lịch** | Bản đồ hành trình (SVG, xe chạy theo %), giao kèo + nút đồng ý, dịch vụ đã mua, ngân sách sống |
| **Bill** | Ảnh bill, các món đọc được (sửa được), món chung/riêng, người có mặt, ngoại lệ đã áp, câu agent hỏi lại, phần chia từng người, tổng khớp bill |
| **Tất toán** | Bảng của mình (đã góp, đã tiêu, số dư), nút "OK" / "Sai chỗ này", trạng thái xác nhận của nhóm (chỉ số người, không nêu tên), báo cáo thu chi so với dự toán |
| **Trip Wrapped** | Thẻ tổng kết, tải về PNG (vẽ bằng canvas phía trình duyệt) |
| **`/pay/[code]`, `/shop/[id]`** | Trang điện thoại thật mở từ QR |
| **P1** | Một màn mỗi mục: gia đình (báo cáo làm sẵn), sinh nhật, kho hóa đơn |

Không dùng logo hay tên "MoMo" trên giao diện (thể lệ). Trình bày là "ví mô phỏng". Màu: dùng tông hồng của MoMo (quyết định 01/12 của team, vì cuộc thi do MoMo tổ chức; trước đó spec ghi không dùng màu nhận diện, cần đối chiếu lại thể lệ). Màu định nghĩa một chỗ trong `web/src/app/globals.css` (`--color-brand-*`).

---

## 9. Kịch bản demo → API (video ≤ 3 phút)

Thể lệ: video tối đa 3 phút, phần quá 3 phút không được xem. Kịch bản dưới đây 170 giây. Cảnh 4 dùng nút tua; bản đồ hành trình hiện ở cảnh 3–4.

| # | Cảnh | Gọi gì | Giây |
|---|---|---|---|
| 1 | An nói: "Nhóm 5 người đi Đà Lạt 3 ngày 2 đêm, budget 3tr/người, chia theo món, đi sau 3 tháng" → kế hoạch + dự toán 12.732.500đ → cả nhóm vote | `agent/message` (`kickoff_trip`), `trip.plan`, `ballot` | 20 |
| 2 | Quỹ, QR và mức góp 850.000đ/tháng hiện ra; cả nhóm bấm đồng ý giao kèo | `proposals/confirm`, `pact/accept` | 15 |
| 3 | Giám khảo quét QR bằng điện thoại thật → bảng cập nhật, xe trên bản đồ chạy | `/pay` | 15 |
| 4 | Tua 1 tháng → Chi nhận nhắc riêng; Dũng nhắn "đang kẹt" → chọn chia đợt; bảng chung hiện "đang hoàn thành phần góp" | `clock`, worker `remind`, `need-time` | 25 |
| 5 | "Đủ tiền đặt homestay rồi" → vượt ngưỡng → vote → mua bằng tiền quỹ | worker `purchase_ready`, `purchase`, `ballot` | 20 |
| 6 | Đang đi: giám khảo quét QR quán, trả từ quỹ | `/shop` | 15 |
| 7 | Chụp 2 bill; nhắn "t với Bình uống bia thôi"; agent hỏi lại một món không rõ | `expenses` (ảnh), `agent/message` (`bill_exception`), `claims` | 25 |
| 8 | Bảng số dư từng người → mọi người bấm OK → báo cáo thu chi so với dự toán → tiền dư tự hoàn → Trip Wrapped | `settlement`, `settlement/confirm`, `settle`, `wrapped` | 25 |
| 9 | Tạo quỹ "Phúng viếng bố anh Nam" bằng một câu: agent nhận ra dịp tang, lời nhắc tế nhị chờ chủ quỹ duyệt | `agent/message` (`create_fund`), `remind.compose` | 10 |

Quỹ cưới, giao kèo khi có người rút, P1 gia đình và sinh nhật không có trong video; vẫn có trong sản phẩm để giám khảo tự thử.

---

## 10. Chia việc 28/11 → 02/12

Hai mảng việc chạy song song: **Code** (backend, AI, frontend, deploy) và **Dữ liệu + kiểm thử + sản phẩm** (seed, bill demo, bộ thử, đối chiếu số, kiểm tra app, slide, video).

**Sáng 28/11, bàn giao cho mảng dữ liệu** để làm song song không phải chờ: tên bảng và cột seed (§4); mẫu một ca thử (câu đầu vào + JSON mong đợi theo schema); cách chạy staging local.

Mảng dữ liệu chỉ làm phần có kết quả kiểm tra được (seed, ca thử, nháp câu mẫu, đối chiếu số); prompt và schema thuộc mảng Code, và mọi thứ được duyệt trước khi merge.

### Lịch
| Ngày | Code | Dữ liệu + kiểm thử + sản phẩm |
|---|---|---|
| **T7 28/11** | Merge PR #2, #3. Migration `0002`. `domain::plan`, `obligation`, `settlement`, `confirm` + test các ví dụ BL §7.4, §7.7. Nới `clock`. Tạo quỹ (proposal/confirm), góp ví, `/pay/:code`. Xem credit AWS có trả được Claude trên Bedrock không, rồi gửi thử 1 request Bedrock thật (`output_config.format`). Wireframe các màn chính | Seed danh mục + giá giả lập Đà Lạt sao cho dự toán ra 12.732.500đ. Chuyển 2 ví dụ tất toán BL §7.7 thành bảng số cho test. Kiểm tra app (V1–V4, V6, V8, V9); gửi khảo sát (V5) |
| **CN 29/11** | `intent.route` (gồm `kickoff_trip`), `trip.plan`, vote (`domain::vote` luật mới), lập quỹ từ dự toán, `/sim/bank-transfer`, Reconciler bước 1, tiền mặt có xác nhận, `period_open`, `remind`, `vote_close`, `cash_reminder`. Màn kế hoạch + vote, màn quỹ, bản đồ, giao kèo. Staging: chạy local, mở ra ngoài qua Cloudflare Tunnel. DynamoDB đếm tần suất cho `/pay` và hạn mức AI. **Tối: cảnh 1–4 chạy trên staging** | 40 câu thử (lên kèo, tạo quỹ) theo mẫu ca thử. Nháp 9 câu mẫu `remind.compose` (gồm tang). Tổng hợp khảo sát |
| **T2 30/11** | `installment` + `need-time`, `purchase_ready` + mua dịch vụ, `lock_check`, chi + hóa đơn, `threshold`, `domain::bill` + `expenses` + `claims`, `receipt.extract`, `bill.exception`. Màn chia đợt, thẻ "đủ tiền đặt", màn bill. Ghi `input_tokens`/`output_tokens` vào `llm_calls`. Test 2 worker chạy cùng lúc không xử lý trùng job. Ảnh bill lên S3; Lambda đọc bill (client `ai` thêm phần gửi ảnh). Dựng sẵn EC2 + RDS (sao lưu tự động 7 ngày) + DynamoDB + S3 + Lambda. **Tối: cảnh 5–7 chạy** | 2 bill demo (ảnh + JSON bóc sẵn dự phòng). Câu thử `bill.exception` và câu thử cài lệnh qua memo / bill / chat. Bắt đầu nội dung slide |
| **T3 01/12** | `/shop` + hạn mức, `allowance`, tất toán (`settlement`, `confirm`, `settle_confirm_timeout`), `surplus`, `wrapped`, dịp tang từ câu tạo quỹ + duyệt tin tang; P1 tối thiểu. Màn tương ứng. **14:00 đóng băng tính năng**, deploy prod theo §13: bản cuối lên EC2 (Docker Compose) + RDS, `cloudflared`, Turnstile, Access cho bảng giả lập, web lên Workers, cảnh báo ngân sách $50 / $80; snapshot RDS thủ công và diễn tập khôi phục một lần (§13) | Chạy toàn bộ bộ thử, báo lỗi. Đối chiếu số trên màn tất toán và Wrapped. Kịch bản quay 9 cảnh. **Tối: bug bash (cả hai mảng)** |
| **T4 02/12** | Sửa lỗi, smoke trên prod, **nộp MVP** | Chạy lại bộ thử trên prod; quay + dựng video ≤ 3 phút, slide (có 1 slide scale: kiến trúc §13 + chi phí LLM mỗi quỹ + test 2 worker), hướng dẫn A4 |

### Mốc kiểm tra mỗi tối
- **29/11:** cảnh 1–4 trên staging. Chưa đạt → bắt đầu cắt theo danh sách dưới ngay, không chờ tới 01/12.
- **30/11:** cảnh 5–7.
- **01/12 14:00:** đóng băng tính năng. Sau đó chỉ sửa lỗi.

Khối lượng code là rủi ro lớn nhất của lịch, nhất là ngày 01/12 vừa đóng băng vừa deploy: dựng EC2, RDS, DynamoDB, S3, Lambda từ tối 30/11 để 01/12 chỉ còn đẩy bản cuối. Mục 6 và 7 trong thứ tự cắt nên cắt đầu tiên nếu tối 29/11 trễ.

### Thứ tự cắt nếu trễ
1. `gift.suggest` → danh sách seed
2. Giọng nói → chỉ gõ
3. `plan.edit` bằng chat → sửa tay trên màn kế hoạch
4. `reconcile.match` bằng AI → chỉ khớp mã + chủ quỹ gán tay
5. Kho hóa đơn → chỉ danh sách trong màn quỹ
6. Quẹt chung từ quỹ → chủ quỹ trả từ quỹ (vẫn dùng `/shop`)
7. Gợi ý 3 điểm đến (khi chưa có điểm đến) → bắt buộc có điểm đến trong câu lên kèo
8. Lambda + S3 đọc bill → `api` gọi `receipt.extract` trực tiếp, ảnh lưu `bytea` như `0002`

**Không cắt:** lên kèo bằng một câu + kế hoạch + dự toán thành mức góp, QR cập nhật ngay, nhắc riêng theo dịp, chia đợt kín đáo, tiền mặt có xác nhận, mua dịch vụ bằng tiền quỹ, biểu quyết, chụp bill + ngoại lệ qua chat + hỏi lại, tất toán có xác nhận, tua đồng hồ.

---

## 11. An toàn

| Rủi ro | Chặn thế nào |
|---|---|
| Đổi vai bằng `X-Acting-User` | Chỉ dùng cho demo trong sandbox; server luôn kiểm tra user thuộc sandbox **[Có sẵn]** và là thành viên quỹ **[Mới]** |
| Gọi `confirm` hộ người khác | `proposal.user_id` phải bằng người gọi |
| Xác nhận tiền mặt hộ người khác | `cash-confirm` chỉ nhận từ đúng `payer_user_id` của khoản đó |
| Xác nhận bảng số dư hộ người khác | `settlement/confirm` chỉ ghi cho chính người gọi |
| Ảnh tải lên | Chỉ `image/jpeg|png|webp`, ≤ 2 MB, kiểm tra magic bytes, không phục vụ lại với content-type do client gửi |
| Lệnh cài trong memo / bill / tin nhắn | Nội dung chỉ đi vào trường dữ liệu của prompt; đầu ra là schema đóng; số tiền luôn do code tính. Có 5 ca thử trong bộ thử |
| Spam `/pay`, `/shop`, LLM | Giới hạn tần suất theo mã và theo sandbox; hạn mức gọi LLM |
| Lộ thông tin riêng | Truy vấn "ai chưa đóng" chỉ trả cho chủ quỹ; lý do kẹt tiền không lưu; `bnpl_sim` và chi tiết chia đợt chỉ trả cho chính người đó (§4) |

---

## 12. Rủi ro và việc chờ xác nhận

| Vấn đề | Ảnh hưởng tới kỹ thuật |
|---|---|
| Hạn mức Quỹ thật (BL V1) | Đặt trần ở cấu hình, mặc định 25 triệu/quỹ, cảnh báo khi dự toán vượt trần |
| QR theo từng người (BL V2) | Nếu MoMo không làm được thì slide nói đây là đề xuất; demo vẫn dùng mã góp riêng |
| Thành viên thanh toán từ quỹ (BL V6) | Không đổi code; chỉ đổi cách nói trên slide |
| Đọc bill thật kém (BL V7) | Demo dùng bill in máy + dữ liệu bóc sẵn dự phòng; cho sửa tay; chỉ chốt khi tổng khớp |
| Chia tiền với QR còn chạy không (BL V8) | Không đổi code; chỉ đổi bảng "MoMo đã có" trên slide |
| Trả vé bằng quỹ, ai được trả (BL V9) | Không đổi code (danh mục là giả lập); chỉ đổi cách nói trên slide |
| Mặc định chưa chốt (BL §13) | `vote` hòa → chủ quỹ, "đủ xác nhận" 48h, nhắc tiền mặt 2 lần, hạn chốt 14 ngày: để ở cấu hình, đổi không cần sửa code |
| LLM chậm khi demo | Timeout từng route ở §5, luôn có câu mẫu |
| Khối lượng code lớn so với thời gian | Seed, bộ thử, đối chiếu số tách thành mảng riêng; tối 29/11 trễ thì cắt ngay theo §10 (mục 6, 7 trước) |

---

## 13. Hạ tầng: AWS + Cloudflare

Hệ thống chạy khoảng 1 tháng, nhưng phải cho giám khảo thấy scale được. Ngân sách: $100 credit AWS.

**Chỗ chạy**
- **Prod:** AWS, vùng `ap-southeast-2` (Sydney, `.env.example`). Tài khoản nằm trong một AWS Organization; SCP chỉ cho dùng vùng này (kiểm 29/11: ở `ap-southeast-1` bị chặn EC2, RDS, DynamoDB, S3, Lambda, Secrets Manager; ở `us-east-1`, `us-west-2`, `ap-northeast-1` bị chặn EC2 và DynamoDB (chỉ thử hai dịch vụ này); ở `ap-southeast-2` được tạo/xóa DynamoDB, S3, Secrets Manager, EC2 dry-run, xem RDS và Lambda. Chưa thử tạo Lambda). Service Quotas cũng bị SCP chặn.
  - **Đã dựng thật 29/11** (account `788575282767`): DynamoDB `thuquy-rate-limit`, S3 `thuquy-receipts-788575282767` (code chưa dùng), RDS `thuquy-prod`, Secrets Manager `thuquy/prod`, IAM role + instance profile `thuquy-ec2`, EC2 `t4g.small` `thuquy-prod`. Prod đã chạy: `/healthz` báo `claude-haiku-5-5`, `llm_calls` có lượt gọi thật (`fallback_used = f`, có token), DynamoDB có khóa `llm#…`.
  - **Account đang ở Free plan của AWS:** tạo RDS với giữ sao lưu 7 ngày bị từ chối (`FreeTierRestrictionError`), 1 ngày thì được. Mức tối đa Free plan cho phép chưa tìm thấy trong tài liệu AWS. Các giới hạn khác của Free plan chưa biết; gặp thì ghi thêm vào đây.
  - **Một máy EC2** chạy Docker Compose giống hệt lúc chạy local: `api`, `worker`, `cloudflared`. `cloudflared` mở `api` ra ngoài qua Cloudflare Tunnel, nên security group không mở cổng vào nào.
  - **Quyết định 29/11:** chưa có domain nên prod dùng Quick Tunnel (như staging) và `web` cũng chạy trên EC2, chưa lên Workers; EC2 lấy code bằng deploy key chỉ đọc rồi build ngay trên máy. Cách làm: `scripts/prod.sh`, README mục "Deploy prod".
  - Vào máy bằng **SSM Session Manager** (security group không mở cổng 22, nên EC2 Instance Connect không dùng được). Build lần đầu trên `t4g.small` (2 GB RAM + 4 GB swap), đo 29/11: thư viện Rust 6 phút 04 giây, code Rust 2 phút 41 giây, web khoảng 1 phút.
  - Không dùng ALB, không dùng NAT gateway; máy có 1 địa chỉ public IPv4 để gọi ra ngoài.
  - Postgres trên RDS `db.t4g.micro`, một AZ, không mở ra internet. **Tiền chỉ nằm ở đây.**
  - Chỉ có một máy, máy chết thì app dừng. Chấp nhận được vì hệ thống chỉ chạy khoảng 1 tháng. Đường scale (chạy thêm bản `api`) trình bày trên slide.
- **Staging:** chạy local bằng Docker Compose, mở ra ngoài qua Cloudflare Tunnel. Không tốn credit.
- **Claude:** gọi thẳng Anthropic API (`LLM_PROVIDER=anthropic`, `LLM_MODEL=claude-haiku-5-5`, `ANTHROPIC_API_KEY`). Không dùng Bedrock vì sát hạn (quyết định 29/11). Chọn Haiku 5.5 vì giá (khoảng 1/40 Opus 5.5, bảng giá ngày 03/11); chất lượng chưa đo, kém thì đổi `LLM_MODEL` sang Sonnet 5.5 hoặc Opus 5.5.
  - Kết quả thử Bedrock ngày 29/11 (`aws bedrock-runtime converse`, đã nộp form use case Anthropic ở Sydney):
    - Opus 5.5, Sonnet 5.5: `AccessDeniedException` "not available for this account", ở cả `ap-southeast-1` và `ap-southeast-2`. Haiku 5.5, Opus 4.8 (chỉ thử ở Sydney): cùng lỗi.
    - Sonnet 4.6: `ThrottlingException` "Too many tokens per day" ngay lần gọi đầu (hạn mức token/ngày gần như 0).
    - Haiku 4.5 (Sydney): vẫn báo chưa nộp use case sau khi nộp form.
  - Muốn quay lại Bedrock: nhờ admin của Organization mở model và tăng hạn mức token/ngày, rồi đặt `LLM_PROVIDER=bedrock`, `LLM_MODEL=global.anthropic.claude-haiku-5-5`, `AWS_REGION=ap-southeast-2`. Không phải sửa code. Credit có trả được tiền Claude trên Bedrock không: **chưa kiểm**.

**Dịch vụ AWS khác** **[Đề xuất, đã chọn 28/11]**:

| Dịch vụ | Dùng cho | Thiết kế |
|---|---|---|
| **DynamoDB** | Đếm tần suất: `/pay` tối đa 30 request/phút mỗi mã (§6); hạn mức AI 200 lần gọi mỗi sandbox mỗi giờ (§5) | Một bảng, khóa `key` dạng `pay#<mã>#<phút>` hoặc `llm#<sandbox>#<giờ>`, cột `n` tăng bằng `UpdateItem ADD`, cột `ttl` để tự xóa. Trả tiền theo lượt (on-demand). Không giữ dữ liệu tiền |
| **S3** | Ảnh hóa đơn, thay `receipts.bytes` | Một bucket riêng tư, khóa `receipts/<receipt_id>`. `api` vẫn kiểm `image/jpeg|png|webp`, ≤ 2 MB, magic bytes trước khi `PutObject` (§11). Thêm cột `receipts.s3_key` ở migration `0003` |
| **Lambda** | Đọc bill bất đồng bộ (`receipt.extract`), người dùng không phải chờ trên màn hình | `api` gọi Lambda kiểu bất đồng bộ (`InvocationType=Event`) với `receipt_id`. Lambda đọc ảnh từ S3, gọi Claude (Anthropic API) đọc ảnh, ghi kết quả JSON vào DynamoDB (`receipt#<id>`, có `ttl`, cùng bảng đếm tần suất). `worker` chép kết quả vào `receipts.extracted`. Lambda không cần vào VPC, không cần mật khẩu DB, và `api` không phải mở thêm endpoint nào |

- **Lambda viết bằng Rust**, dùng lại crate `ai` (cùng prompt, cùng schema, cùng câu mẫu). Client `ai` phải thêm phần gửi ảnh trước.
- **Khi Lambda lỗi hoặc chậm:** giữ nguyên câu mẫu cũ của `receipt.extract` (dữ liệu bóc sẵn của bill demo, hoặc người dùng nhập tay), giao diện hiện nhãn "dữ liệu dự phòng".
- **Lambda lấy `ANTHROPIC_API_KEY` từ secret `thuquy/prod` trong Secrets Manager** lúc khởi động (quyết định 30/11), không đặt key trong cấu hình Lambda. Lambda không thử lại khi lỗi (`maximum-retry-attempts 0`): lỗi nào cũng ghi kết quả dự phòng.
- **Bill trùng:** cùng quỹ, cùng quán, cùng tổng, gửi cách nhau ≤ 2 giờ (giờ sandbox) → agent hỏi lại, người gửi sau bấm Hủy bill (quyết định 30/11).
- **Biểu quyết chi từ quỹ khi đang đi** (quyết định 30/11): `trips.phase = traveling` thì mọi vote chi từ quỹ (bill, mua dịch vụ) tự hết hạn sau 1 giờ, các pha khác 24 giờ; không có nút chọn. Chủ quỹ chuyển pha bằng `POST /trips/:fund_id/phase`, chỉ đi tới.
- **Phản đối khoản ứng** (BL §7.6, quyết định 30/11): khoản ứng tiền túi vượt ngưỡng mở 24 giờ phản đối (`contest_window`). Quá nửa người có quyền bầu phản đối → khoản chi `contested`: người ứng tự chịu, không tính vào phần đã góp. Hết hạn chưa đủ quá nửa → giữ nguyên.
- **Tất toán** (BL §6.7, §7.7, quyết định 30/11): chủ quỹ chuyển `traveling → settling` là bảng số dư tự gửi (nhóm + nhắn riêng từng người phần của họ), hạn xác nhận 48 giờ (`funds.settle_until_sim`, việc `settle_confirm_timeout`). Bảng tính lại từ dữ liệu mỗi lần xem: đã góp = góp qua nghĩa vụ góp + tiền túi ứng (bill `paid`, bill `contested` bỏ ra); đã tiêu = phần chia của mọi khoản `paid` (dịch vụ mua bằng quỹ chia đều cả nhóm). Báo sai → chủ quỹ sửa rồi "Gửi lại bảng". **Người còn thiếu góp trước:** chủ quỹ bấm Tất toán mà còn người số dư âm → mở kỳ góp phần thiếu (`periods.shortfall`), nhắn riêng, chưa hoàn; quỹ đủ trả mọi số dư dương mới hoàn một lần. Làm tròn xuống 1.000đ, phần lẻ vào phần của chủ quỹ; chủ quỹ đang giữ tiền mặt mà quỹ không đủ → chủ quỹ góp phần đó vào. Còn tiền chưa gán người góp hoặc bill chưa chia xong → chưa tất toán được. Báo cáo và Wrapped dùng câu mẫu ghép từ số (chưa gọi `report.narrate`, `wrapped.caption`); chưa có tiền lãi vì quỹ chưa mô phỏng sinh lời.
- **Quẹt chung từ quỹ** (BL §7.6, D10, quyết định 30/11): mỗi thành viên được chủ quỹ bật có một mã quẹt riêng (QR, 20 ký tự, tắt là bỏ mã); quét → `/shop/:code` chọn điểm bán giả lập (`merchants`), nhập số tiền, chọn "Chung cả nhóm" (chia đều người có mặt) hoặc "Của riêng tôi" (chỉ người quẹt chịu). Chỉ khi `traveling` và Quỹ minh bạch bật. Vượt ngưỡng biểu quyết (cộng dồn cùng quán 24 giờ) → biểu quyết như bill; vượt hạn mức ngày (mặc định = ngân sách sống, chủ quỹ đặt riêng được) → một thành viên khác bấm Duyệt trong 15 phút giờ giả lập, không thì tự hủy (`swipe_expire`). Giao dịch MoMo là biên nhận, không cần ảnh bill.
- **Ngân sách sống** (BL §7.6, quyết định 30/11): dự toán còn lại của các hạng mục chưa đặt trước trên ví (không có `catalog_id`), không tính dự phòng, trừ các khoản đã chi từ lúc bắt đầu đi (không tính mua hạng mục đặt trước) ÷ số ngày còn lại ÷ số người, làm tròn xuống 10.000đ. Báo ngay khi chuyển sang `traveling`, sau đó 07:00 mỗi sáng (`allowance`). Trip Wrapped tải về PNG bằng canvas phía trình duyệt.
- **Hạn mức quẹt tính theo phần của người quẹt** (quyết định 30/11): khoản chung chia đều cho người có mặt, chỉ phần của người quẹt (làm tròn lên) tính vào hạn mức ngày; khoản riêng tính đủ.
- **AI viết báo cáo, Wrapped, khớp chuyển khoản** (quyết định 30/11): `report.narrate`, `wrapped.caption` chỉ chạy khi quỹ đã đóng, viết một lần rồi giữ ở `funds.report_ai` / `wrapped_ai`; mọi số trong câu phải có trong dữ liệu đầu vào, không thì dùng câu mẫu; dữ liệu đầu vào không có tên người. `reconcile.match` cho chuyển khoản không mã: chỉ khớp khi `confidence = high` và mã ứng viên có thật (`payments.match = ai`, báo riêng chủ quỹ), chủ quỹ gán lại được; còn lại vào "chưa rõ".
- **Ví Trả Sau giả lập** (BL §8.3, quyết định 30/11): người kẹt tự chọn; góp đủ phần còn thiếu ngay (nguồn `bnpl_sim`), phí 0đ, trả lại trong 30 ngày, ghi rõ "giả lập, không phải biểu phí MoMo". Chỉ người đó nhận tin; báo cáo gộp nguồn vào "ví"; dịp tang không có.
- **Tiến độ và trễ kỳ** (BL §7.2, §7.3): `progress_check` chạy khi hết hạn mỗi kỳ: đã tích < `alert_pct`% số lẽ ra phải có → báo nhóm, không nêu tên; có giao kèo và trễ 2 kỳ liên tiếp (không chia đợt / lùi hạn) → hỏi riêng "còn đi không?". Bản đồ hiện "xe đang chờ ở trạm dừng" khi có kỳ tới hạn còn người chưa góp.
- **Tiền sang chuyến sau** (quyết định 30/11): người có số dư dương tự chọn giữ cho chuyến sau (mặc định hoàn); người thiếu chọn trừ vào chuyến sau chỉ khi tiền người khác giữ đủ bù. Tất toán ghi số giữ / trừ (`carry_choices`); "Chuyến sau đi đâu?" chuyển phần giữ sang quỹ mới, kỳ góp 1 ghi phần giữ là đã góp (nguồn `carry`) và cộng phần trừ vào số phải góp.
- **Turnstile** (§13): `/pay`, `/shop` chỉ đòi token khi có `TURNSTILE_SECRET` (web hiện widget khi có `NEXT_PUBLIC_TURNSTILE_SITE_KEY`); siteverify lỗi hoặc quá 5 giây → từ chối.
- **Chống chia nhỏ cho bill quỹ trả** (BL §6.5, quyết định 30/11): lúc gửi chưa biết tên quán nên chỉ so ngưỡng với chính khoản đó. Khi đọc bill hoặc sửa tay có tên quán, cộng tiền quỹ đã chi cho quán đó trong 24 giờ; vượt ngưỡng → bỏ proposal chờ chủ quỹ, chuyển biểu quyết. Quỹ minh bạch: chủ quỹ chưa chi được bill chưa có tên quán.
- **Người trả bill** (quyết định 30/11): "Tôi ứng tiền túi" (khoản chi `paid` ngay, cộng vào phần đã góp khi tất toán) hoặc "Quỹ trả" (không vượt số dư; vượt ngưỡng §6.5 → biểu quyết, dưới ngưỡng → chủ quỹ xác nhận).
- **Dựng:** `scripts/lambda.sh` build `target/lambda/receipt.zip` (Amazon Linux 2023, x86_64); `scripts/aws-bill.sh` chạy trong CloudShell tạo bucket, role, hàm và thêm quyền cho role EC2 (README).
- **Local:** không đặt `RATE_LIMIT_TABLE` thì không đếm tần suất (chỉ local). Không đặt `RECEIPTS_BUCKET` thì ảnh lưu `bytea` như `0002`, và `api` gọi `receipt.extract` trực tiếp.
- **Quyền:** EC2 dùng **instance profile** (IAM role gắn vào máy): `bedrock:InvokeModel` (chỉ khi quay lại Bedrock); `dynamodb:UpdateItem`/`GetItem` trên bảng; `s3:PutObject`/`GetObject` trên `receipts/*`; `lambda:InvokeFunction` trên hàm; đọc Secrets Manager. Lambda có role riêng: `s3:GetObject` trên `receipts/*`, `dynamodb:PutItem`, `secretsmanager:GetSecretValue` trên `thuquy/prod`, ghi CloudWatch Logs.

**Ước tính chi phí prod mỗi tháng** (suy ra, chưa đo; các số dưới tính theo Singapore, **chưa tra giá Sydney**):

| Mục | Ước tính | Ghi chú |
|---|---|---|
| RDS `db.t4g.micro` một AZ | ~$18 + ổ đĩa | Nguồn thứ ba: giá Singapore ~$0,025/giờ |
| EC2 loại nhỏ (ví dụ `t4g.small`) | Chưa tra | Thay 2 task Fargate (trước ước tính ~$15) |
| 1 địa chỉ public IPv4 | ~$3,6 | $0,005/giờ (bài Re:Post trích bảng giá AWS) |
| DynamoDB on-demand, Lambda, S3 | Chưa tra; lượng dùng của demo rất nhỏ | |
| Claude (Anthropic API, trả ngoài credit AWS) | Theo lượt dùng | **Ngân sách $5** (quyết định 29/11), đặt giới hạn chi tiêu trên console Anthropic |

AWS trả bằng $100 credit. Đặt cảnh báo ngân sách AWS ở mức $50 và $80.

**Sao lưu và khôi phục (RDS)** (tài liệu AWS, tra ngày 28/11/2026):
- **Sao lưu tự động: giữ 1 ngày** (29/11: Free plan từ chối 7 ngày, xem mục Chỗ chạy). Giới hạn chung của RDS là 0–35 ngày; 0 là tắt. Nâng lên Paid plan thì đặt lại 7 ngày bằng `aws rds modify-db-instance --backup-retention-period 7 --apply-immediately`.
- **Khôi phục theo thời điểm:** khôi phục được về bất kỳ thời điểm nào trong 1 ngày đó, ra một instance RDS mới. Thời điểm gần nhất khôi phục được thường chỉ cách hiện tại khoảng 5 phút, nên mất tối đa khoảng 5 phút dữ liệu.
- **Snapshot thủ công** ngay sau khi deploy prod (đã chụp 29/11: `thuquy-prod-after-deploy`) và trước buổi TechDay 11/12. Vì sao lưu tự động chỉ giữ 1 ngày, snapshot thủ công là đường lùi chính. Snapshot thủ công không tự hết hạn: xóa sau cuộc thi để khỏi tốn tiền.
- **Diễn tập khôi phục một lần** (01/12, sau khi deploy):
  1. Khôi phục theo thời điểm ra một instance mới.
  2. Đổi `DATABASE_URL` trong Secrets Manager sang instance mới, khởi động lại Docker Compose trên EC2.
  3. Chạy `scripts/smoke.sh`, ghi lại mất bao lâu.
  4. Trỏ lại về instance cũ và xóa instance thử.
  Thời gian khôi phục chưa đo; số đo này dùng luôn cho slide scale.
- **Chi phí:** dung lượng sao lưu được miễn phí tới đúng tổng dung lượng DB đã cấp trong region; vượt mới tính tiền. Instance thử khi diễn tập tính tiền theo giờ chạy.
- **Không cần sao lưu:** DynamoDB, vì chỉ giữ bộ đếm và kết quả tạm có TTL. S3 chỉ giữ ảnh bill demo.

**Cloudflare đứng phía trước, chỉ dùng gói free** (tra ngày 28/11/2026):

| Dịch vụ | Dùng cho | Thay đổi | Gói free |
|---|---|---|---|
| Tunnel | Mở `api` prod (thay cho ALB) và staging local; điện thoại thật mở `/pay`, `/shop` | `cloudflared` chạy trong Docker Compose trên EC2. Ở local: `cloudflared tunnel --url http://localhost:8080` | Named tunnel: 1.000 tunnel mỗi tài khoản. Quick Tunnel: không cần tài khoản, tối đa 200 request đang xử lý, hostname đổi mỗi lần chạy, không hỗ trợ SSE (web dùng polling nên không bị ảnh hưởng) |
| Turnstile | Chống spam `/pay`, `/shop` (hai trang không đăng nhập) | Web gắn widget; `api` kiểm token qua siteverify trước khi ghi `payments`. Vẫn giữ giới hạn 30 request/phút ở §6 | Không giới hạn số lần thử thách, tối đa 20 widget |
| Workers + static assets | Host web Next.js qua OpenNext | Chưa kiểm OpenNext có chạy với Next.js 15.5.4 không | 100.000 request/ngày; request tới file tĩnh miễn phí |
| Zero Trust Access | Khóa bảng giả lập (tua giờ, chuyển khoản giả) | Chỉ cấu hình | Tối đa 50 người dùng |

**AI Gateway:** tạm không dùng. Với Anthropic API thì đi qua gateway được, nhưng `AnthropicHttp` đang gán cứng `base_url` = `https://api.anthropic.com` (`crates/ai/src/client.rs`), phải thêm biến env mới đổi được. Chi phí LLM mỗi quỹ tính từ hai cột `input_tokens`, `output_tokens` của `llm_calls` (§4).

**Chứng minh scale cho giám khảo** (làm một slide, không xây bản scale):
- **Kiến trúc đích:** `design-thu-quy-ai.md` mục A7, A8.
- **Đường nối có thật trong code:**
  - `api` không giữ trạng thái.
  - Trait `Scheduler`.
  - Khóa idempotency = `proposal.id`; `confirm` bấm lần hai trả 409.
  - Worker lấy việc bằng `FOR UPDATE SKIP LOCKED`.
- **Số đo:**
  - Chi phí LLM mỗi quỹ, lấy từ `llm_calls`.
  - Test 2 worker chạy cùng lúc không xử lý trùng job.

**Khóa và cấu hình cần lấy** (mẫu ở `.env.example`):

| Biến / thông tin | Lấy ở đâu | Bí mật? | Code đọc chưa |
|---|---|---|---|
| `DATABASE_URL` | Local: `docker-compose.yml`. Prod: endpoint RDS + user/mật khẩu | Có (prod) | Có |
| `LLM_PROVIDER` = `anthropic` | Tự đặt | Không | Có |
| `LLM_MODEL` = `claude-haiku-5-5` | Tự đặt. Nếu quay lại Bedrock: inference profile ID (`aws bedrock list-inference-profiles`) | Không | Có |
| `AWS_REGION` = `ap-southeast-2` | Tự đặt (vùng duy nhất SCP cho dùng) | Không | AWS SDK đọc |
| `ANTHROPIC_API_KEY` | console.anthropic.com → API Keys | Có | Có |
| `NEXT_PUBLIC_API_URL` | Hostname của Cloudflare Tunnel cho `api` | Không (lộ ra trình duyệt) | Có |
| `NEXT_PUBLIC_TURNSTILE_SITE_KEY` | Cloudflare → Turnstile → widget cho hostname web | Không | Chưa |
| `TURNSTILE_SECRET` | Cùng widget | Có, chỉ ở server | Chưa |
| `CLOUDFLARE_TUNNEL_TOKEN` | Zero Trust → Networks → Tunnels, named tunnel (prod) | Có | Chưa (container `cloudflared` dùng) |
| `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID` | My Profile → API Tokens, token chỉ quyền sửa Workers | Có (token) | Chưa (chỉ khi deploy web) |
| `RATE_LIMIT_TABLE` | Tên bảng DynamoDB đếm tần suất (khóa chính `key` kiểu chuỗi, bật TTL trên cột `ttl`) | Không | Có (`crates/api/src/rate_limit.rs`) |
| `RECEIPTS_BUCKET` | Tên bucket S3 ảnh hóa đơn | Không | Chưa |
| `RECEIPT_LAMBDA` | Tên hàm Lambda đọc bill | Không | Chưa |
| Quyền AWS | Local: `aws configure sso` hoặc profile có các quyền ở trên. Prod: **instance profile** của EC2 (quyền liệt kê ở mục Dịch vụ AWS khác); Lambda có role riêng | Không có key dài hạn | SDK tự lấy |

**Quy tắc giữ bí mật:**
- Local: chỉ để trong `.env` (đã có trong `.gitignore`).
- Prod: để trong AWS Secrets Manager; script khởi động trên EC2 đọc ra biến môi trường cho Docker Compose. Không để file `.env` chứa bí mật nằm lâu trên máy, không đưa vào image.
- Không tạo access key AWS dài hạn. GitHub Actions deploy bằng OIDC: role `thuquy-github-deploy` chỉ nhánh `main` của repo assume được, chỉ có `ssm:SendCommand` (`AWS-RunShellScript` trên đúng EC2 prod) và `ssm:GetCommandInvocation` (`.github/workflows/deploy.yml`, `scripts/aws-deploy.sh`).
- Biến có tiền tố `NEXT_PUBLIC_` lộ ra trình duyệt, nên không bao giờ chứa bí mật.
- Không dán khóa vào chat, tài liệu hay commit.

**Sau MVP:** lịch hẹn, xem `design-thu-quy-ai.md` mục A8.
