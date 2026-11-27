# Tech Spec: Thủ quỹ AI

> Ngày viết: 27/11/2026. **Nguồn sự thật về nghiệp vụ là [business-logic-thu-quy-ai.md](business-logic-thu-quy-ai.md)** (viết tắt "BL §x"). Spec này chỉ nói *làm thế nào*. Chỗ nào lệch nhau thì theo BL.
> **Hạn MVP: 02/12/2026.** Còn 5 ngày làm việc (T6 27/11 tối → T4 02/12). Thể lệ: [momo-techday-2026-research.md](momo-techday-2026-research.md).
> Quy ước: **[Có sẵn]** đã có trong repo sau PR #3 (đã đọc và chạy). **[Mới]** phải làm.

---

## 0. Phạm vi MVP

| Mức | Hạng mục | BL | "Xong" nghĩa là |
|---|---|---|---|
| **Lõi** | Tạo quỹ bằng lời, góp ví + QR + tiền mặt, đối soát, nhắc riêng theo dịp, chi + hóa đơn, Quỹ minh bạch + biểu quyết, báo cáo, tất toán | §6 | Chạy thật end-to-end, có câu mẫu dự phòng khi LLM lỗi |
| **P0** | Du lịch: các pha, tích lũy hằng tháng, chọn điểm đến, kế hoạch + thiếu tiền, đang đi, cân bằng | §7.1–7.2, §7.4–7.5, §7.7 | Chạy thật, tua được đồng hồ theo tháng |
| **P0 wow** | Giao kèo, bản đồ hành trình, quẹt chung từ quỹ, ngân sách sống, chia theo món, Trip Wrapped | §7.2–7.3, §7.6, §7.8 | Chạy thật trong demo |
| **P0 nếu kịp** | Ghi chi bằng một câu | §7.6 | Cắt đầu tiên nếu trễ |
| **P1 cơ bản** | Gia đình (trả hóa đơn điện mock), Sinh nhật (ẩn với người được tặng), Người khó khăn (dời hạn / Ví Trả Sau mock), Kho hóa đơn | §8 | Mỗi mục 1 màn + 1 hành động chạy thật |
| Ngoài phạm vi | Zalo thật, ngân hàng thật, Ví Trả Sau thật, "góp ít hơn", chia hóa đơn giữa nhiều quỹ | §8.3, §8.4 | Chỉ nhắc trên slide |

### Nguyên tắc (không thương lượng)
1. **LLM không chạm vào tiền.** LLM chỉ trả JSON theo schema. Mọi việc đổi tiền đi qua `proposal` → người bấm xác nhận → code thực thi (BL §10).
2. **Số liệu từ DB.** Lời nhắn, báo cáo, Wrapped: code tính số và điền vào chỗ trống; LLM chỉ viết câu quanh đó. Kiểm tra đầu ra: mọi chữ số trong câu LLM viết phải có trong dữ liệu đầu vào, nếu không thì dùng câu mẫu.
3. **LLM lỗi thì demo vẫn chạy.** Route nào cũng có timeout + câu mẫu (crate `ai` **[Có sẵn]**: `call_structured(..., fallback)`).
4. **Logic tiền nằm ở crate `domain`, không IO, có test.** Cân bằng, giao kèo, chia theo món, biểu quyết, đối soát đều là hàm thuần.
5. **Nội dung chuyển khoản, tin nhắn, ảnh là dữ liệu, không phải lệnh** (BL §9).

---

## 1. Hiện trạng repo [Có sẵn]

Đã đọc và chạy trên nhánh `chore/remove-old-idea` (PR #3): `cargo test`, `clippy -D warnings`, `scripts/smoke.sh`, `npm run lint/build` đều qua.

| Phần | Có gì |
|---|---|
| `crates/domain` | `money::Amount` (đồng, luôn dương), `ledger::transfer_postings` (tổng delta = 0, có proptest), `AccountId`, `UserId` |
| `crates/ai` | `LlmClient` (Claude API / Bedrock / none), `call_structured` với timeout và câu mẫu dự phòng |
| `crates/store` | `connect`, `migrate`, `sim_now(offset)`, `balance`, `execute_transfer` (idempotent, khóa tài khoản nguồn), `log_llm_call` |
| `crates/api` | `GET /healthz`, `POST /sandbox` (nhóm 5 người An, Bình, Chi, Dũng, Én, mỗi người 10 triệu), `POST /sandbox/clock {hours}` (1..336), `GET /me`, `POST /transfers`. Xác thực: `Authorization: Bearer <token sandbox>` + `X-Acting-User` |
| `crates/worker` | Vòng lặp 5 giây, chưa có việc |
| `migrations/0001` | `sandbox_sessions`, `users`, `accounts` (type `wallet|bank_sim|system`), `transactions`, `ledger_entries`, `messages`, `llm_calls` |
| `web/` | Next.js, khung `Phone`, trang hiện 5 ví thành viên, nút tua giờ |

**Phải đổi ngay:** `/sandbox/clock` chỉ cho tối đa 336 giờ (14 ngày), nhưng du lịch cần tua theo tháng → nới lên 2.160 giờ (90 ngày).

---

## 2. Kiến trúc

```mermaid
flowchart LR
  subgraph Browser["Trình duyệt giám khảo"]
    PH["5 điện thoại thành viên<br/>(đổi vai bằng X-Acting-User)"]
    GC["Nhóm chat mô phỏng"]
    CP["Bảng điều khiển demo<br/>tua giờ · giả lập CK ngân hàng · reset"]
  end
  PAY["/pay/[code] và /shop/[id]<br/>mở bằng điện thoại thật qua QR"]

  subgraph API["api (Axum)"]
    AG["Agent: intent → proposal → confirm"]
    FC["Fund core: quỹ, thành viên, kỳ, nghĩa vụ"]
    RC["Reconciler"]
    EX["Expense + Vote + Receipt"]
    TR["Trip: pha, giao kèo, kế hoạch,<br/>quẹt chung, chia món"]
    ST["Report · Settlement · Wrapped"]
  end
  D["domain (hàm thuần, có test)"]
  AI["ai (LLM gateway)"]
  W["worker: việc theo lịch"]
  DB[("Postgres")]
  LLM["Claude"]

  Browser --> API
  PAY --> API
  AG --> AI --> LLM
  FC & RC & EX & TR & ST --> D
  API --> DB
  W --> DB
```

- Frontend polling 1,5 giây (`/funds/:id/feed`), không cần WebSocket.
- Ảnh hóa đơn lưu trong Postgres (`bytea`, tối đa 2 MB sau khi nén ở trình duyệt). Không cần S3 cho MVP.
- Mỗi quỹ là một `account` loại `fund`. Góp = chuyển ví thành viên → ví quỹ qua `execute_transfer` **[Có sẵn]**. Chi = ví quỹ → ví điểm bán.

---

## 3. Lõi nghiệp vụ trong `domain` [Mới]

Mỗi module là hàm thuần. Cột "Test" là bất biến phải có test (proptest khi có thể).

| Module | Hàm chính | BL | Test |
|---|---|---|---|
| `obligation` | `status(due, paid) -> Unpaid/Partial/Paid/Over` | §6.3 | Dư/trùng thành tín dụng, không mất đồng nào |
| `reconcile` | `match_by_code(memo, codes)`; quyết định khớp/"chưa rõ" theo độ tin cậy | §6.3 | Memo chứa câu ra lệnh không đổi kết quả |
| `vote` | `tally(eligible, ballots, now, closes_at) -> Open/Passed/Rejected` | §6.5 | Thông qua sớm > 50%; hết hạn cần ≥ 1/3 bỏ phiếu; phiếu người đề xuất không đủ một mình |
| `threshold` | `needs_vote(amount, balance, pct, abs, same_payee_24h)` | §6.5 | Cộng dồn chống chia nhỏ |
| `settlement` | `balance_trip(contribs, advances, expenses) -> Vec<Net>`; `payouts(nets, fund_balance)` | §7.7 | **Σ chênh lệch = số dư quỹ**; ví dụ 5 người BL §7.7 ra đúng +900k/+1,4tr/−100k/+400k/+400k |
| `surplus` | `split(surplus, contribs, mode)`, làm tròn xuống 1.000đ, phần lẻ cho chủ quỹ | §6.7 | Ví dụ quỹ cưới BL §6.7 ra 33.000đ/người, lẻ 3.000đ |
| `pact` | `refund_on_leave(paid, phase, my_share_nonrefundable, has_replacement)` | §7.3 | Đúng bảng 4 dòng ở BL §7.3; không bao giờ âm |
| `items` | `split_items(items, claims, extras)` | §7.6 | Tổng phần chia = tổng bill; món không ai tick chia đều cả bàn |
| `allowance` | `daily(remaining_on_site, days_left, people)`, làm tròn xuống 10.000đ | §7.6 | Không âm; ngày cuối dùng hết phần còn lại |
| `trip_plan` | `shortfall(budget, balance, remaining_periods)`, `monthly_amount(target, months)` | §7.2, §7.5 | Làm tròn lên 10.000đ |

---

## 4. Dữ liệu: `migrations/0002_funds.sql` [Mới]

Không sửa `0001` nữa (đã sửa một lần ở PR #3). Mọi thay đổi từ giờ là migration mới.

```sql
ALTER TABLE accounts DROP CONSTRAINT accounts_type_check,
  ADD CONSTRAINT accounts_type_check CHECK (type IN ('wallet','bank_sim','system','fund'));
ALTER TABLE messages ADD COLUMN fund_id UUID, ADD COLUMN card JSONB;   -- thẻ xác nhận / biểu quyết
ALTER TABLE messages ALTER COLUMN to_user DROP NOT NULL;              -- NULL = tin vào nhóm
-- + mở rộng CHECK channel thêm 'group'

funds(id, session_id, owner_id, account_id, kind one_off|trip|family|birthday, title,
      occasion happy|neutral|sensitive, transparent bool, vote_pct int, vote_abs bigint,
      deadline_sim, honoree_id NULL, status draft|collecting|spending|settling|closed|cancelled,
      surplus_mode by_share|equal|roll|keep, created_at_sim)
fund_members(fund_id, user_id, role owner|co|member, pact_accepted_at NULL,
             spend_enabled bool, daily_limit bigint NULL, left_at NULL)
periods(id, fund_id, no, due_at_sim)                              -- quỹ một lần: 1 dòng
obligations(id, period_id, user_id, amount_due, pay_code UNIQUE, deferred_to NULL)
payments(id, fund_id, source wallet|bank_qr|cash, amount, memo, payer_name, payer_user_id NULL,
         tx_id NULL, obligation_id NULL, match code|ai|manual|none, confidence real NULL,
         cash_state pending|confirmed|disputed NULL, created_at_sim)
expenses(id, fund_id, created_by, payer fund|member, advanced_by NULL, amount, category, merchant,
         receipt_id NULL, no_receipt_reason NULL, non_refundable bool, split equal|items,
         status draft|voting|approved|rejected|paid|contested, tx_id NULL, created_at_sim)
expense_beneficiaries(expense_id, user_id)
expense_items(id, expense_id, name, price)    item_claims(item_id, user_id)
receipts(id, fund_id, mime, bytes bytea, extracted jsonb NULL)
votes(id, fund_id, subject expense|destination|shortfall|pact_change|transparent_off|leave,
      subject_id, closes_at_sim, status open|passed|rejected)   ballots(vote_id, user_id, choice)
trips(fund_id, phase saving|choosing|planning|topping_up|ready|traveling|settling|closed,
      origin, destination NULL, depart_sim NULL, return_sim NULL, collect_day int, monthly_amount,
      target_per_person, budget jsonb, buffer_pct, lock_days, alert_pct, pact jsonb NULL)
trip_options(id, fund_id, destination, est_per_person, breakdown jsonb, reason, source agent|member)
proposals(id, session_id, fund_id NULL, user_id, intent, payload jsonb,
          status pending|confirmed|cancelled, created_at)
jobs(id, session_id, fund_id, kind, run_at_sim, payload jsonb, done_at NULL)
```

P1 thêm ở `0003` nếu cần: `bills(fund_id, kind, amount, period, auto bool, cap)`, `users.birthday`.

**Không lưu:** lý do khó khăn của thành viên (chỉ lưu lựa chọn, BL §8.3); ai dùng Ví Trả Sau không hiện trong bất kỳ truy vấn nào của người khác ngoài chính họ.

---

## 5. Agent và các route AI [Mới]

### Luồng một lượt
```
POST /agent/message {fund_id?, text}
  → ai::intent_route (structured) → {intent, params, missing[]}
  → missing không rỗng: trả câu hỏi lại (tối đa 2 lần, BL §6.2)
  → đủ: code dựng proposal (mọi số do code tính) → thẻ xác nhận
POST /proposals/:id/confirm → code thực thi trong một DB transaction
```
Không dùng vòng lặp tool-use: một lần gọi structured output mỗi lượt là đủ, rẻ, dễ có câu mẫu.

### Danh sách route
| Route | Vào | Ra (schema) | Timeout | Câu mẫu khi lỗi |
|---|---|---|---|---|
| `intent.route` | câu người dùng, tên thành viên, quỹ đang mở | `{intent: enum, kind, occasion, title, amount_per_member, total, deadline, honoree, members[], destination, depart, monthly_amount, expense{amount,payer,beneficiaries[],category}, missing[]}` | 4s | Form thủ công |
| `remind.compose` | dịp, lần nhắc 1–3, `{{amount}}`, `{{deadline}}` | `{text}` | 3s | 3 dịp × 3 mức = 9 câu |
| `reconcile.match` | memo, tên người chuyển, số tiền, nghĩa vụ chưa khớp | `{obligation_id?, confidence}` | 3s | Vào "chưa rõ" |
| `receipt.extract` (ảnh) | ảnh bill | `{merchant, total, items[{name, price}], date}` | 10s | Nhập tay |
| `trip.suggest` | số người, ngân sách/người, số ngày, mùa, nơi đi, sở thích | `{options[3]{destination, est_per_person, breakdown, reason}}` | 10s | 5 điểm đến seed |
| `trip.plan` | điểm đến, số ngày, số người, ngân sách | `{days[], budget{transport, stay, food, activities}}` | 10s | Kế hoạch mẫu theo điểm đến |
| `report.narrate` | số liệu báo cáo | `{summary, highlights[]}` | 5s | Chỉ bảng số |
| `wrapped.caption` | số liệu Wrapped | `{lines[]}` | 5s | Câu mẫu |
| `hardship.reply` | tin riêng của thành viên | `{wants_help: bool}` | 3s | Nút chọn cố định |
| `gift.suggest` (P1) | ngân sách, sở thích | `{ideas[]}` | 5s | Danh sách seed |

- Giao kèo **không do LLM viết**: code điền mẫu từ thông tin quỹ (BL §7.3); LLM chỉ viết một câu mở đầu.
- **Kiểm tra số trong đầu ra:** mọi chữ số trong câu LLM viết phải xuất hiện trong dữ liệu đầu vào, nếu không thì dùng câu mẫu (nguyên tắc 2).
- **Hạn mức chi phí:** tối đa 200 lần gọi LLM mỗi sandbox mỗi giờ, quá thì dùng câu mẫu. Đếm qua bảng `llm_calls` **[Có sẵn]**.
- **Bộ thử:** 40 câu tạo quỹ / ghi chi, 20 memo chuyển khoản (có 5 câu cài lệnh), 15 bill thật (BL §12 V7). Lưu ở `crates/ai/tests/fixtures/`, chạy với `LLM_PROVIDER=anthropic` bằng tay, không chạy trong CI.

---

## 6. API [Mới]

Mọi route dưới đây cần `Bearer` + `X-Acting-User` như hiện tại, và kiểm tra người gọi là thành viên của quỹ.

```
POST /agent/message                  POST /proposals/:id/confirm | /cancel
GET  /funds                          GET  /funds/:id            (bảng trạng thái theo vai người xem)
GET  /funds/:id/feed?since=          (tin nhóm + tin riêng + thẻ, cho polling)
POST /funds/:id/pact/accept
POST /funds/:id/cash {user_id, amount}        POST /payments/:id/cash-confirm {ok}
POST /payments/:id/assign {obligation_id}     (chủ quỹ gán khoản "chưa rõ")
POST /funds/:id/expenses (multipart: ảnh)     POST /expenses/:id/claims {item_ids[]}
POST /votes/:id/ballot {choice}
POST /funds/:id/leave                         POST /obligations/:id/need-time {option}
POST /funds/:id/settle                        GET  /funds/:id/report  GET /funds/:id/wrapped
POST /trips/:fund_id/phase {to}               (chủ quỹ chuyển pha / bỏ qua pha)

Không cần đăng nhập (mở bằng điện thoại thật qua QR, chỉ là mô phỏng):
GET/POST /pay/:pay_code                       (góp như chuyển khoản ngân hàng)
GET/POST /shop/:merchant_id?fund=&as=         (điểm bán mô phỏng cho quẹt chung)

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
| `remind` | Theo lịch nhắc của từng nghĩa vụ | Gửi nhắc riêng nếu chưa đủ; bỏ qua giờ 21:00–08:00; tối đa 3 lần (dịp tế nhị 1 lần) | §6.4 |
| `period_open` | Ngày góp hằng tháng | Tạo kỳ + nghĩa vụ, trừ tín dụng, lên lịch `remind` | §7.2 |
| `progress_check` | Sau mỗi hạn kỳ | Dưới 80% lộ trình → báo nhóm (không nêu tên); cập nhật bản đồ | §7.2 |
| `pact_late` | Trễ 2 kỳ liên tiếp | Hỏi riêng "còn đi không?" | §7.3 |
| `vote_close` | `closes_at_sim` | Kiểm phiếu, thực thi kết quả | §6.5 |
| `cash_timeout` | 48h sau khi ghi tiền mặt | Chuyển sang "chưa xác nhận" | §6.3 |
| `contest_window` | 24h sau chi gấp / ứng trước trên ngưỡng | Đóng cửa sổ phản đối | §6.5, §7.6 |
| `allowance` | 07:00 mỗi ngày khi đang đi | Báo ngân sách sống | §7.6 |
| `bill_pay` (P1) | Ngày hóa đơn | Trả nếu trong trần và không bất thường, ngược lại hỏi chủ quỹ | §8.1 |
| `birthday_open` (P1) | 10 ngày trước sinh nhật | Mở kỳ, ẩn với người có sinh nhật | §8.2 |

Tua đồng hồ xong, worker sẽ chạy hết các việc đến hạn ở nhịp kế tiếp, nên tua 3 tháng là thấy ngay 3 kỳ góp và các lời nhắc.

---

## 8. Màn hình (web) [Mới]

| Màn | Nội dung |
|---|---|
| **Bảng demo** | 5 điện thoại thành viên (ẩn bớt, chọn 3 để hiện), nhóm chat ở giữa, bảng điều khiển: tua +1 ngày / +1 tuần / +1 tháng, giả lập chuyển khoản ngân hàng (đúng mã, sai mã, thiếu, trùng), phiên mới |
| **Điện thoại** | Ô chat với agent (gõ hoặc nói qua Web Speech API `vi-VN`), thẻ xác nhận, thẻ biểu quyết, hộp tin riêng, nút góp 1 chạm, "Tôi cần thêm thời gian" |
| **Quỹ** | Tiến độ (không nêu tên người chưa đóng), danh sách đã đóng, khoản chi kèm hóa đơn, huy hiệu Quỹ minh bạch; chủ quỹ thấy thêm hộp "chưa rõ" và ai chưa đóng |
| **Du lịch** | Bản đồ hành trình (SVG, xe chạy theo %), giao kèo + nút đồng ý, 3 điểm đến + biểu quyết, kế hoạch + thiếu tiền + 3 phương án, ngân sách sống, chia theo món (tick món), bảng cân bằng |
| **Trip Wrapped** | Thẻ tổng kết, tải về PNG (vẽ bằng canvas phía trình duyệt) |
| **`/pay/[code]`, `/shop/[id]`** | Trang điện thoại thật mở từ QR |
| **P1** | Một màn mỗi mục: gia đình (hóa đơn điện), sinh nhật, kho hóa đơn |

Không dùng logo, màu nhận diện hay tên "MoMo" trên giao diện (thể lệ). Trình bày là "ví mô phỏng".

---

## 9. Kịch bản demo → API (≤ 3 phút)

| # | Cảnh | Gọi gì | Giây |
|---|---|---|---|
| 1 | An nói: "Góp quà cưới Minh, cả phòng mỗi người 500k, hạn thứ 6" → thẻ xác nhận → link + QR vào nhóm | `agent/message`, `proposals/confirm` | 20 |
| 2 | Giám khảo quét QR bằng điện thoại thật → bảng cập nhật; bắn thêm 1 CK thiếu, 1 CK trùng | `/pay`, `/sim/bank-transfer` | 20 |
| 3 | Tua tới hạn → Chi nhận nhắc riêng giọng vui; đổi dịp sang phúng viếng → cùng nội dung, giọng tế nhị | `clock`, worker `remind` | 15 |
| 4 | Mua quà 4,2tr → biểu quyết → chi → tất toán, hoàn dư | `expenses`, `ballot`, `settle` | 20 |
| 5 | "Cả nhóm đi Đà Lạt tháng 6, mỗi tháng góp 1tr" → cả nhóm bấm đồng ý giao kèo | `agent/message`, `pact/accept` | 15 |
| 6 | Tua 3 tháng → xe chạy dần trên bản đồ; Dũng xin rút → agent tính số được hoàn theo giao kèo | `clock`, `leave` | 20 |
| 7 | 3 điểm đến → biểu quyết → kế hoạch báo thiếu 4tr → chọn bù một lần | `trip.suggest`, `trip.plan`, `ballot` | 20 |
| 8 | Đang đi: giám khảo quét QR quán bằng điện thoại thật, trả từ quỹ; sáng hôm sau ngân sách sống | `/shop`, worker `allowance` | 20 |
| 9 | Chụp bill hải sản → tick món → chia | `expenses` (ảnh), `claims` | 20 |
| 10 | Chốt sổ → bảng cân bằng → Trip Wrapped | `settle`, `wrapped` | 15 |
| 11 | Lướt P1: hóa đơn điện, sinh nhật ẩn, kho hóa đơn | | 10 |

---

## 10. Chia việc 27/11 → 02/12

### Vai
| Người | Chính | Phụ |
|---|---|---|
| **P1** | Backend Rust: migration, `domain` (§3), API (§6), worker (§7) | Deploy, CI |
| **P2** | AI: các route §5, câu mẫu, kiểm tra số, bộ thử, an toàn | Seed dữ liệu demo, README phần AI |
| **P3** | Frontend: mọi màn §8 | Sản phẩm: khảo sát (BL V5), kiểm tra app (BL V1–V4, V6), slide, video, hướng dẫn A4 |

### Lịch
| Ngày | P1 (BE) | P2 (AI) | P3 (FE + Product) |
|---|---|---|---|
| **T6 27/11 tối** | Merge PR #2, #3. Migration `0002`. `domain::obligation`, `domain::settlement` + test ví dụ BL §7.7 | `intent.route`: schema + prompt + câu mẫu; viết 40 câu thử | Kiểm tra app (V1–V4, V6); gửi khảo sát (V5); wireframe bảng demo + điện thoại |
| **T7 28/11** | Tạo quỹ (proposal/confirm), góp ví, `/pay/:code`, `/sim/bank-transfer`, Reconciler bước 1 (mã), tiền mặt, `feed`; nới `clock` lên 2.160h | `remind.compose` (9 câu mẫu), `reconcile.match`, kiểm tra số trong đầu ra | Bảng demo, điện thoại + chat agent + thẻ xác nhận, trang `/pay`, màn quỹ |
| **CN 29/11** | Chi + hóa đơn, `vote`/`threshold`, worker `remind` + `vote_close` + `cash_timeout`, settle + `surplus` | `receipt.extract` (ảnh, có tách món), `report.narrate` | Màn chi + chụp bill + thẻ biểu quyết, báo cáo. **Tối: cảnh 1–4 chạy trên staging** |
| **T2 30/11** | Trip: pha, `period_open`, `progress_check`, `trip_plan`, `pact` + `leave`, `pact_late` | `trip.suggest`, `trip.plan`, `hardship.reply` | Bản đồ hành trình, giao kèo, điểm đến + biểu quyết, kế hoạch + thiếu tiền. **Tối: cảnh 5–7 chạy** |
| **T3 01/12** | `/shop` quẹt chung + hạn mức, `allowance`, `items`, `wrapped`; P1: `bill_pay` mock, sinh nhật ẩn, kho hóa đơn. **14:00 đóng băng tính năng**, deploy prod | `wrapped.caption`, `gift.suggest`; chạy bộ thử + thử cài lệnh qua memo/bill; hạn mức chi phí | Quẹt chung, ngân sách sống, tick món, cân bằng, Wrapped; màn P1. **Tối: cảnh 1–11 chạy, bug bash** |
| **T4 02/12** | Sửa lỗi, smoke trên prod, **nộp MVP** | Chạy lại bộ thử trên prod; README: stack, OSS, công cụ AI, dữ liệu | Video 3 phút, slide, hướng dẫn A4 |

### Mốc kiểm tra mỗi tối
- **29/11:** cảnh 1–4 trên staging. Chưa đạt → P3 dừng màn mới, ngồi tích hợp cùng P1.
- **30/11:** cảnh 5–7.
- **01/12 14:00:** đóng băng tính năng. Sau đó chỉ sửa lỗi.

### Thứ tự cắt nếu trễ
1. Ghi chi bằng một câu
2. `gift.suggest` → danh sách seed
3. Hóa đơn điện tự trả → chỉ báo cáo tháng
4. Giọng nói → chỉ gõ
5. `reconcile.match` bằng AI → chỉ khớp mã + chủ quỹ gán tay
6. Kho hóa đơn → chỉ danh sách trong màn quỹ

**Không cắt:** tạo quỹ bằng lời, QR cập nhật ngay, nhắc riêng theo dịp, biểu quyết, cân bằng, giao kèo, quẹt chung, chia theo món, Trip Wrapped, tua đồng hồ.

---

## 11. An toàn

| Rủi ro | Chặn thế nào |
|---|---|
| Đổi vai bằng `X-Acting-User` | Chỉ dùng cho demo trong sandbox; server luôn kiểm tra user thuộc sandbox **[Có sẵn]** và là thành viên quỹ **[Mới]** |
| Gọi `confirm` hộ người khác | `proposal.user_id` phải bằng người gọi |
| Ảnh tải lên | Chỉ `image/jpeg|png|webp`, ≤ 2 MB, kiểm tra magic bytes, không phục vụ lại với content-type do client gửi |
| Lệnh cài trong memo / bill / tin nhắn | Nội dung chỉ đi vào trường dữ liệu của prompt; đầu ra là schema đóng; số tiền luôn do code tính. Có 5 ca thử trong bộ thử |
| Spam `/pay`, `/shop`, LLM | Giới hạn tần suất theo mã và theo sandbox; hạn mức gọi LLM |
| Lộ thông tin riêng | Truy vấn "ai chưa đóng" chỉ trả cho chủ quỹ; lý do khó khăn không lưu; Ví Trả Sau chỉ người dùng tự thấy |

---

## 12. Rủi ro và việc chờ xác nhận

| Vấn đề | Ảnh hưởng tới kỹ thuật |
|---|---|
| Hạn mức Quỹ thật (BL V1) | Đặt trần ở cấu hình, mặc định 25 triệu/quỹ, cảnh báo khi chạm trần |
| QR theo từng người (BL V2) | Nếu MoMo không làm được thì slide nói đây là đề xuất; demo vẫn dùng mã góp riêng |
| Thành viên thanh toán từ quỹ (BL V6) | Không đổi code; chỉ đổi cách nói trên slide |
| Đọc bill thật kém (BL V7) | Cho sửa tay; chỉ chốt khi tổng khớp; demo bằng bill đã thử trước |
| LLM chậm khi demo | Timeout từng route ở §5, luôn có câu mẫu |
| Một người làm FE cho rất nhiều màn | P2 nhận màn Wrapped và các màn P1 nếu tới 30/11 P3 bị trễ |
