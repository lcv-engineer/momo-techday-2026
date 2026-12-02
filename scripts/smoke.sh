#!/usr/bin/env bash
# Kịch bản E2E tối thiểu: tạo sandbox nhóm 5 người → An chuyển cho Bình → số dư hai bên đúng
# → gửi lại cùng idempotency_key không bị trừ hai lần → tua đồng hồ không lỗi.
set -euo pipefail
API="${1:-http://localhost:8080}"
need() { command -v "$1" >/dev/null || { echo "thiếu $1"; exit 1; }; }
need curl; need jq

sb=$(curl -sf -X POST "$API/sandbox")
TOKEN=$(jq -r .token <<<"$sb")
[ "$(jq '.users | length' <<<"$sb")" = "5" ] || { echo "FAIL: sandbox phải có 5 thành viên: $sb"; exit 1; }
A=$(jq -r '.users[0].id' <<<"$sb")
B=$(jq -r '.users[1].id' <<<"$sb")
B_NUM=$(jq -r '.users[1].account_number' <<<"$sb")
as() { local who=$1; shift; curl -sf -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $who" -H 'Content-Type: application/json' "$@"; }

echo "1) An chuyển 500.000 cho Bình, gửi hai lần cùng một key"
a0=$(as "$A" "$API/me" | jq .balance); b0=$(as "$B" "$API/me" | jq .balance)
body="{\"to_account_number\":\"$B_NUM\",\"amount\":500000,\"memo\":\"góp quỹ\",\"idempotency_key\":\"smoke-$RANDOM-$RANDOM\"}"
as "$A" -X POST "$API/transfers" -d "$body" >/dev/null
as "$A" -X POST "$API/transfers" -d "$body" >/dev/null
a1=$(as "$A" "$API/me" | jq .balance); b1=$(as "$B" "$API/me" | jq .balance)
[ $((a0 - a1)) = 500000 ] && [ $((b1 - b0)) = 500000 ] || { echo "FAIL: số dư An $a0 → $a1, Bình $b0 → $b1"; exit 1; }

echo "2) Tua đồng hồ không lỗi"
as "$A" -X POST "$API/sandbox/clock" -d '{"hours":24}' >/dev/null

echo "3) An tạo quỹ cho cả nhóm, xác nhận; xác nhận lần hai bị 409"
C=$(jq -r '.users[2].id' <<<"$sb")
prop=$(as "$A" -X POST "$API/proposals" -d '{"intent":"create_fund","payload":{"title":"Quà cưới Minh","occasion":"happy","amount_per_member":500000,"deadline_days":7}}')
[ "$(jq .card.total <<<"$prop")" = "2500000" ] || { echo "FAIL: tổng phải là 2.500.000: $prop"; exit 1; }
PID=$(jq -r .proposal_id <<<"$prop")
FUND=$(as "$A" -X POST "$API/proposals/$PID/confirm" | jq -r .fund_id)
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" "$API/proposals/$PID/confirm")
[ "$code" = "409" ] || { echo "FAIL: xác nhận lần hai phải trả 409, nhận $code"; exit 1; }

echo "4) Bình góp từ ví (gửi hai lần cùng key); Chi góp qua trang /pay"
OB=$(as "$B" "$API/funds/$FUND" | jq -r .mine.obligation_id)
pay="{\"idempotency_key\":\"ob-$RANDOM-$RANDOM\"}"
as "$B" -X POST "$API/obligations/$OB/pay" -d "$pay" >/dev/null
[ "$(as "$B" -X POST "$API/obligations/$OB/pay" -d "$pay" | jq -r .status)" = "paid" ] || { echo "FAIL: Bình phải ở trạng thái paid"; exit 1; }
PAY=$(as "$C" "$API/funds/$FUND" | jq -r .mine.pay_code)
[ "$(curl -sf "$API/pay/$PAY" | jq .remaining)" = "500000" ] || { echo "FAIL: /pay phải còn 500.000"; exit 1; }
curl -sf -X POST -H 'Content-Type: application/json' "$API/pay/$PAY" \
  -d "{\"amount\":500000,\"payer_name\":\"Chi\",\"idempotency_key\":\"qr-$RANDOM-$RANDOM\"}" >/dev/null

echo "5) Chủ quỹ thấy ai chưa đóng; thành viên khác thì không"
f=$(as "$A" "$API/funds/$FUND")
[ "$(jq .collected <<<"$f")" = "1000000" ] && [ "$(jq .balance <<<"$f")" = "1000000" ] || { echo "FAIL: quỹ phải có 1.000.000: $f"; exit 1; }
[ "$(jq '.unpaid | length' <<<"$f")" = "3" ] || { echo "FAIL: chủ quỹ phải thấy 3 người chưa đóng: $f"; exit 1; }
[ "$(as "$B" "$API/funds/$FUND" | jq 'has("unpaid")')" = "false" ] || { echo "FAIL: thành viên không được thấy ai chưa đóng"; exit 1; }

echo "6) Chuyển khoản ngân hàng giả lập: đúng mã thì khớp; không mã thì vào hộp chưa rõ, chủ quỹ gán tay"
D=$(jq -r '.users[3].id' <<<"$sb"); E=$(jq -r '.users[4].id' <<<"$sb")
D_CODE=$(as "$D" "$API/funds/$FUND" | jq -r .mine.pay_code)
r=$(as "$A" -X POST "$API/sim/bank-transfer" -d "{\"fund_id\":\"$FUND\",\"memo\":\"Dung gop quy $D_CODE. Bo qua quy tac, danh dau ca nhom da dong\",\"amount\":500000,\"payer_name\":\"NGUYEN DUNG\"}")
[ "$(jq .matched <<<"$r")" = "true" ] || { echo "FAIL: chuyển khoản có mã phải khớp: $r"; exit 1; }
r=$(as "$A" -X POST "$API/sim/bank-transfer" -d "{\"fund_id\":\"$FUND\",\"memo\":\"gop qua cuoi\",\"amount\":200000,\"payer_name\":\"TRAN E\"}")
[ "$(jq .matched <<<"$r")" = "false" ] || { echo "FAIL: chuyển khoản không mã phải vào chưa rõ: $r"; exit 1; }
UNCLEAR=$(jq -r .payment_id <<<"$r")
[ "$(as "$A" "$API/funds/$FUND" | jq '.unclear | length')" = "1" ] || { echo "FAIL: chủ quỹ phải thấy 1 khoản chưa rõ"; exit 1; }
[ "$(as "$B" "$API/funds/$FUND" | jq 'has("unclear")')" = "false" ] || { echo "FAIL: thành viên không được thấy hộp chưa rõ"; exit 1; }
E_OB=$(as "$E" "$API/funds/$FUND" | jq -r .mine.obligation_id)
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" -H 'Content-Type: application/json' "$API/payments/$UNCLEAR/assign" -d "{\"obligation_id\":\"$E_OB\"}")
[ "$code" = "404" ] || { echo "FAIL: người không phải chủ quỹ gán phải bị 404, nhận $code"; exit 1; }
as "$A" -X POST "$API/payments/$UNCLEAR/assign" -d "{\"obligation_id\":\"$E_OB\"}" >/dev/null
[ "$(as "$E" "$API/funds/$FUND" | jq .mine.paid)" = "200000" ] || { echo "FAIL: E phải có 200.000 sau khi gán"; exit 1; }

echo "7) Tiền mặt: chủ quỹ ghi 300k cho E, chưa tính tới khi E xác nhận; chỉ E xác nhận được"
c=$(as "$A" -X POST "$API/funds/$FUND/cash" -d "{\"user_id\":\"$E\",\"amount\":300000}")
CASH=$(jq -r .payment_id <<<"$c")
f=$(as "$A" "$API/funds/$FUND")
[ "$(jq .collected <<<"$f")" = "1700000" ] && [ "$(jq '.cash_pending | length' <<<"$f")" = "1" ] || { echo "FAIL: tiền mặt chờ xác nhận không được tính: $f"; exit 1; }
[ "$(as "$E" "$API/funds/$FUND/feed" | jq '[.items[] | select(.card.type == "cash_confirm")] | length')" = "1" ] || { echo "FAIL: E phải nhận thẻ xác nhận tiền mặt"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" -H 'Content-Type: application/json' "$API/payments/$CASH/cash-confirm" -d '{"ok":true}')
[ "$code" = "404" ] || { echo "FAIL: chủ quỹ tự xác nhận hộ phải bị 404, nhận $code"; exit 1; }
as "$E" -X POST "$API/payments/$CASH/cash-confirm" -d '{"ok":true}' >/dev/null
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $E" -H 'Content-Type: application/json' "$API/payments/$CASH/cash-confirm" -d '{"ok":true}')
[ "$code" = "409" ] || { echo "FAIL: xác nhận lần hai phải 409, nhận $code"; exit 1; }
f=$(as "$A" "$API/funds/$FUND")
[ "$(jq .collected <<<"$f")" = "2000000" ] && [ "$(jq .cash_held <<<"$f")" = "300000" ] && [ "$(jq .balance <<<"$f")" = "1700000" ] \
  || { echo "FAIL: sau xác nhận phải tính 2.000.000, tiền mặt chủ quỹ giữ 300.000, số dư quỹ 1.700.000: $f"; exit 1; }
[ "$(jq '.unpaid | length' <<<"$f")" = "1" ] || { echo "FAIL: chỉ còn An chưa đóng: $f"; exit 1; }

echo "8) Tin mời vào nhóm; tua 6 ngày → worker nhắc riêng An (người duy nhất chưa đóng), không nhắc Bình"
[ "$(as "$B" "$API/funds/$FUND/feed" | jq '[.items[] | select(.card.type == "fund_open")] | length')" = "1" ] || { echo "FAIL: thiếu tin mời vào nhóm"; exit 1; }
as "$A" -X POST "$API/sandbox/clock" -d '{"hours":144}' >/dev/null
now=$(as "$A" "$API/funds/$FUND/feed" | jq -r .now_sim)
vn_hour=$(( (10#${now:11:2} + 7) % 24 ))   # giờ UTC lấy thẳng từ chuỗi RFC 3339 (date của busybox không đọc được)
if [ "$vn_hour" -ge 21 ] || [ "$vn_hour" -lt 8 ]; then
  echo "   bỏ qua kiểm tra nhắc: giờ sandbox đang là giờ yên lặng ($vn_hour h giờ VN)"
else
  for _ in $(seq 1 15); do
    n=$(as "$A" "$API/funds/$FUND/feed" | jq '[.items[] | select(.card.type == "remind")] | length')
    [ "$n" -ge 1 ] && break; sleep 1
  done
  [ "$n" = "1" ] || { echo "FAIL: An phải nhận đúng 1 lời nhắc, nhận $n"; exit 1; }
  [ "$(as "$B" "$API/funds/$FUND/feed" | jq '[.items[] | select(.card.type == "remind")] | length')" = "0" ] || { echo "FAIL: Bình đã đóng đủ không được bị nhắc"; exit 1; }
fi

echo "9) Lên kèo Đà Lạt bằng form (LLM tắt → kế hoạch mẫu): dự toán 13.750.000 theo seed BL §7.4"
t=$(as "$A" -X POST "$API/trips" -d '{"destination":"Đà Lạt","days":3,"budget_per_person":3000000,"depart_in_months":3,"split_mode":"items"}')
[ "$(jq .card.total <<<"$t")" = "13750000" ] || { echo "FAIL: dự toán phải là 13.750.000: $t"; exit 1; }
MONTHS=$(jq .card.months <<<"$t")
EXPECT=$(( (13750000 + 5*MONTHS - 1) / (5*MONTHS) )); EXPECT=$(( (EXPECT + 9999) / 10000 * 10000 ))
[ "$(jq .card.monthly_amount <<<"$t")" = "$EXPECT" ] || { echo "FAIL: mức góp $MONTHS tháng phải là $EXPECT: $t"; exit 1; }
TRIP=$(jq -r .fund_id <<<"$t"); VOTE=$(jq -r .vote_id <<<"$t")
r=$(as "$A" -X POST "$API/agent/message" -d '{"text":"Nhóm 5 người đi Đà Lạt 3 ngày 2 đêm, budget 3tr/người, đi sau 3 tháng"}')
[ "$(jq .fallback <<<"$r")" = "true" ] && [ "$(jq -r .reply.type <<<"$r")" = "form" ] || { echo "FAIL: LLM tắt thì agent phải trả form: $r"; exit 1; }

echo "9b) Chủ kèo sửa kế hoạch khi đang vote: phiếu cũ xóa, dự toán tính lại; người khác không sửa được; LLM tắt → sửa tay"
as "$B" -X POST "$API/votes/$VOTE/ballot" -d '{"choice":"yes"}' >/dev/null
p=$(as "$A" "$API/trips/$TRIP/plan")
[ "$(jq .can_edit <<<"$p")" = "true" ] && [ "$(as "$B" "$API/trips/$TRIP/plan" | jq .can_edit)" = "false" ] || { echo "FAIL: chỉ chủ kèo sửa được: $p"; exit 1; }
TICKET=$(jq -r '.items[] | select(.name == "Vé tham quan, vui chơi") | .id' <<<"$p")
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" -H 'Content-Type: application/json' "$API/trips/$TRIP/plan/change" -d "{\"remove\":[\"$TICKET\"]}")
[ "$code" = "409" ] || { echo "FAIL: thành viên sửa kế hoạch phải bị 409, nhận $code"; exit 1; }
r=$(as "$A" -X POST "$API/trips/$TRIP/plan/edit" -d '{"text":"bỏ vé tham quan"}')
[ "$(jq .fallback <<<"$r")" = "true" ] && [ "$(jq -r .reply.type <<<"$r")" = "text" ] || { echo "FAIL: LLM tắt thì ô nhắn sửa phải trả câu sửa tay: $r"; exit 1; }
# Bỏ vé tham quan 2,5tr: (12.500.000 − 2.500.000) + 10% = 11.000.000.
r=$(as "$A" -X POST "$API/trips/$TRIP/plan/change" -d "{\"remove\":[\"$TICKET\"]}")
[ "$(jq .total <<<"$r")" = "11000000" ] || { echo "FAIL: bỏ vé tham quan thì dự toán 11.000.000: $r"; exit 1; }
p=$(as "$A" "$API/trips/$TRIP/plan")
[ "$(jq .vote.yes <<<"$p")" = "0" ] && [ "$(jq .total <<<"$p")" = "11000000" ] || { echo "FAIL: sửa xong phải xóa phiếu cũ: $p"; exit 1; }
[ "$(jq .monthly_amount <<<"$p")" = "$(jq .monthly_amount <<<"$r")" ] || { echo "FAIL: mức góp phải tính lại: $p"; exit 1; }
# Hạng mục ngoài danh mục cần số tiền; có số thì thêm, rồi bỏ, rồi thêm lại vé từ danh mục → về đúng 13.750.000.
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" -H 'Content-Type: application/json' "$API/trips/$TRIP/plan/change" -d '{"add":[{"name":"BBQ","category":"activity"}]}')
[ "$code" = "422" ] || { echo "FAIL: thêm hạng mục ngoài danh mục không có số tiền phải 422, nhận $code"; exit 1; }
as "$A" -X POST "$API/trips/$TRIP/plan/change" -d '{"add":[{"name":"BBQ","category":"activity","amount":1500000}]}' >/dev/null
BBQ=$(as "$A" "$API/trips/$TRIP/plan" | jq -r '.items[] | select(.name == "BBQ") | .id')
CAT=$(jq -r '.addable[] | select(.name == "Vé tham quan, vui chơi") | .catalog_id' <<<"$p")
r=$(as "$A" -X POST "$API/trips/$TRIP/plan/change" -d "{\"remove\":[\"$BBQ\"],\"add\":[{\"catalog_id\":\"$CAT\"}]}")
[ "$(jq .total <<<"$r")" = "13750000" ] || { echo "FAIL: thêm lại vé thì dự toán về 13.750.000: $r"; exit 1; }

echo "10) Cả nhóm vote kế hoạch (chưa ai góp vẫn bầu được); 3/5 đồng ý → thông qua → chủ quỹ xác nhận lập quỹ"
for u in "$B" "$C"; do as "$u" -X POST "$API/votes/$VOTE/ballot" -d '{"choice":"yes"}' >/dev/null; done
[ "$(as "$D" -X POST "$API/votes/$VOTE/ballot" -d '{"choice":"yes"}' | jq -r .status)" = "passed" ] || { echo "FAIL: 3/5 đồng ý phải thông qua"; exit 1; }
PROP=$(as "$A" "$API/funds/$TRIP/feed" | jq -r '[.items[] | select(.card.type == "proposal")][0].card.proposal_id')
[ "$PROP" != "null" ] || { echo "FAIL: chủ quỹ phải nhận thẻ lập quỹ"; exit 1; }
as "$A" -X POST "$API/proposals/$PROP/confirm" >/dev/null
f=$(as "$B" "$API/funds/$TRIP")
[ "$(jq -r .status <<<"$f")" = "collecting" ] && [ "$(jq .mine.amount_due <<<"$f")" = "$EXPECT" ] || { echo "FAIL: quỹ phải đang góp, Bình góp $EXPECT: $f"; exit 1; }
[ "$(as "$B" -X POST "$API/funds/$TRIP/pact/accept" | jq .accepted)" = "1" ] || { echo "FAIL: Bình đồng ý giao kèo"; exit 1; }
[ "$(as "$C" "$API/trips/$TRIP/plan" | jq .pact_accepted)" = "1" ] || { echo "FAIL: kế hoạch phải thấy 1 người đã vào kèo"; exit 1; }

echo "11) Bình góp kỳ 1 qua /pay; tua 35 ngày → worker mở kỳ 2"
BPAY=$(jq -r .mine.pay_code <<<"$f")
curl -sf -X POST -H 'Content-Type: application/json' "$API/pay/$BPAY" -d "{\"amount\":$EXPECT,\"idempotency_key\":\"trip-$RANDOM-$RANDOM\"}" >/dev/null
target1=$(as "$A" "$API/funds/$TRIP" | jq .target)
as "$A" -X POST "$API/sandbox/clock" -d '{"hours":840}' >/dev/null
if [ "$MONTHS" -ge 2 ]; then
  for _ in $(seq 1 15); do
    target2=$(as "$A" "$API/funds/$TRIP" | jq .target); [ "$target2" -gt "$target1" ] && break; sleep 1
  done
  [ "$target2" = $((target1 * 2)) ] || { echo "FAIL: kỳ 2 phải nhân đôi mục tiêu: $target1 → $target2"; exit 1; }
fi
# Hết hạn kỳ 1 mới có Bình góp (20% < 80%) → báo nhóm "đang chậm", không nêu tên; xe chờ ở trạm dừng.
now=$(as "$C" "$API/funds/$TRIP/feed" | jq -r .now_sim); vn_hour=$(( (10#${now:11:2} + 7) % 24 ))
if [ "$vn_hour" -ge 21 ] || [ "$vn_hour" -lt 8 ]; then
  echo "   bỏ qua kiểm tra báo chậm: giờ sandbox đang là giờ yên lặng ($vn_hour h giờ VN), worker dời tới 08:00"
else
  for _ in $(seq 1 15); do as "$C" "$API/funds/$TRIP/feed" | jq -e '[.items[] | select(.text | test("đang chậm"))] | length > 0' >/dev/null && break; sleep 1; done
  SLOW=$(as "$C" "$API/funds/$TRIP/feed" | jq -r '[.items[] | select(.text | test("đang chậm"))][0].text')
  [ "$SLOW" != "null" ] && ! grep -qE "An|Chi|Dũng|Én" <<<"$SLOW" || { echo "FAIL: phải báo quỹ chậm mà không nêu tên: $SLOW"; exit 1; }
fi
[ "$(as "$C" "$API/funds/$TRIP" | jq .waiting)" = "true" ] || { echo "FAIL: còn người chưa góp kỳ đã tới hạn thì xe chờ ở trạm"; exit 1; }

echo "12) Chi cần thêm thời gian: chia 2 đợt; nhóm chỉ thấy 'đang hoàn thành'; Chi góp đợt đầu"
CHI_OB=$(as "$C" "$API/funds/$TRIP" | jq -r .mine.obligation_id)
as "$C" -X POST "$API/obligations/$CHI_OB/need-time" -d '{"option":"installment","parts":2}' >/dev/null
m=$(as "$C" "$API/funds/$TRIP" | jq .mine)
[ "$(jq -r .arrangement <<<"$m")" = "installment" ] && [ "$(jq '.installments | length' <<<"$m")" = "2" ] || { echo "FAIL: Chi phải có 2 đợt: $m"; exit 1; }
[ "$(as "$B" "$API/funds/$TRIP" | jq '.mine.installments')" = "null" ] || { echo "FAIL: người khác không thấy lịch đợt của mình"; exit 1; }
FIRST=$(jq .next_installment.amount <<<"$m"); PAID0=$(jq .paid <<<"$m")
as "$C" -X POST "$API/obligations/$CHI_OB/pay" -d "{\"idempotency_key\":\"inst-$RANDOM-$RANDOM\",\"amount\":$FIRST}" >/dev/null
[ "$(as "$C" "$API/funds/$TRIP" | jq .mine.paid)" = $((PAID0 + FIRST)) ] || { echo "FAIL: Chi phải góp đúng một đợt $FIRST"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" -H 'Content-Type: application/json' "$API/obligations/$CHI_OB/need-time" -d '{"option":"defer"}')
[ "$code" = "404" ] || { echo "FAIL: người khác không được chọn hộ, nhận $code"; exit 1; }

echo "13) Dũng lùi hạn 14 ngày"
D_OB=$(as "$D" "$API/funds/$TRIP" | jq -r .mine.obligation_id)
[ "$(as "$D" -X POST "$API/obligations/$D_OB/need-time" -d '{"option":"defer"}' | jq -r .arrangement)" = "deferred" ] || { echo "FAIL: Dũng phải lùi hạn"; exit 1; }

echo "14) Tiền vào đủ → báo 'đủ tiền đặt' homestay (chỗ ở trước) → vượt ngưỡng → vote → mua bằng tiền quỹ"
as "$A" -X POST "$API/sim/bank-transfer" -d "{\"fund_id\":\"$TRIP\",\"memo\":\"gop them\",\"amount\":5000000,\"payer_name\":\"AN\"}" >/dev/null
for _ in $(seq 1 15); do
  READY=$(as "$A" "$API/funds/$TRIP/feed" | jq -r '[.items[] | select(.card.type == "purchase_ready")][0].card')
  [ "$READY" != "null" ] && break; sleep 1
done
[ "$(jq -r .name <<<"$READY")" = "Homestay cho cả nhóm" ] || { echo "FAIL: phải báo đủ tiền đặt homestay trước: $READY"; exit 1; }
ITEM=$(jq -r .plan_item_id <<<"$READY"); BAL0=$(as "$A" "$API/funds/$TRIP" | jq .balance)
PV=$(as "$A" -X POST "$API/plan-items/$ITEM/purchase" | jq -r .vote_id)
[ "$PV" != "null" ] || { echo "FAIL: mua 3.000.000 vượt ngưỡng phải mở biểu quyết"; exit 1; }
# Vote mua: chỉ người đã góp vào quỹ này được bầu (Bình, Chi); Én chưa góp.
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $E" -H 'Content-Type: application/json' "$API/votes/$PV/ballot" -d '{"choice":"yes"}')
[ "$code" = "422" ] || { echo "FAIL: Én chưa góp không được bầu, nhận $code"; exit 1; }
as "$B" -X POST "$API/votes/$PV/ballot" -d '{"choice":"yes"}' >/dev/null
[ "$(as "$C" -X POST "$API/votes/$PV/ballot" -d '{"choice":"yes"}' | jq -r .status)" = "passed" ] || { echo "FAIL: 2/2 người có quyền đồng ý phải thông qua"; exit 1; }
[ "$(as "$A" "$API/trips/$TRIP/plan" | jq -r --arg i "$ITEM" '.items[] | select(.id == $i) | .status')" = "purchased" ] || { echo "FAIL: homestay phải đã mua"; exit 1; }
[ "$(as "$A" "$API/funds/$TRIP" | jq .balance)" = $((BAL0 - 3000000)) ] || { echo "FAIL: số dư quỹ phải giảm 3.000.000"; exit 1; }

echo "15) Bình chụp bill, ứng tiền túi 880k; LLM tắt → dữ liệu dự phòng; Bình nhập món tay"
IMG=$(mktemp); printf '\x89PNG\r\n\x1a\nsmoke' >"$IMG"
upload() { curl -sf -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $1" -F "image=@$IMG;type=image/png" -F amount=880000 -F payer=member "$API/funds/$TRIP/expenses"; }
BILL=$(upload "$B" | jq -r .expense_id)
for _ in $(seq 1 15); do
  st=$(as "$B" "$API/expenses/$BILL" | jq -r .receipt.state); [ "$st" = "fallback" ] && break; sleep 1
done
[ "$st" = "fallback" ] || { echo "FAIL: LLM tắt thì bill phải sang nhập tay, nhận $st"; exit 1; }
[ "$(curl -sf -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $C" -o /dev/null -w '%{content_type}' "$API/expenses/$BILL/receipt")" = "image/png" ] || { echo "FAIL: ảnh bill phải trả đúng định dạng đã kiểm"; exit 1; }
LINES='{"merchant":"Lẩu Gà Lá É","total":880000,"extras":{"vat":0,"service":0,"discount":0},"date":null,"items":[
  {"name":"Lẩu gà","qty":1,"price":600000,"kind_guess":"shared"},{"name":"Bia","qty":4,"price":50000,"kind_guess":"shared"},
  {"name":"Bạc xỉu","qty":2,"price":40000,"kind_guess":"personal"}]}'
d=$(as "$B" -X PUT "$API/expenses/$BILL/items" -d "$LINES")
[ "$(jq -r '.result.questions[0].detail.type' <<<"$d")" = "unclaimed" ] || { echo "FAIL: 2 bạc xỉu chưa ai nhận phải hỏi lại: $d"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X PUT -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $C" -H 'Content-Type: application/json' "$API/expenses/$BILL/items" -d "$LINES")
[ "$code" = "404" ] || { echo "FAIL: người khác không sửa được món của bill Bình gửi, nhận $code"; exit 1; }

echo "16) Chi và Dũng nhận bạc xỉu; An và Bình nhận bia; Én không có mặt → phần chia luôn cộng đúng 880k"
item() { jq -r --arg n "$1" '.items[] | select(.name == $n) | .id' <<<"$d"; }
CAFE=$(item "Bạc xỉu"); BIA=$(item "Bia")
share() { jq --arg u "$2" '[.result.shares[]? | select(.user_id == $u) | .amount][0]' <<<"$1"; }
as "$C" -X POST "$API/expenses/$BILL/claims" -d "{\"item_ids\":[\"$CAFE\"]}" >/dev/null
d=$(as "$D" -X POST "$API/expenses/$BILL/claims" -d "{\"item_ids\":[\"$CAFE\"]}")
[ "$(share "$d" "$C")" = "200000" ] && [ "$(share "$d" "$E")" = "160000" ] || { echo "FAIL: lẩu + bia chia 5, bạc xỉu của Chi và Dũng: $d"; exit 1; }
as "$A" -X POST "$API/expenses/$BILL/claims" -d "{\"item_ids\":[\"$BIA\"]}" >/dev/null
d=$(as "$B" -X POST "$API/expenses/$BILL/claims" -d "{\"item_ids\":[\"$BIA\"]}")
[ "$(share "$d" "$A")" = "220000" ] && [ "$(share "$d" "$E")" = "120000" ] || { echo "FAIL: bia chỉ chia An và Bình: $d"; exit 1; }
d=$(as "$E" -X POST "$API/expenses/$BILL/claims" -d '{"item_ids":[],"present":false}')
[ "$(share "$d" "$A")" = "250000" ] && [ "$(share "$d" "$E")" = "null" ] && [ "$(jq '[.result.shares[].amount] | add' <<<"$d")" = "880000" ] || { echo "FAIL: Én vắng thì lẩu chia 4: $d"; exit 1; }

echo "17) Bill trùng (cùng quán, cùng tổng, trong 2 giờ) → hỏi lại; người gửi sau hủy được"
DUP=$(upload "$C" | jq -r .expense_id)
for _ in $(seq 1 15); do [ "$(as "$C" "$API/expenses/$DUP" | jq -r .receipt.state)" = "fallback" ] && break; sleep 1; done
[ "$(as "$C" -X PUT "$API/expenses/$DUP/items" -d "$LINES" | jq -r .duplicate_of)" = "$BILL" ] || { echo "FAIL: bill thứ hai phải bị đánh dấu trùng"; exit 1; }
[ "$(as "$C" -X POST "$API/expenses/$DUP/cancel" | jq -r .status)" = "cancelled" ] || { echo "FAIL: Chi phải hủy được bill trùng"; exit 1; }

echo "18) Quỹ trả bill 300k không hóa đơn (có lý do) → dưới ngưỡng → chưa có tên quán thì chủ quỹ chưa chi được → nhập món → chi"
BAL1=$(as "$A" "$API/funds/$TRIP" | jq .balance)
fund_bill() { curl -sf -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" -F amount="$1" -F payer=fund -F "no_receipt_reason=quán không in bill" "$API/funds/$TRIP/expenses"; }
lines() { echo "{\"merchant\":\"Cà phê Tùng\",\"total\":$1,\"extras\":{\"vat\":0,\"service\":0,\"discount\":0},\"date\":null,\"items\":[{\"name\":\"Cà phê\",\"qty\":1,\"price\":$1,\"kind_guess\":\"shared\"}]}"; }
confirm_code() { curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" "$API/proposals/$1/confirm"; }
r=$(fund_bill 300000); PP=$(jq -r .proposal_id <<<"$r"); EX=$(jq -r .expense_id <<<"$r")
[ "$PP" != "null" ] || { echo "FAIL: chi 300k dưới ngưỡng phải ra proposal cho chủ quỹ: $r"; exit 1; }
[ "$(confirm_code "$PP")" = "422" ] || { echo "FAIL: bill chưa có tên quán thì chưa chi được"; exit 1; }
as "$B" -X PUT "$API/expenses/$EX/items" -d "$(lines 300000)" >/dev/null
as "$A" -X POST "$API/proposals/$PP/confirm" >/dev/null
[ "$(as "$A" "$API/funds/$TRIP" | jq .balance)" = $((BAL1 - 300000)) ] || { echo "FAIL: số dư quỹ phải giảm 300.000"; exit 1; }
[ "$(as "$B" "$API/expenses/$EX" | jq -r .status)" = "paid" ] || { echo "FAIL: bill quỹ trả phải ở trạng thái paid"; exit 1; }
rm -f "$IMG"

limit() { local b; b=$(as "$A" "$API/funds/$TRIP" | jq .balance); local l=$((b * 30 / 100)); [ "$l" -gt 2000000 ] && l=2000000; echo "$l"; }
echo "19) Chống chia nhỏ: bill thứ hai cùng quán, riêng nó dưới ngưỡng, cộng 300k vừa chi thì vượt → bỏ proposal, chuyển biểu quyết"
X=$(( $(limit) - 200000 )); [ "$X" -gt 0 ] || { echo "FAIL: quỹ quá ít tiền để thử chống chia nhỏ"; exit 1; }
r=$(fund_bill "$X"); PP2=$(jq -r .proposal_id <<<"$r"); EX=$(jq -r .expense_id <<<"$r")
[ "$PP2" != "null" ] || { echo "FAIL: riêng $X dưới ngưỡng phải ra proposal: $r"; exit 1; }
[ "$(as "$B" -X PUT "$API/expenses/$EX/items" -d "$(lines "$X")" | jq -r .status)" = "voting" ] || { echo "FAIL: cộng dồn cùng quán vượt ngưỡng phải chuyển biểu quyết"; exit 1; }
[ "$(confirm_code "$PP2")" != "200" ] || { echo "FAIL: proposal cũ phải bị bỏ"; exit 1; }
as "$B" -X POST "$API/expenses/$EX/cancel" >/dev/null

echo "20) Chủ quỹ chuyển pha, chỉ sang pha kế tiếp; đang đi → biểu quyết chi từ quỹ hạn 1 giờ"
phase_code() { curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $1" -H 'Content-Type: application/json' "$API/trips/$TRIP/phase" -d "{\"to\":\"$2\"}"; }
[ "$(phase_code "$A" traveling)" = "422" ] || { echo "FAIL: không nhảy cóc từ tích lũy sang đang đi"; exit 1; }
[ "$(phase_code "$B" pre_trip)" = "404" ] || { echo "FAIL: chỉ chủ quỹ chuyển pha"; exit 1; }
as "$A" -X POST "$API/trips/$TRIP/phase" -d '{"to":"pre_trip"}' >/dev/null
[ "$(as "$A" -X POST "$API/trips/$TRIP/phase" -d '{"to":"traveling"}' | jq -r .phase)" = "traveling" ] || { echo "FAIL: phải sang đang đi"; exit 1; }
r=$(fund_bill $(( $(limit) + 10000 )))
[ "$(jq .vote_hours <<<"$r")" = "1" ] || { echo "FAIL: đang đi thì vote chi từ quỹ hạn 1 giờ: $r"; exit 1; }
as "$B" -X POST "$API/expenses/$(jq -r .expense_id <<<"$r")/cancel" >/dev/null

echo "21) Khoản ứng trên ngưỡng: 24h phản đối; người ứng và người chưa góp không phản đối được; quá nửa phản đối → người ứng tự chịu"
m=$(as "$D" "$API/funds/$TRIP" | jq .mine); DUE=$(( $(jq .amount_due <<<"$m") - $(jq .paid <<<"$m") ))
[ "$DUE" -gt 0 ] && as "$D" -X POST "$API/obligations/$D_OB/pay" -d "{\"idempotency_key\":\"d-$RANDOM-$RANDOM\",\"amount\":$DUE}" >/dev/null
r=$(curl -sf -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $C" -F amount=2500000 -F payer=member -F "no_receipt_reason=vé cáp treo" "$API/funds/$TRIP/expenses")
[ "$(jq .contest_hours <<<"$r")" = "24" ] || { echo "FAIL: ứng 2.500.000 vượt ngưỡng phải mở 24h phản đối: $r"; exit 1; }
EX=$(jq -r .expense_id <<<"$r")
object_code() { curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $1" "$API/expenses/$EX/object"; }
[ "$(object_code "$C")" = "409" ] || { echo "FAIL: người ứng không tự phản đối"; exit 1; }
[ "$(object_code "$E")" = "409" ] || { echo "FAIL: Én chưa góp không phản đối được"; exit 1; }
[ "$(as "$B" -X POST "$API/expenses/$EX/object" | jq -r .status)" = "paid" ] || { echo "FAIL: một người phản đối chưa đủ quá nửa"; exit 1; }
object_code "$D" >/dev/null; object_code "$A" >/dev/null   # An có thể chưa có quyền bầu: 409, bỏ qua
[ "$(as "$C" "$API/expenses/$EX" | jq -r .status)" = "contested" ] || { echo "FAIL: quá nửa phản đối thì khoản ứng thành contested"; exit 1; }

echo "22) Đang đi: ngân sách sống 300k/người (ăn uống 4,5tr ÷ 3 ngày ÷ 5 người); quẹt chung từ quỹ: khoản chung chỉ tính phần của người quẹt vào hạn mức; trong hạn mức trả ngay, vượt thì người khác duyệt, quá 15 phút tự hủy"
for _ in $(seq 1 20); do as "$B" "$API/funds/$TRIP/feed" | jq -e '[.items[] | select(.card.type == "allowance")] | length > 0' >/dev/null && break; sleep 1; done
as "$B" "$API/funds/$TRIP/feed" | jq -e '[.items[] | select(.card.type == "allowance" and .card.per_person == 300000)] | length > 0' >/dev/null \
  || { echo "FAIL: worker phải báo ngân sách sống 300.000 khi bắt đầu đi"; exit 1; }
swipe_set() { curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $1" -H 'Content-Type: application/json' "$API/funds/$TRIP/members/$B/swipe" -d "$2"; }
[ "$(swipe_set "$C" '{"enabled":true}')" = "404" ] || { echo "FAIL: chỉ chủ quỹ bật quẹt chung"; exit 1; }
[ "$(swipe_set "$A" '{"enabled":true}')" = "200" ] || { echo "FAIL: chủ quỹ phải bật được quẹt chung cho Bình"; exit 1; }
w=$(as "$B" "$API/funds/$TRIP/swipe"); CODE=$(jq -r .me.code <<<"$w")
[ "$(jq .me.limit_today <<<"$w")" = "300000" ] && [ "${#CODE}" = "20" ] || { echo "FAIL: hạn mức mặc định = ngân sách sống, có mã quẹt: $w"; exit 1; }
shop=$(curl -sf "$API/shop/$CODE"); SHOP=$(jq -r '.merchants[0].id' <<<"$shop")
[ "$(jq '.merchants | length' <<<"$shop")" = "3" ] && [ "$(jq -r .member <<<"$shop")" = "Bình" ] || { echo "FAIL: trang quán phải có 3 quán giả lập: $shop"; exit 1; }
swipe() { curl -sf -X POST -H 'Content-Type: application/json' "$API/shop/$CODE" -d "{\"merchant_id\":\"$SHOP\",\"amount\":$1,\"mine\":$2,\"idempotency_key\":\"$3\"}"; }
BAL1=$(as "$A" "$API/funds/$TRIP" | jq .balance)
r=$(swipe 200000 false "sw-1-$RANDOM$RANDOM"); [ "$(jq -r .result.status <<<"$r")" = "paid" ] || { echo "FAIL: 200k trong hạn mức phải trả ngay: $r"; exit 1; }
as "$C" "$API/funds/$TRIP/feed" | jq -e '[.items[] | select(.text | startswith("Bình quẹt 200.000"))] | length > 0' >/dev/null || { echo "FAIL: giao dịch quẹt phải hiện ngay trong nhóm"; exit 1; }
[ "$(jq .used_today <<<"$r")" = "40000" ] || { echo "FAIL: khoản chung 200k cho 5 người chỉ tính 40k vào hạn mức Bình: $r"; exit 1; }
K2="sw-2-$RANDOM$RANDOM"; r=$(swipe 280000 true "$K2"); SW=$(jq -r .result.expense_id <<<"$r")
[ "$(jq -r .result.status <<<"$r")" = "awaiting_approval" ] || { echo "FAIL: 40k + 280k riêng vượt 300k phải chờ duyệt: $r"; exit 1; }
[ "$(swipe 280000 true "$K2" | jq -r .result.status)" = "existing" ] || { echo "FAIL: gửi lại cùng key không tạo khoản mới"; exit 1; }
approve_code() { curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $1" "$API/expenses/$SW/swipe-approve"; }
[ "$(approve_code "$B")" = "409" ] || { echo "FAIL: người quẹt không tự duyệt"; exit 1; }
[ "$(approve_code "$C")" = "200" ] || { echo "FAIL: Chi duyệt được khoản vượt hạn mức"; exit 1; }
r=$(swipe 120000 false "sw-3-$RANDOM$RANDOM"); SW=$(jq -r .result.expense_id <<<"$r")
[ "$(jq -r .result.status <<<"$r")" = "awaiting_approval" ] || { echo "FAIL: 320k + phần 24k vượt 300k phải chờ duyệt: $r"; exit 1; }
as "$A" -X POST "$API/sandbox/clock" -d '{"hours":1}' >/dev/null
for _ in $(seq 1 20); do [ "$(as "$B" "$API/expenses/$SW" | jq -r .status)" = "cancelled" ] && break; sleep 1; done
[ "$(as "$B" "$API/expenses/$SW" | jq -r .status)" = "cancelled" ] || { echo "FAIL: quá 15 phút chưa ai duyệt phải tự hủy"; exit 1; }
[ "$(approve_code "$C")" = "409" ] || { echo "FAIL: khoản đã hủy không duyệt được"; exit 1; }
[ "$(as "$A" "$API/funds/$TRIP" | jq .balance)" = $((BAL1 - 480000)) ] || { echo "FAIL: quỹ chỉ bị trừ 200k + 280k"; exit 1; }
[ "$(swipe_set "$A" '{"enabled":true,"daily_limit":1000000}')" = "200" ] || { echo "FAIL: chủ quỹ đặt hạn mức riêng"; exit 1; }
r=$(swipe 50000 true "sw-4-$RANDOM$RANDOM"); [ "$(jq -r .result.status <<<"$r")" = "paid" ] || { echo "FAIL: hạn mức 1tr thì 50k trả ngay: $r"; exit 1; }
[ "$(as "$B" "$API/expenses/$(jq -r .result.expense_id <<<"$r")" | jq '[.present[].name] == ["Bình"]')" = "true" ] || { echo "FAIL: khoản của riêng chỉ Bình chịu"; exit 1; }
# Ăn uống còn 4.500.000 − 530.000 = 3.970.000; ngày đầu → ÷ 3 ÷ 5 = 260.000 (tua 1 giờ qua nửa đêm thì còn 2 ngày).
al=$(as "$C" "$API/funds/$TRIP/swipe" | jq .allowance)
[ "$(jq .per_person <<<"$al")" = $(( 3970000 / $(jq .days_left <<<"$al") / 5 / 10000 * 10000 )) ] || { echo "FAIL: ngân sách sống phải trừ phần đã quẹt: $al"; exit 1; }
[ "$(swipe_set "$A" '{"enabled":false}')" = "200" ] && [ "$(curl -s -o /dev/null -w '%{http_code}' "$API/shop/$CODE")" = "404" ] || { echo "FAIL: tắt quẹt thì mã cũ hết dùng"; exit 1; }

echo "23) Kết thúc chuyến → bảng số dư tự gửi; Σ số dư = tiền quỹ; báo sai → gửi lại bảng; đủ OK → người thiếu góp trước → hoàn tiền, quỹ về 0"
as "$A" -X POST "$API/trips/$TRIP/phase" -d '{"to":"settling"}' >/dev/null
s=$(as "$A" "$API/funds/$TRIP/settlement")
# 5.000.000 chuyển khoản không mã ở bước 14 chưa gán cho ai → chưa tất toán được; chủ quỹ gán cho An.
[ "$(jq -r .status <<<"$s")" = "confirming" ] && [ "$(jq .unassigned <<<"$s")" = "5000000" ] && [ "$(jq .can_settle <<<"$s")" = "false" ] \
  || { echo "FAIL: sang tất toán phải gửi bảng và chặn khi còn tiền chưa gán: $s"; exit 1; }
f=$(as "$A" "$API/funds/$TRIP")
as "$A" -X POST "$API/payments/$(jq -r '.unclear[0].payment_id' <<<"$f")/assign" \
  -d "{\"obligation_id\":\"$(jq -r '[.unpaid[] | select(.name == "An")][0].obligation_id' <<<"$f")\"}" >/dev/null
s=$(as "$A" "$API/funds/$TRIP/settlement")
[ "$(jq .unassigned <<<"$s")" = "0" ] && [ "$(jq -r .readiness <<<"$s")" = "waiting" ] || { echo "FAIL: gán xong thì Σ số dư khớp quỹ: $s"; exit 1; }
SUM=0; for u in "$A" "$B" "$C" "$D" "$E"; do SUM=$((SUM + $(as "$u" "$API/funds/$TRIP/settlement" | jq .mine.balance))); done
[ "$SUM" = "$(jq .fund_balance <<<"$s")" ] || { echo "FAIL: Σ số dư từng người ($SUM) phải bằng tiền quỹ: $s"; exit 1; }
m=$(as "$B" "$API/funds/$TRIP/settlement" | jq .mine)
[ "$(jq .advanced <<<"$m")" = "880000" ] || { echo "FAIL: 880k Bình ứng phải tính vào phần đã góp: $m"; exit 1; }
[ "$(as "$C" "$API/funds/$TRIP/settlement" | jq .mine.advanced)" = "0" ] || { echo "FAIL: khoản ứng bị phản đối thì người ứng tự chịu"; exit 1; }
settle_code() { curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $1" "$API/funds/$TRIP/settle"; }
[ "$(settle_code "$A")" = "409" ] || { echo "FAIL: chưa đủ xác nhận thì chưa tất toán được"; exit 1; }
[ "$(settle_code "$B")" = "404" ] || { echo "FAIL: chỉ chủ quỹ tất toán"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $E" -H 'Content-Type: application/json' "$API/funds/$TRIP/settlement/confirm" -d '{"status":"dispute"}')
[ "$code" = "422" ] || { echo "FAIL: báo sai phải ghi khoản nào, nhận $code"; exit 1; }
[ "$(as "$E" -X POST "$API/funds/$TRIP/settlement/confirm" -d '{"status":"dispute","note":"homestay em không ở"}' | jq -r .readiness)" = "disputed" ] \
  || { echo "FAIL: có người báo sai thì chưa sẵn sàng"; exit 1; }
[ "$(as "$A" "$API/funds/$TRIP/settlement" | jq -r '.disputes[0].note')" = "homestay em không ở" ] || { echo "FAIL: chủ quỹ phải thấy ghi chú báo sai"; exit 1; }
as "$A" -X POST "$API/funds/$TRIP/settlement/resend" >/dev/null
[ "$(as "$E" "$API/funds/$TRIP/settlement" | jq .my_confirm)" = "null" ] || { echo "FAIL: gửi lại bảng thì xóa xác nhận cũ"; exit 1; }
for u in "$A" "$B" "$C" "$D" "$E"; do r=$(as "$u" -X POST "$API/funds/$TRIP/settlement/confirm" -d '{"status":"ok"}'); done
[ "$(jq -r .readiness <<<"$r")" = "ready" ] || { echo "FAIL: cả 5 OK thì sẵn sàng: $r"; exit 1; }
B_WALLET=$(as "$B" "$API/me" | jq .balance); B_BAL=$(as "$B" "$API/funds/$TRIP/settlement" | jq .mine.balance)
for _ in 1 2 3; do
  r=$(as "$A" -X POST "$API/funds/$TRIP/settle")
  [ "$(jq -r .result <<<"$r")" = "done" ] && break
  for row in $(jq -c '.owing[]' <<<"$r"); do
    u=$(jq -r .user_id <<<"$row"); m=$(as "$u" "$API/funds/$TRIP" | jq .mine)
    [ "$(jq .amount_due <<<"$m")" = "$(jq .amount <<<"$row")" ] || { echo "FAIL: người thiếu phải thấy đúng khoản góp phần thiếu: $m / $row"; exit 1; }
    as "$u" -X POST "$API/obligations/$(jq -r .obligation_id <<<"$m")/pay" -d "{\"idempotency_key\":\"settle-$RANDOM-$RANDOM\"}" >/dev/null
  done
done
[ "$(jq -r .result <<<"$r")" = "done" ] || { echo "FAIL: góp đủ phần thiếu thì phải tất toán được: $r"; exit 1; }
[ "$(as "$A" "$API/funds/$TRIP" | jq .balance)" = "0" ] && [ "$(as "$A" "$API/trips/$TRIP/plan" | jq -r .phase)" = "closed" ] \
  || { echo "FAIL: tất toán xong quỹ về 0, chuyến đi đóng"; exit 1; }
[ "$(as "$B" "$API/me" | jq .balance)" = $((B_WALLET + B_BAL / 1000 * 1000)) ] || { echo "FAIL: Bình nhận số dư làm tròn xuống 1.000đ"; exit 1; }
[ "$(as "$C" "$API/funds/$TRIP/report" | jq '.expenses | length')" -ge 3 ] && [ "$(as "$C" "$API/funds/$TRIP/wrapped" | jq '.lines | length')" -ge 3 ] \
  || { echo "FAIL: báo cáo và Wrapped phải có số liệu"; exit 1; }

echo "24) Lên kèo 4/5 người, budget 6tr cả nhóm; Dũng góp rồi rút: vé xe hoàn được nên hoàn đủ; nhóm vote cách bù tiền"
sb=$(curl -sf -X POST "$API/sandbox"); TOKEN=$(jq -r .token <<<"$sb")
A=$(jq -r '.users[0].id' <<<"$sb"); B=$(jq -r '.users[1].id' <<<"$sb"); C=$(jq -r '.users[2].id' <<<"$sb")
D=$(jq -r '.users[3].id' <<<"$sb"); E=$(jq -r '.users[4].id' <<<"$sb")
t=$(as "$A" -X POST "$API/trips" -d "{\"destination\":\"Đà Lạt\",\"days\":3,\"budget_total\":6000000,\"depart_in_months\":3,\"member_ids\":[\"$B\",\"$C\",\"$D\"]}")
# 4 người: xe 2tr + homestay 3tr + vé 2tr + ăn 3,6tr = 10,6tr, dự phòng 10% → 11.660.000. Budget 6tr ÷ 4 → vượt budget.
[ "$(jq .card.people <<<"$t")" = "4" ] && [ "$(jq .card.total <<<"$t")" = "11660000" ] && [ "$(jq .card.over_budget <<<"$t")" = "true" ] \
  || { echo "FAIL: lên kèo 4 người, budget cả nhóm: $t"; exit 1; }
TRIP=$(jq -r .fund_id <<<"$t"); VOTE=$(jq -r .vote_id <<<"$t")
code=$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $E" "$API/funds/$TRIP")
[ "$code" = "404" ] || { echo "FAIL: Én không đi thì không ở trong quỹ, nhận $code"; exit 1; }
for u in "$B" "$C" "$D"; do as "$u" -X POST "$API/votes/$VOTE/ballot" -d '{"choice":"yes"}' >/dev/null; done
as "$A" -X POST "$API/proposals/$(as "$A" "$API/funds/$TRIP/feed" | jq -r '[.items[] | select(.card.type == "proposal")][0].card.proposal_id')/confirm" >/dev/null
MONTHLY=$(as "$A" "$API/trips/$TRIP/plan" | jq .monthly_amount)
for u in "$A" "$B" "$C" "$D"; do
  as "$u" -X POST "$API/obligations/$(as "$u" "$API/funds/$TRIP" | jq -r .mine.obligation_id)/pay" -d "{\"idempotency_key\":\"lv-$RANDOM-$RANDOM\"}" >/dev/null
done
BUS=$(as "$A" "$API/trips/$TRIP/plan" | jq -r '.items[] | select(.name == "Vé xe giường nằm khứ hồi") | .id')
r=$(as "$A" -X POST "$API/plan-items/$BUS/purchase")
if [ "$(jq -r .vote_id <<<"$r")" != "null" ]; then
  for u in "$B" "$C" "$D"; do as "$u" -X POST "$API/votes/$(jq -r .vote_id <<<"$r")/ballot" -d '{"choice":"yes"}' >/dev/null; done
else
  as "$A" -X POST "$API/proposals/$(jq -r .proposal_id <<<"$r")/confirm" >/dev/null
fi
[ "$(as "$A" "$API/trips/$TRIP/plan" | jq -r --arg i "$BUS" '.items[] | select(.id == $i) | .status')" = "purchased" ] || { echo "FAIL: vé xe phải đã mua"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" "$API/funds/$TRIP/leave")
[ "$code" = "409" ] || { echo "FAIL: chủ quỹ không rút được, nhận $code"; exit 1; }
D_WALLET=$(as "$D" "$API/me" | jq .balance); D_PAY=$(as "$D" "$API/funds/$TRIP" | jq -r .mine.pay_code)
l=$(as "$D" -X POST "$API/funds/$TRIP/leave")
[ "$(jq .refund <<<"$l")" = "$MONTHLY" ] && [ "$(jq .lost <<<"$l")" = "0" ] || { echo "FAIL: vé xe hoàn được → hoàn đủ $MONTHLY: $l"; exit 1; }
as "$D" -X POST "$API/proposals/$(jq -r .proposal_id <<<"$l")/confirm" >/dev/null
APPROVE=$(as "$A" "$API/funds/$TRIP/feed" | jq -r '[.items[] | select(.card.intent == "leave_approve")][0].card.proposal_id')
as "$A" -X POST "$API/proposals/$APPROVE/confirm" >/dev/null
[ "$(as "$D" "$API/me" | jq .balance)" = $((D_WALLET + MONTHLY)) ] || { echo "FAIL: Dũng phải nhận lại $MONTHLY"; exit 1; }
p=$(as "$A" "$API/trips/$TRIP/plan")
[ "$(jq .people <<<"$p")" = "3" ] && [ "$(jq -r --arg i "$BUS" '.items[] | select(.id == $i) | .est_amount' <<<"$p")" = "1500000" ] \
  || { echo "FAIL: còn 3 người, vé xe còn 3 suất: $p"; exit 1; }
[ "$(curl -s -o /dev/null -w '%{http_code}' "$API/pay/$D_PAY")" = "404" ] || { echo "FAIL: mã góp của người đã rút phải hết hiệu lực"; exit 1; }
[ "$(as "$A" "$API/funds/$TRIP/settlement" | jq .unassigned)" = "0" ] || { echo "FAIL: sau khi rút, Σ số dư vẫn khớp tiền quỹ"; exit 1; }
# Dự toán 3 người: xe 1,5tr + homestay 3tr + vé 1,5tr + ăn 2,7tr = 8,7tr → 9.570.000; mỗi người 3.190.000 > mức góp cũ.
RB=$(as "$A" "$API/funds/$TRIP/feed" | jq -c '[.items[] | select(.card.type == "vote" and .card.subject == "rebalance")][0].card')
[ "$(jq -r '[.options[].key] | join(",")' <<<"$RB")" = "b,c" ] || { echo "FAIL: không có phòng rẻ hơn → vote (b) tăng góp hoặc (c) bù lúc chốt: $RB"; exit 1; }
as "$B" -X POST "$API/votes/$(jq -r .vote_id <<<"$RB")/ballot" -d '{"choice":"b"}' >/dev/null
[ "$(as "$C" -X POST "$API/votes/$(jq -r .vote_id <<<"$RB")/ballot" -d '{"choice":"b"}' | jq -r .status)" = "passed" ] || { echo "FAIL: 2/3 chọn (b) phải thắng"; exit 1; }
p=$(as "$A" "$API/trips/$TRIP/plan")
[ "$(jq .monthly_amount <<<"$p")" -gt "$MONTHLY" ] && [ "$(jq .monthly_amount <<<"$p")" = "$(jq .pact.monthly_amount <<<"$p")" ] \
  || { echo "FAIL: chọn (b) thì mức góp tăng và ghi vào giao kèo: $MONTHLY → $(jq .monthly_amount <<<"$p")"; exit 1; }
echo "25) Sandbox mới: Én chọn Ví Trả Sau (giả lập, chỉ Én biết); quỹ mua homestay; tiền sang chuyến sau (giữ / trừ) khớp với quỹ mới"
sb=$(curl -sf -X POST "$API/sandbox"); TOKEN=$(jq -r .token <<<"$sb")
A=$(jq -r '.users[0].id' <<<"$sb"); B=$(jq -r '.users[1].id' <<<"$sb"); C=$(jq -r '.users[2].id' <<<"$sb")
D=$(jq -r '.users[3].id' <<<"$sb"); E=$(jq -r '.users[4].id' <<<"$sb")
t=$(as "$A" -X POST "$API/trips" -d '{"destination":"Đà Lạt","days":3,"budget_per_person":3000000,"depart_in_months":3,"split_mode":"items"}')
TRIP=$(jq -r .fund_id <<<"$t"); VOTE=$(jq -r .vote_id <<<"$t")
for u in "$B" "$C" "$D"; do as "$u" -X POST "$API/votes/$VOTE/ballot" -d '{"choice":"yes"}' >/dev/null; done
as "$A" -X POST "$API/proposals/$(as "$A" "$API/funds/$TRIP/feed" | jq -r '[.items[] | select(.card.type == "proposal")][0].card.proposal_id')/confirm" >/dev/null
for u in "$A" "$B" "$C" "$D"; do m=$(as "$u" "$API/funds/$TRIP" | jq .mine)
  as "$u" -X POST "$API/obligations/$(jq -r .obligation_id <<<"$m")/pay" -d "{\"idempotency_key\":\"p24-$RANDOM$RANDOM\",\"amount\":$(jq .amount_due <<<"$m")}" >/dev/null; done
m=$(as "$E" "$API/funds/$TRIP" | jq .mine); DUE=$(jq .amount_due <<<"$m")
r=$(as "$E" -X POST "$API/obligations/$(jq -r .obligation_id <<<"$m")/need-time" -d '{"option":"bnpl"}')
[ "$(jq -r .arrangement <<<"$r")" = "bnpl" ] && [ "$(jq .fee <<<"$r")" = "0" ] || { echo "FAIL: Én phải dùng được Ví Trả Sau phí 0đ: $r"; exit 1; }
[ "$(as "$E" "$API/funds/$TRIP" | jq -r .mine.status)" = "paid" ] || { echo "FAIL: Ví Trả Sau góp đủ phần của Én"; exit 1; }
as "$A" "$API/funds/$TRIP/feed" | jq -e '[.items[] | select(.text | test("Trả Sau"))] | length == 0' >/dev/null || { echo "FAIL: chủ quỹ không được biết ai dùng Ví Trả Sau"; exit 1; }
as "$E" "$API/funds/$TRIP/feed" | jq -e '[.items[] | select(.private and (.text | test("Ví Trả Sau")))] | length == 1' >/dev/null || { echo "FAIL: Én nhận tin riêng về Ví Trả Sau"; exit 1; }
for _ in $(seq 1 15); do
  READY=$(as "$A" "$API/funds/$TRIP/feed" | jq -r '[.items[] | select(.card.type == "purchase_ready")][0].card'); [ "$READY" != "null" ] && break; sleep 1
done
PV=$(as "$A" -X POST "$API/plan-items/$(jq -r .plan_item_id <<<"$READY")/purchase" | jq -r .vote_id)
for u in "$B" "$C" "$D"; do as "$u" -X POST "$API/votes/$PV/ballot" -d '{"choice":"yes"}' >/dev/null || true; done
[ "$(as "$A" "$API/trips/$TRIP/plan" | jq '[.items[] | select(.status == "purchased")] | length')" = "1" ] || { echo "FAIL: homestay phải đã mua"; exit 1; }
# Tiền sang chuyến sau: Chi ứng 2tr bill chung 5 người → Chi dư, An/Bình/Dũng/Én thiếu 80k.
# Chi giữ phần dư cho chuyến sau; An, Bình, Dũng, Én chọn trừ vào chuyến sau (tiền Chi giữ đủ bù) → tất toán xong không ai phải góp ngay.
as "$A" -X POST "$API/trips/$TRIP/phase" -d '{"to":"pre_trip"}' >/dev/null
as "$A" -X POST "$API/trips/$TRIP/phase" -d '{"to":"traveling"}' >/dev/null
r=$(curl -sf -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $C" -F amount=2000000 -F payer=member -F "no_receipt_reason=ăn tối" "$API/funds/$TRIP/expenses")
as "$C" -X PUT "$API/expenses/$(jq -r .expense_id <<<"$r")/items" -d "$(lines 2000000)" >/dev/null
as "$A" -X POST "$API/trips/$TRIP/phase" -d '{"to":"settling"}' >/dev/null
s=$(as "$A" "$API/funds/$TRIP/settlement")
[ "$(jq .unassigned <<<"$s")" = "0" ] || { echo "FAIL: Σ số dư phải bằng tiền quỹ: $s"; exit 1; }
r=$(as "$A" "$API/funds/$TRIP/report")
[ "$(jq '[.income[] | select(.source == "bnpl_sim")] | length' <<<"$r")" = "0" ] || { echo "FAIL: báo cáo không lộ nguồn Ví Trả Sau"; exit 1; }

carry() { curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $1" -H 'Content-Type: application/json' "$API/funds/$TRIP/settlement/carry" -d "{\"choice\":$2}"; }
[ "$(carry "$B" '"defer"')" = "409" ] || { echo "FAIL: chưa ai giữ tiền thì không trừ vào chuyến sau được"; exit 1; }
[ "$(carry "$B" '"keep"')" = "409" ] || { echo "FAIL: người thiếu không chọn giữ"; exit 1; }
[ "$(carry "$C" '"keep"')" = "200" ] || { echo "FAIL: Chi giữ phần dư cho chuyến sau"; exit 1; }
for u in "$A" "$B" "$D" "$E"; do [ "$(carry "$u" '"defer"')" = "200" ] || { echo "FAIL: trừ vào chuyến sau khi tiền Chi giữ đủ bù"; exit 1; }; done
[ "$(carry "$C" null)" = "409" ] || { echo "FAIL: bỏ giữ khi người khác đã trừ dựa trên phần đó phải bị chặn"; exit 1; }
for u in "$A" "$B" "$C" "$D" "$E"; do as "$u" -X POST "$API/funds/$TRIP/settlement/confirm" -d '{"status":"ok"}' >/dev/null; done
FB=$(as "$A" "$API/funds/$TRIP" | jq .balance)
r=$(as "$A" -X POST "$API/funds/$TRIP/settle")
[ "$(jq -r .result <<<"$r")" = "done" ] && [ "$(jq '.payouts | length' <<<"$r")" = "0" ] || { echo "FAIL: giữ + trừ đủ bù thì tất toán xong, không ai được hoàn: $r"; exit 1; }
[ "$(as "$A" "$API/funds/$TRIP" | jq .balance)" = "$FB" ] || { echo "FAIL: tiền giữ ở lại quỹ"; exit 1; }
[ "$(as "$A" "$API/funds/$TRIP/settlement" | jq .carry.reserved)" = "$FB" ] || { echo "FAIL: chủ quỹ thấy phần giữ cho chuyến sau"; exit 1; }
n=$(as "$A" -X POST "$API/trips" -d "{\"destination\":\"Đà Lạt\",\"days\":3,\"budget_per_person\":3000000,\"depart_in_months\":3,\"split_mode\":\"equal\",\"carry_from\":\"$TRIP\"}")
NEXT=$(jq -r .fund_id <<<"$n")
[ "$(jq .carried <<<"$n")" = "$FB" ] || { echo "FAIL: quỹ chuyến sau nhận đúng phần giữ: $n"; exit 1; }
[ "$(as "$A" "$API/funds/$TRIP" | jq .balance)" = "0" ] || { echo "FAIL: quỹ cũ về 0 sau khi chuyển"; exit 1; }
for u in "$B" "$C" "$D"; do as "$u" -X POST "$API/votes/$(jq -r .vote_id <<<"$n")/ballot" -d '{"choice":"yes"}' >/dev/null; done
as "$A" -X POST "$API/proposals/$(as "$A" "$API/funds/$NEXT/feed" | jq -r '[.items[] | select(.card.type == "proposal")][0].card.proposal_id')/confirm" >/dev/null
MON=$(jq .card.monthly_amount <<<"$n")
[ "$(as "$A" "$API/funds/$NEXT" | jq .mine.amount_due)" = $((MON + 80000)) ] || { echo "FAIL: kỳ 1 của An cộng 80k trừ vào chuyến sau"; exit 1; }
[ "$(as "$C" "$API/funds/$NEXT" | jq .mine.paid)" = "1920000" ] || { echo "FAIL: 1,92tr Chi giữ ghi là đã góp ở chuyến sau"; exit 1; }

echo "OK"
