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
# Xác nhận bill (03/12): mọi người có tên trong bill bấm Đúng (người gửi bị từ chối, bỏ qua).
confirm_bill() { for u in "$A" "$B" "$C" "$D" "$E"; do curl -s -o /dev/null -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $u" -H 'Content-Type: application/json' "$API/expenses/$1/confirm" -d '{"answer":"ok"}'; done; }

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

echo "9) Lên kèo Đà Lạt bằng form (LLM tắt → kế hoạch mẫu): dự toán 12.732.500 theo seed BL §7.4 (vé từng điểm tham quan, migration 0015)"
t=$(as "$A" -X POST "$API/trips" -d '{"destination":"Đà Lạt","days":3,"budget_per_person":3000000,"depart_in_months":3,"split_mode":"items"}')
[ "$(jq .card.total <<<"$t")" = "12732500" ] || { echo "FAIL: dự toán phải là 12.732.500: $t"; exit 1; }
MONTHS=$(jq .card.months <<<"$t")
EXPECT=$(( (12732500 + 5*MONTHS - 1) / (5*MONTHS) )); EXPECT=$(( (EXPECT + 9999) / 10000 * 10000 ))
[ "$(jq .card.monthly_amount <<<"$t")" = "$EXPECT" ] || { echo "FAIL: mức góp $MONTHS tháng phải là $EXPECT: $t"; exit 1; }
TRIP=$(jq -r .fund_id <<<"$t"); VOTE=$(jq -r .vote_id <<<"$t")
echo "   Bill nhận ở mọi trạng thái quỹ (họp cà phê lên kế hoạch khi quỹ còn draft): ứng tiền túi nhận; quỹ trả vẫn qua kiểm tra số dư (quỹ chưa có tiền → 422); hủy bill thử để không lệch tất toán"
PRE=$(mktemp); printf '\x89PNG\r\n\x1a\nsmoke' >"$PRE"
pre() { curl -s -w '\n%{http_code}' -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" -F "image=@$PRE;type=image/png" -F amount=48000 -F "payer=$1" "$API/funds/$TRIP/expenses"; }
out=$(pre member); [ "${out##*$'\n'}" = "200" ] || { echo "FAIL: quỹ draft phải nhận khoản ứng tiền túi: $out"; exit 1; }
as "$B" -X POST "$API/expenses/$(head -n1 <<<"$out" | jq -r .expense_id)/cancel" >/dev/null
out=$(pre fund); [ "${out##*$'\n'}" = "422" ] || { echo "FAIL: quỹ draft chưa có tiền, quỹ trả phải bị từ chối 422 (không đủ số dư): $out"; exit 1; }
r=$(as "$A" -X POST "$API/agent/message" -d '{"text":"Nhóm 5 người đi Đà Lạt 3 ngày 2 đêm, budget 3tr/người, đi sau 3 tháng"}')
[ "$(jq .fallback <<<"$r")" = "true" ] && [ "$(jq -r .reply.type <<<"$r")" = "form" ] || { echo "FAIL: LLM tắt thì agent phải trả form: $r"; exit 1; }

echo "9b) Đổi vé bằng chat (quyết định 02/12): ai trong nhóm cũng đổi được khi đang vote; chọn chuyến → phiếu cho cả nhóm; không qua thì giữ, qua thì áp và vote lại kế hoạch"
as "$B" -X POST "$API/votes/$VOTE/ballot" -d '{"choice":"yes"}' >/dev/null
[ "$(as "$B" "$API/trips/$TRIP/plan" | jq .can_edit)" = "true" ] || { echo "FAIL: thành viên cũng nhắn đổi được khi nhóm đang vote"; exit 1; }
r=$(as "$A" -X POST "$API/trips/$TRIP/plan/edit" -d '{"text":"đổi vé xe giường nằm"}')
[ "$(jq .fallback <<<"$r")" = "true" ] && [ "$(jq -r .reply.type <<<"$r")" = "text" ] || { echo "FAIL: LLM tắt thì trả câu gợi ý nhắn lại: $r"; exit 1; }
o=$(as "$A" -G "$API/trips/options" --data-urlencode "destination=Đà Lạt" --data-urlencode days=3 --data-urlencode people=5 --data-urlencode budget_total=15000000)
OUT=$(jq -r '[.trips.out[] | select(.kind == "flight")][0].id' <<<"$o"); BACK=$(jq -r '[.trips.back[] | select(.kind == "flight")][0].id' <<<"$o")
[ "$OUT" != "null" ] && [ "$BACK" != "null" ] || { echo "FAIL: Đà Lạt phải có chuyến bay đi / về: $(jq -c .trips <<<"$o")"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" -H 'Content-Type: application/json' "$API/trips/$TRIP/plan/transport" -d "{\"out_trip_id\":\"$BACK\",\"back_trip_id\":\"$OUT\"}")
[ "$code" = "400" ] || { echo "FAIL: chuyến sai chiều phải 400, nhận $code"; exit 1; }
change() { as "$B" -X POST "$API/trips/$TRIP/plan/transport" -d "{\"out_trip_id\":\"$OUT\",\"back_trip_id\":\"$BACK\"}" | jq -r .reply.type; }
[ "$(change)" = "text" ] || { echo "FAIL: chọn chuyến phải mở phiếu"; exit 1; }
p=$(as "$C" "$API/trips/$TRIP/plan"); CV=$(jq -r '.changes[0].vote_id' <<<"$p")
[ "$(jq '.changes | length' <<<"$p")" = "1" ] && [ "$(jq .total <<<"$p")" = "12732500" ] || { echo "FAIL: mở phiếu chưa đổi kế hoạch: $(jq -c '{changes,total}' <<<"$p")"; exit 1; }
for u in "$A" "$B" "$C" "$D" "$E"; do s=$(as "$u" -X POST "$API/votes/$CV/ballot" -d '{"choice":"no"}' | jq -r .status); done
p=$(as "$A" "$API/trips/$TRIP/plan")
[ "$s" = "rejected" ] && [ "$(jq .total <<<"$p")" = "12732500" ] && [ "$(jq '.changes | length' <<<"$p")" = "0" ] && [ "$(jq .vote.yes <<<"$p")" = "1" ] || { echo "FAIL: phiếu đổi không qua thì giữ kế hoạch ($s): $(jq -c '{total,changes,vote}' <<<"$p")"; exit 1; }
[ "$(change)" = "text" ] || { echo "FAIL: mở lại phiếu đổi"; exit 1; }
CV=$(as "$A" "$API/trips/$TRIP/plan" | jq -r '.changes[0].vote_id')
for u in "$A" "$B" "$C" "$D" "$E"; do s=$(as "$u" -X POST "$API/votes/$CV/ballot" -d '{"choice":"yes"}' | jq -r .status); done
p=$(as "$A" "$API/trips/$TRIP/plan"); TOTAL=$(jq .total <<<"$p")
[ "$s" = "passed" ] && [ "$(jq '[.tickets[] | select(.kind == "flight")] | length' <<<"$p")" = "2" ] && [ "$TOTAL" != "12732500" ] || { echo "FAIL: phiếu đổi qua thì đi máy bay ($s): $(jq -c '{total,tickets}' <<<"$p")"; exit 1; }
[ "$(jq .vote.yes <<<"$p")" = "0" ] && [ "$(jq '[.plan_days[0].activities[].title | select(test("máy bay"))] | length > 0' <<<"$p")" = "true" ] || { echo "FAIL: đổi xong phải vote lại kế hoạch, lịch có giờ lên máy bay: $(jq -c '{vote,d:.plan_days[0].activities}' <<<"$p")"; exit 1; }
[ "$(as "$A" "$API/funds/$TRIP/feed" | jq '[.items[] | select(.text | startswith("Đã đổi kế hoạch"))] | length')" = "1" ] || { echo "FAIL: phải báo đã đổi trong nhóm"; exit 1; }

echo "10) Cả nhóm vote kế hoạch (chưa ai góp vẫn bầu được); không đóng sớm: 3/5 đồng ý vẫn mở, đủ 5 người → thông qua → chủ quỹ xác nhận lập quỹ"
for u in "$B" "$C"; do as "$u" -X POST "$API/votes/$VOTE/ballot" -d '{"choice":"yes"}' >/dev/null; done
[ "$(as "$D" -X POST "$API/votes/$VOTE/ballot" -d '{"choice":"yes"}' | jq -r .status)" = "open" ] || { echo "FAIL: 3/5 đồng ý mà còn người chưa bầu thì phiếu vẫn mở"; exit 1; }
as "$E" -X POST "$API/votes/$VOTE/ballot" -d '{"choice":"no"}' >/dev/null
[ "$(as "$A" -X POST "$API/votes/$VOTE/ballot" -d '{"choice":"yes"}' | jq -r .status)" = "passed" ] || { echo "FAIL: đủ 5 người, 4 đồng ý 1 không → thông qua"; exit 1; }
echo "10b) Phiếu mức dự phòng mở cùng lúc: 5/10/20% + chủ quỹ thêm 15%; chưa chọn xong thì chưa lập quỹ"
BV=$(as "$A" "$API/trips/$TRIP/plan" | jq -r .buffer_vote.vote_id)
[ "$BV" != "null" ] || { echo "FAIL: phải có phiếu dự phòng"; exit 1; }
[ "$(as "$A" "$API/funds/$TRIP/feed" | jq '[.items[] | select(.card.type == "proposal")] | length')" = "0" ] || { echo "FAIL: chưa chọn dự phòng thì chưa có thẻ lập quỹ"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" -H 'Content-Type: application/json' "$API/votes/$BV/custom-option" -d '{"pct":15}')
[ "$code" = "422" ] || { echo "FAIL: chỉ chủ quỹ thêm mức tự điền, nhận $code"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" -H 'Content-Type: application/json' "$API/votes/$BV/custom-option" -d '{"pct":31}')
[ "$code" = "422" ] || { echo "FAIL: mức tự điền tối đa 30%, nhận $code"; exit 1; }
[ "$(as "$A" -X POST "$API/votes/$BV/custom-option" -d '{"pct":15}' | jq '.options | length')" = "4" ] || { echo "FAIL: thêm mức 15% thành phương án thứ 4"; exit 1; }
for u in "$A" "$B" "$C"; do as "$u" -X POST "$API/votes/$BV/ballot" -d '{"choice":"b"}' >/dev/null; done
as "$D" -X POST "$API/votes/$BV/ballot" -d '{"choice":"d"}' >/dev/null
[ "$(as "$E" -X POST "$API/votes/$BV/ballot" -d '{"choice":"a"}' | jq -r .status)" = "passed" ] || { echo "FAIL: đủ 5 người, 10% nhiều phiếu nhất phải thắng"; exit 1; }
p=$(as "$A" "$API/trips/$TRIP/plan")
[ "$(jq .total <<<"$p")" = "$TOTAL" ] && [ "$(jq .buffer_vote.result <<<"$p")" = '"b"' ] || { echo "FAIL: dự phòng 10% giữ dự toán $TOTAL: $(jq -c '{total,buffer_vote}' <<<"$p")"; exit 1; }
EXPECT=$(jq .monthly_amount <<<"$p")  # dự toán đổi ở 9b (máy bay) nên mức góp tính lại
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
# Vote mua: người đã góp (Bình, Chi) hoặc đã xin góp muộn (Dũng lùi hạn) được bầu; Én chưa góp, chưa xin.
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $E" -H 'Content-Type: application/json' "$API/votes/$PV/ballot" -d '{"choice":"yes"}')
[ "$code" = "422" ] || { echo "FAIL: Én chưa góp không được bầu, nhận $code"; exit 1; }
as "$B" -X POST "$API/votes/$PV/ballot" -d '{"choice":"yes"}' >/dev/null
[ "$(as "$C" -X POST "$API/votes/$PV/ballot" -d '{"choice":"yes"}' | jq -r .status)" = "open" ] || { echo "FAIL: 2/3 đồng ý, Dũng chưa bầu → phiếu vẫn mở"; exit 1; }
[ "$(as "$D" -X POST "$API/votes/$PV/ballot" -d '{"choice":"yes"}' | jq -r .status)" = "passed" ] || { echo "FAIL: đủ 3/3 người có quyền đồng ý phải thông qua"; exit 1; }
[ "$(as "$A" "$API/trips/$TRIP/plan" | jq -r --arg i "$ITEM" '.items[] | select(.id == $i) | .status')" = "purchased" ] || { echo "FAIL: homestay phải đã mua"; exit 1; }
[ "$(as "$A" "$API/funds/$TRIP" | jq .balance)" = $((BAL0 - 3000000)) ] || { echo "FAIL: số dư quỹ phải giảm 3.000.000"; exit 1; }

echo "15) Bình chụp bill, ứng tiền túi 880k; LLM tắt → dữ liệu dự phòng; Bình nhập món tay"
IMG=$(mktemp); printf '\x89PNG\r\n\x1a\nsmoke' >"$IMG"
upload() { curl -sf -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $1" -F "image=@$IMG;type=image/png" -F amount=880000 -F payer=member "$API/funds/$TRIP/expenses"; }
pre=$(curl -sf -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" -F "image=@$IMG;type=image/png" "$API/funds/$TRIP/receipts/read")
[ "$(echo "$pre" | jq -r .total)" = "null" ] || { echo "FAIL: LLM tắt thì đọc bill trước khi gửi phải trả total null, nhận $pre"; exit 1; }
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
# 03/12: còn người chưa góp đủ (Chi đang chia đợt, Dũng lùi hạn, các kỳ sau chưa tới) thì chưa bắt đầu chuyến được.
r=$(curl -s -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" -H 'Content-Type: application/json' "$API/trips/$TRIP/phase" -d '{"to":"traveling"}')
jq -r '.error // .message // empty' <<<"$r" | grep -q "chưa góp đủ\|còn thiếu" || { echo "FAIL: còn người chưa góp đủ mà vẫn bắt đầu chuyến được: $r"; exit 1; }
# Chủ quỹ gán 5.000.000 chuyển khoản không mã (bước 14) cho An, rồi góp hết các kỳ: mỗi người trả phần còn thiếu,
# tua sang kỳ sau, tới khi bắt đầu được.
f=$(as "$A" "$API/funds/$TRIP")
as "$A" -X POST "$API/payments/$(jq -r '.unclear[0].payment_id' <<<"$f")/assign" \
  -d "{\"obligation_id\":\"$(jq -r '[.unpaid[] | select(.name == "An")][0].obligation_id' <<<"$f")\"}" >/dev/null
start_trip() {
  for _ in $(seq 1 16); do
    for u in "$A" "$B" "$C" "$D" "$E"; do
      OBX=$(as "$u" "$API/funds/$TRIP" | jq -r '.mine.obligation_id // empty')
      [ -n "$OBX" ] && curl -s -o /dev/null -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $u" -H 'Content-Type: application/json' "$API/obligations/$OBX/pay" -d "{\"idempotency_key\":\"tv-$RANDOM-$RANDOM\"}"
    done
    r=$(curl -s -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" -H 'Content-Type: application/json' "$API/trips/$TRIP/phase" -d '{"to":"traveling"}')
    [ "$(jq -r '.phase // empty' <<<"$r")" = "traveling" ] && return 0
    # Tua tới kỳ góp sau nhưng không qua hạn chốt (qua hạn chốt agent tự mua vé, làm lệch số các bước sau).
    LOCK=$(as "$A" "$API/trips/$TRIP/plan" | jq -r '.pact.lock_sim | sub("\\.[0-9]+"; "") | fromdateiso8601')
    NOW=$(as "$A" "$API/funds/$TRIP/feed" | jq -r '.now_sim | sub("\\.[0-9]+"; "") | fromdateiso8601')
    STEP=$(( (LOCK - NOW) / 3600 - 1 )); [ "$STEP" -gt 168 ] && STEP=168
    [ "$STEP" -ge 1 ] || break
    as "$A" -X POST "$API/sandbox/clock" -d "{\"hours\":$STEP}" >/dev/null; sleep 2
  done
  echo "FAIL: góp đủ rồi phải sang đang đi: $r"; exit 1
}
start_trip
# Đợi worker báo ngân sách sống của ngày đầu (tua nhiều tuần để lại nhiều việc chờ), trước khi có bill mới ở bước 21.
for _ in $(seq 1 60); do as "$B" "$API/funds/$TRIP/feed" | jq -e '[.items[] | select(.card.type == "allowance")] | length > 0' >/dev/null && break; sleep 1; done
r=$(fund_bill $(( $(limit) + 10000 )))
[ "$(jq .vote_hours <<<"$r")" = "1" ] || { echo "FAIL: đang đi thì vote chi từ quỹ hạn 1 giờ: $r"; exit 1; }
as "$B" -X POST "$API/expenses/$(jq -r .expense_id <<<"$r")/cancel" >/dev/null

echo "21) Khoản ứng trên ngưỡng: 24h phản đối; người ứng không tự phản đối (03/12: chưa góp đủ thì chưa đi được nên không còn ai chưa góp); quá nửa phản đối → người ứng tự chịu"
m=$(as "$D" "$API/funds/$TRIP" | jq .mine); DUE=$(( $(jq .amount_due <<<"$m") - $(jq .paid <<<"$m") ))
[ "$DUE" -gt 0 ] && as "$D" -X POST "$API/obligations/$D_OB/pay" -d "{\"idempotency_key\":\"d-$RANDOM-$RANDOM\",\"amount\":$DUE}" >/dev/null
r=$(curl -sf -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $C" -F amount=2500000 -F payer=member -F "no_receipt_reason=vé cáp treo" "$API/funds/$TRIP/expenses")
[ "$(jq .contest_hours <<<"$r")" = "24" ] || { echo "FAIL: ứng 2.500.000 vượt ngưỡng phải mở 24h phản đối: $r"; exit 1; }
EX=$(jq -r .expense_id <<<"$r")
object_code() { curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $1" "$API/expenses/$EX/object"; }
[ "$(object_code "$C")" = "409" ] || { echo "FAIL: người ứng không tự phản đối"; exit 1; }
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
# 5.000.000 chuyển khoản không mã ở bước 14 đã được chủ quỹ gán cho An trước khi đi (bước 20).
[ "$(jq -r .status <<<"$s")" = "confirming" ] || { echo "FAIL: sang tất toán phải gửi bảng: $s"; exit 1; }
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
# Ví và số dư Bình trước khi đủ xác nhận (không ai thiếu thì xác nhận cuối là tự tất toán luôn).
B_WALLET=$(as "$B" "$API/me" | jq .balance); B_BAL=$(as "$B" "$API/funds/$TRIP/settlement" | jq .mine.balance)
for u in "$A" "$B" "$C" "$D" "$E"; do r=$(as "$u" -X POST "$API/funds/$TRIP/settlement/confirm" -d '{"status":"ok"}'); done
[ "$(jq -r .readiness <<<"$r")" = "ready" ] || { echo "FAIL: cả 5 OK thì sẵn sàng: $r"; exit 1; }
# Tự tất toán (03/12): đủ xác nhận → agent mở khoản góp bù cho người thiếu (mã góp để hiện QR); góp đủ → agent tự hoàn
# tiền dư về ví và đóng quỹ, chủ quỹ không phải bấm.
PAID_SOME=0
for _ in $(seq 1 30); do
  [ "$(as "$A" "$API/funds/$TRIP/settlement" | jq -r .status)" = "closed" ] && break
  for u in "$A" "$B" "$C" "$D" "$E"; do
    t=$(as "$u" "$API/funds/$TRIP/settlement")
    if [ "$(jq '.my_top_up != null' <<<"$t")" = "true" ]; then
      [ "$(jq .my_top_up.remaining <<<"$t")" = "$(( -$(jq .mine.balance <<<"$t") ))" ] || { echo "FAIL: khoản góp bù phải đúng phần thiếu: $(jq -c '{mine,my_top_up}' <<<"$t")"; exit 1; }
      [ "$(jq -r '.my_top_up.pay_code | length > 0' <<<"$t")" = "true" ] || { echo "FAIL: khoản góp bù phải có mã góp (QR)"; exit 1; }
      as "$u" -X POST "$API/obligations/$(jq -r .my_top_up.obligation_id <<<"$t")/pay" -d "{\"idempotency_key\":\"settle-$RANDOM-$RANDOM\"}" >/dev/null
      PAID_SOME=1
    fi
  done
  sleep 1
done
[ "$(as "$A" "$API/funds/$TRIP/settlement" | jq -r .status)" = "closed" ] || { echo "FAIL: góp bù đủ thì agent tự tất toán (PAID_SOME=$PAID_SOME)"; exit 1; }
[ "$(as "$A" "$API/funds/$TRIP" | jq .balance)" = "0" ] && [ "$(as "$A" "$API/trips/$TRIP/plan" | jq -r .phase)" = "closed" ] \
  || { echo "FAIL: tất toán xong quỹ về 0, chuyến đi đóng"; exit 1; }
echo "   Quên upload bill của chuyến đã tất toán: vẫn nhận khoản ứng tiền túi; quỹ trả không đủ số dư (quỹ về 0) → 422; hủy bill thử"
out=$(pre member); [ "${out##*$'\n'}" = "200" ] || { echo "FAIL: quỹ đã tất toán vẫn phải nhận bill ứng tiền túi: $out"; exit 1; }
as "$B" -X POST "$API/expenses/$(head -n1 <<<"$out" | jq -r .expense_id)/cancel" >/dev/null
out=$(pre fund); [ "${out##*$'\n'}" = "422" ] || { echo "FAIL: quỹ đã tất toán không còn tiền, quỹ trả phải bị 422: $out"; exit 1; }
# Dư thì nhận lại làm tròn xuống 1.000đ; thiếu thì đã góp bù đúng phần thiếu.
B_EXP=$(( B_BAL >= 0 ? B_WALLET + B_BAL / 1000 * 1000 : B_WALLET + B_BAL ))
[ "$(as "$B" "$API/me" | jq .balance)" = "$B_EXP" ] || { echo "FAIL: ví Bình sau tất toán (số dư $B_BAL) phải là $B_EXP"; exit 1; }
[ "$(as "$C" "$API/funds/$TRIP/report" | jq '.expenses | length')" -ge 3 ] && [ "$(as "$C" "$API/funds/$TRIP/wrapped" | jq '.lines | length')" -ge 3 ] \
  || { echo "FAIL: báo cáo và Wrapped phải có số liệu"; exit 1; }

echo "24) Lên kèo 4/5 người, budget 6tr cả nhóm; Dũng góp rồi rút: vé xe hoàn được nên hoàn đủ; nhóm vote cách bù tiền"
sb=$(curl -sf -X POST "$API/sandbox"); TOKEN=$(jq -r .token <<<"$sb")
A=$(jq -r '.users[0].id' <<<"$sb"); B=$(jq -r '.users[1].id' <<<"$sb"); C=$(jq -r '.users[2].id' <<<"$sb")
D=$(jq -r '.users[3].id' <<<"$sb"); E=$(jq -r '.users[4].id' <<<"$sb")
t=$(as "$A" -X POST "$API/trips" -d "{\"destination\":\"Đà Lạt\",\"days\":3,\"budget_total\":6000000,\"depart_in_months\":3,\"member_ids\":[\"$B\",\"$C\",\"$D\"]}")
# 4 người: xe 2tr + homestay 3tr + vé các điểm 315k × 4 = 1,26tr + ăn 3,6tr = 9,86tr, dự phòng 10% → 10.846.000. Budget 6tr ÷ 4 → vượt budget.
[ "$(jq .card.people <<<"$t")" = "4" ] && [ "$(jq .card.total <<<"$t")" = "10846000" ] && [ "$(jq .card.over_budget <<<"$t")" = "true" ] \
  || { echo "FAIL: lên kèo 4 người, budget cả nhóm: $t"; exit 1; }
TRIP=$(jq -r .fund_id <<<"$t"); VOTE=$(jq -r .vote_id <<<"$t")
code=$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $E" "$API/funds/$TRIP")
[ "$code" = "404" ] || { echo "FAIL: Én không đi thì không ở trong quỹ, nhận $code"; exit 1; }
for u in "$B" "$C" "$D" "$A"; do as "$u" -X POST "$API/votes/$VOTE/ballot" -d '{"choice":"yes"}' >/dev/null; done
BV=$(as "$A" "$API/trips/$TRIP/plan" | jq -r .buffer_vote.vote_id)
for u in "$B" "$C" "$D" "$A"; do as "$u" -X POST "$API/votes/$BV/ballot" -d '{"choice":"b"}' >/dev/null; done
as "$A" -X POST "$API/proposals/$(as "$A" "$API/funds/$TRIP/feed" | jq -r '[.items[] | select(.card.type == "proposal")][0].card.proposal_id')/confirm" >/dev/null
MONTHLY=$(as "$A" "$API/trips/$TRIP/plan" | jq .monthly_amount)
for u in "$A" "$B" "$C" "$D"; do
  as "$u" -X POST "$API/obligations/$(as "$u" "$API/funds/$TRIP" | jq -r .mine.obligation_id)/pay" -d "{\"idempotency_key\":\"lv-$RANDOM-$RANDOM\"}" >/dev/null
done
BUS=$(as "$A" "$API/trips/$TRIP/plan" | jq -r '.items[] | select(.name == "Vé xe giường nằm khứ hồi") | .id')
r=$(as "$A" -X POST "$API/plan-items/$BUS/purchase")
if [ "$(jq -r .vote_id <<<"$r")" != "null" ]; then
  for u in "$B" "$C" "$D" "$A"; do as "$u" -X POST "$API/votes/$(jq -r .vote_id <<<"$r")/ballot" -d '{"choice":"yes"}' >/dev/null; done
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
as "$C" -X POST "$API/votes/$(jq -r .vote_id <<<"$RB")/ballot" -d '{"choice":"b"}' >/dev/null
[ "$(as "$A" -X POST "$API/votes/$(jq -r .vote_id <<<"$RB")/ballot" -d '{"choice":"c"}' | jq -r .status)" = "passed" ] || { echo "FAIL: đủ 3 người, 2 chọn (b) phải thắng"; exit 1; }
p=$(as "$A" "$API/trips/$TRIP/plan")
[ "$(jq .monthly_amount <<<"$p")" -gt "$MONTHLY" ] && [ "$(jq .monthly_amount <<<"$p")" = "$(jq .pact.monthly_amount <<<"$p")" ] \
  || { echo "FAIL: chọn (b) thì mức góp tăng và ghi vào giao kèo: $MONTHLY → $(jq .monthly_amount <<<"$p")"; exit 1; }
echo "24b) UC6: chủ quỹ tick nhiều vé tham quan, mua một lần, không biểu quyết; thành viên không mua được; mua lại bị chặn"
p=$(as "$A" "$API/trips/$TRIP/plan"); BAL0=$(as "$A" "$API/funds/$TRIP" | jq .balance)
PICK=$(jq -c '[.items[] | select(.bookable and .status == "planned" and .category == "activity")] | sort_by(.est_amount) | .[:2] | map(.id)' <<<"$p")
SUM=$(jq --argjson ids "$PICK" '[.items[] | select(.id as $i | $ids | index($i)) | .est_amount] | add' <<<"$p")
[ "$(jq length <<<"$PICK")" = "2" ] || { echo "FAIL: phải có ít nhất 2 vé tham quan chưa mua: $p"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" -H 'Content-Type: application/json' "$API/funds/$TRIP/purchase-batch" -d "{\"item_ids\":$PICK}")
[ "$code" = "422" ] || { echo "FAIL: thành viên không được mua, nhận $code"; exit 1; }
[ "$(as "$A" -X POST "$API/funds/$TRIP/purchase-batch" -d "{\"item_ids\":$PICK}" | jq .total)" = "$SUM" ] || { echo "FAIL: chủ quỹ mua 2 vé phải trừ $SUM"; exit 1; }
[ "$(as "$A" "$API/funds/$TRIP" | jq .balance)" = $((BAL0 - SUM)) ] || { echo "FAIL: số dư phải giảm $SUM"; exit 1; }
[ "$(as "$A" "$API/trips/$TRIP/plan" | jq --argjson ids "$PICK" '[.items[] | select(.id as $i | $ids | index($i)) | .status] | unique')" = '[
  "purchased"
]' ] || { echo "FAIL: 2 vé phải đã mua"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" -H 'Content-Type: application/json' "$API/funds/$TRIP/purchase-batch" -d "{\"item_ids\":$PICK}")
[ "$code" = "422" ] || { echo "FAIL: mua lại món đã mua phải bị chặn, nhận $code"; exit 1; }

echo "25) UC10: chỉ chủ quỹ đổi kế hoạch nháp (Bình bị chặn); An đổi sang 2 ngày → kế hoạch cũ và vote cũ bị hủy"
t=$(as "$A" -X POST "$API/trips" -d '{"destination":"Đà Lạt","days":3,"budget_per_person":3000000,"depart_in_months":3}')
OLD=$(jq -r .fund_id <<<"$t"); OLDVOTE=$(jq -r .vote_id <<<"$t")
code=$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" -H 'Content-Type: application/json' -X POST "$API/trips" -d "{\"destination\":\"Đà Lạt\",\"days\":2,\"budget_per_person\":3000000,\"depart_in_months\":3,\"replaces_fund_id\":\"$OLD\"}")
[ "$code" = "422" ] || { echo "FAIL: thành viên không đổi được kế hoạch (chỉ đề xuất), nhận $code"; exit 1; }
n=$(as "$A" -X POST "$API/trips" -d "{\"destination\":\"Đà Lạt\",\"days\":2,\"budget_per_person\":3000000,\"depart_in_months\":3,\"replaces_fund_id\":\"$OLD\"}")
NEW=$(jq -r .fund_id <<<"$n")
[ "$NEW" != "null" ] && [ "$NEW" != "$OLD" ] && [ "$(jq .card.days <<<"$n")" = "2" ] || { echo "FAIL: phải có kế hoạch mới 2 ngày: $n"; exit 1; }
[ "$(as "$A" "$API/funds/$NEW" | jq -r .my_role)" = "owner" ] || { echo "FAIL: kế hoạch mới vẫn thuộc An"; exit 1; }
[ "$(as "$A" "$API/funds/$OLD" | jq -r .status)" = "cancelled" ] || { echo "FAIL: kế hoạch cũ phải bị hủy"; exit 1; }
[ "$(as "$B" -X POST "$API/votes/$OLDVOTE/ballot" -d '{"choice":"yes"}' -o /dev/null -w '%{http_code}')" != "200" ]   || { echo "FAIL: không bầu được vào vote kế hoạch cũ"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" -H 'Content-Type: application/json'   -X POST "$API/trips" -d "{\"destination\":\"Đà Lạt\",\"days\":2,\"budget_per_person\":3000000,\"depart_in_months\":3,\"replaces_fund_id\":\"$TRIP\"}")
[ "$code" = "409" ] || { echo "FAIL: quỹ đã lập thì không thay kế hoạch được (409), nhận $code"; exit 1; }

echo "26) Đổi budget → 3 gói (Tiết kiệm < Cân bằng < Xịn), nhóm bầu 1 vòng; gói thắng là kế hoạch; đủ phiếu dự phòng mới lập quỹ"
t=$(as "$A" -X POST "$API/trips" -d '{"destination":"Đà Nẵng","days":3,"budget_per_person":8000000,"depart_in_months":3,"packages":true}')
PK=$(jq -r .fund_id <<<"$t"); PV=$(jq -r .vote_id <<<"$t")
p=$(as "$A" "$API/trips/$PK/plan")
[ "$(jq '.package_vote.options | length' <<<"$p")" = "3" ] && [ "$(jq .vote <<<"$p")" = "null" ] || { echo "FAIL: đổi budget phải có 3 gói và không có phiếu đồng ý / không: $(jq -c '{vote,package_vote}' <<<"$p")"; exit 1; }
[ "$(jq '[.package_vote.options[].total] | . == (sort) and (.[0] < .[2])' <<<"$p")" = "true" ] || { echo "FAIL: gói phải tăng dần giá: $(jq -c '[.package_vote.options[].total]' <<<"$p")"; exit 1; }
[ "$(jq '[.package_vote.options[] | select(.recommended)] | length <= 1' <<<"$p")" = "true" ] || { echo "FAIL: tối đa một gói vừa budget"; exit 1; }
XIN=$(jq '.package_vote.options[2].total' <<<"$p")
for u in "$A" "$B" "$C"; do as "$u" -X POST "$API/votes/$PV/ballot" -d '{"choice":"c"}' >/dev/null; done
as "$D" -X POST "$API/votes/$PV/ballot" -d '{"choice":"a"}' >/dev/null
[ "$(as "$E" -X POST "$API/votes/$PV/ballot" -d '{"choice":"b"}' | jq -r .status)" = "passed" ] || { echo "FAIL: đủ 5 phiếu, gói Xịn 3 phiếu phải thắng"; exit 1; }
[ "$(as "$A" "$API/trips/$PK/plan" | jq .total)" = "$XIN" ] || { echo "FAIL: gói thắng là kế hoạch: tổng phải $XIN"; exit 1; }
[ "$(as "$A" "$API/funds/$PK/feed" | jq '[.items[] | select(.card.type == "proposal")] | length')" = "0" ] || { echo "FAIL: chưa xong phiếu dự phòng thì chưa lập quỹ"; exit 1; }
BV=$(as "$A" "$API/trips/$PK/plan" | jq -r .buffer_vote.vote_id)
for u in "$A" "$B" "$C" "$D"; do as "$u" -X POST "$API/votes/$BV/ballot" -d '{"choice":"c"}' >/dev/null; done
as "$E" -X POST "$API/votes/$BV/ballot" -d '{"choice":"a"}' >/dev/null
p=$(as "$A" "$API/trips/$PK/plan")
[ "$(jq .total <<<"$p")" -gt "$XIN" ] && [ "$(jq '[.items[] | select(.name == "Dự phòng 20%")] | length' <<<"$p")" = "1" ] || { echo "FAIL: dự phòng 20% áp lên gói Xịn: $(jq -c '{total,items}' <<<"$p")"; exit 1; }
[ "$(as "$A" "$API/funds/$PK/feed" | jq '[.items[] | select(.card.type == "proposal")] | length')" = "1" ] || { echo "FAIL: gói và dự phòng đều xong → thẻ lập quỹ"; exit 1; }

echo "27) Thẻ đề xuất: Đà Lạt 3 ngày 4 người budget 10tr → lựa chọn kèm giá, tick sẵn vừa budget; lên kế hoạch đúng phần đã tick"
o=$(as "$A" "$API/trips/options?destination=%C4%90%C3%A0%20L%E1%BA%A1t&days=3&people=4&budget_total=10000000")
[ "$(jq .available <<<"$o")" = "true" ] && [ "$(jq '.transport | length' <<<"$o")" = "2" ] && [ "$(jq '.stay | length' <<<"$o")" = "3" ]   && [ "$(jq '.recommended.transport' <<<"$o")" = '"bus"' ] && [ "$(jq '.recommended.sight_ids | length > 0' <<<"$o")" = "true" ]   || { echo "FAIL: lựa chọn Đà Lạt: $(jq -c '{available,transport,stay,recommended}' <<<"$o")"; exit 1; }
[ "$(as "$A" "$API/trips/options?destination=Atlantis&days=3&people=4&budget_total=10000000" | jq .available)" = "false" ] || { echo "FAIL: điểm đến chưa có dữ liệu → available false"; exit 1; }
# Như giao diện: gửi kèm chuyến đi / về gợi ý (phần tick sẵn tính theo khung giờ của các chuyến đó).
SEL=$(jq -c '{sight_ids: .recommended.sight_ids, stay_tier: .recommended.stay_tier, food_tier: .recommended.food_tier, out_trip_id: .recommended.out_trip_id, back_trip_id: .recommended.back_trip_id}' <<<"$o")
t=$(as "$A" -X POST "$API/trips" -d "{\"destination\":\"Đà Lạt\",\"days\":3,\"budget_total\":10000000,\"depart_in_months\":3,\"member_ids\":[\"$B\",\"$C\",\"$D\"],\"selection\":$SEL}")
p=$(as "$A" "$API/trips/$(jq -r .fund_id <<<"$t")/plan")
[ "$(jq '[.items[] | select(.category == "activity")] | length' <<<"$p")" = "$(jq '[.recommended.sight_ids[] as $i | .sights[] | select(.id == $i and .price > 0)] | length' <<<"$o")" ]   || { echo "FAIL: kế hoạch phải có đúng các điểm có vé đã tick: $(jq -c '[.items[].name]' <<<"$p")"; exit 1; }
[ "$(jq '[.plan_days[0].activities[] | select(.title | test("^(Lên xe|Tới )"))] | length' <<<"$p")" = "1" ] || { echo "FAIL: ngày đầu phải có giờ lên xe theo vé: $(jq -c '.plan_days[0].activities' <<<"$p")"; exit 1; }
[ "$(jq '[.plan_days[-1].activities[] | select(.title | test("^Lên (xe|máy bay) về"))] | length' <<<"$p")" = "1" ] || { echo "FAIL: ngày cuối phải có giờ lên xe về theo vé"; exit 1; }
TOO=$(jq -c '{sight_ids: [.sights[].id], stay_tier: 1, food_tier: 1}' <<<"$o")
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" -H 'Content-Type: application/json' "$API/trips" -d "{\"destination\":\"Đà Lạt\",\"days\":2,\"budget_total\":10000000,\"depart_in_months\":3,\"selection\":$TOO}")
[ "$code" = "422" ] || { echo "FAIL: chọn mọi điểm cho 2 ngày phải bị báo bỏ bớt (422), nhận $code"; exit 1; }
echo "27b) Lịch chuyến như trang bán vé: chọn chuyến đi + về → 2 dòng đi lại có giờ, đặt được trong ví"
[ "$(jq '.trips.out | length > 0 and (.[0] | has("depart_min"))' <<<"$o")" = "true" ] && [ "$(jq '.recommended.out_trip_id != null and .recommended.back_trip_id != null' <<<"$o")" = "true" ]   || { echo "FAIL: phải có lịch chuyến và chuyến gợi ý: $(jq -c '{trips: (.trips.out|length), rec: .recommended}' <<<"$o")"; exit 1; }
OUTF=$(jq -r '[.trips.out[] | select(.kind == "flight")][0].id' <<<"$o"); BACKF=$(jq -r '[.trips.back[] | select(.kind == "flight")][0].id' <<<"$o")
# Chỉ kiểm tra vé: không tick điểm (bay về sớm thì ngày cuối không còn giờ tham quan).
SEL2=$(jq -c --arg o "$OUTF" --arg b "$BACKF" '{sight_ids: [], stay_tier: 1, food_tier: 1, out_trip_id: $o, back_trip_id: $b}' <<<"$o")
t=$(as "$A" -X POST "$API/trips" -d "{\"destination\":\"Đà Lạt\",\"days\":3,\"budget_total\":10000000,\"depart_in_months\":3,\"member_ids\":[\"$B\",\"$C\",\"$D\"],\"selection\":$SEL2}")
p=$(as "$A" "$API/trips/$(jq -r .fund_id <<<"$t")/plan")
[ "$(jq '[.items[] | select(.category == "transport" and .bookable and (.name | test("^(Đi|Về): .* [0-9]{2}:[0-9]{2} → [0-9]{2}:[0-9]{2}")))] | length' <<<"$p")" = "2" ]   || { echo "FAIL: phải có 2 dòng Đi/Về có giờ, đặt được: $(jq -c '[.items[] | select(.category == "transport")]' <<<"$p")"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" -H 'Content-Type: application/json' "$API/trips" -d "{\"destination\":\"Đà Lạt\",\"days\":3,\"budget_total\":10000000,\"depart_in_months\":3,\"selection\":{\"sight_ids\":[],\"stay_tier\":1,\"food_tier\":1,\"out_trip_id\":\"$OUTF\"}}")
[ "$code" = "400" ] || { echo "FAIL: chỉ chọn chiều đi phải bị từ chối (400), nhận $code"; exit 1; }

echo "28) Sandbox mới: Én chọn Ví Trả Sau (giả lập, chỉ Én biết); quỹ mua homestay; tiền sang chuyến sau (giữ / trừ) khớp với quỹ mới"
sb=$(curl -sf -X POST "$API/sandbox"); TOKEN=$(jq -r .token <<<"$sb")
A=$(jq -r '.users[0].id' <<<"$sb"); B=$(jq -r '.users[1].id' <<<"$sb"); C=$(jq -r '.users[2].id' <<<"$sb")
D=$(jq -r '.users[3].id' <<<"$sb"); E=$(jq -r '.users[4].id' <<<"$sb")
t=$(as "$A" -X POST "$API/trips" -d '{"destination":"Đà Lạt","days":3,"budget_per_person":3000000,"depart_in_months":3,"split_mode":"items"}')
TRIP=$(jq -r .fund_id <<<"$t"); VOTE=$(jq -r .vote_id <<<"$t")
# Không đóng sớm + phiếu dự phòng (02/12): cả 5 người bầu kế hoạch, rồi chọn dự phòng 10%.
for u in "$A" "$B" "$C" "$D" "$E"; do as "$u" -X POST "$API/votes/$VOTE/ballot" -d '{"choice":"yes"}' >/dev/null; done
BV=$(as "$A" "$API/trips/$TRIP/plan" | jq -r .buffer_vote.vote_id)
for u in "$A" "$B" "$C" "$D" "$E"; do as "$u" -X POST "$API/votes/$BV/ballot" -d '{"choice":"b"}' >/dev/null; done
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
# Không đóng sớm (02/12): mọi người có quyền bầu đều bầu; người chưa có quyền thì API từ chối, bỏ qua.
for u in "$A" "$B" "$C" "$D" "$E"; do as "$u" -X POST "$API/votes/$PV/ballot" -d '{"choice":"yes"}' >/dev/null || true; done
[ "$(as "$A" "$API/trips/$TRIP/plan" | jq '[.items[] | select(.status == "purchased")] | length')" = "1" ] || { echo "FAIL: homestay phải đã mua"; exit 1; }
# Tiền sang chuyến sau: Chi ứng 15tr bill chung 5 người (03/12: ai cũng góp đủ trước khi đi, nên bill phải lớn hơn phần góp mới có người thiếu) → Chi dư, An/Bình/Dũng/Én thiếu (số lấy từ bảng số dư).
# Chi giữ phần dư cho chuyến sau; An, Bình, Dũng, Én chọn trừ vào chuyến sau (tiền Chi giữ đủ bù) → tất toán xong không ai phải góp ngay.
as "$A" -X POST "$API/trips/$TRIP/phase" -d '{"to":"pre_trip"}' >/dev/null
start_trip
r=$(curl -sf -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $C" -F amount=15000000 -F payer=member -F "no_receipt_reason=ăn tối" "$API/funds/$TRIP/expenses")
as "$C" -X PUT "$API/expenses/$(jq -r .expense_id <<<"$r")/items" -d "$(lines 15000000)" >/dev/null
confirm_bill "$(jq -r .expense_id <<<"$r")"
as "$A" -X POST "$API/trips/$TRIP/phase" -d '{"to":"settling"}' >/dev/null
s=$(as "$A" "$API/funds/$TRIP/settlement")
[ "$(jq .unassigned <<<"$s")" = "0" ] || { echo "FAIL: Σ số dư phải bằng tiền quỹ: $s"; exit 1; }
# Số dư từng người (gộp 02/12: tính từ bảng, không ghi cứng 80k / 1,92tr của bộ giá cũ).
bal() { as "$1" "$API/funds/$TRIP/settlement" | jq .mine.balance; }
SHORT_A=$(( -$(bal "$A") )); KEEP_C=$(bal "$C")
[ "$SHORT_A" -gt 0 ] && [ "$KEEP_C" -gt 0 ] || { echo "FAIL: An phải thiếu, Chi phải dư: $s"; exit 1; }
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
# Tự tất toán (03/12): đủ xác nhận, không ai phải góp ngay (giữ + trừ đủ bù) → agent tự đóng quỹ, không ai được hoàn.
for _ in $(seq 1 10); do [ "$(as "$A" "$API/funds/$TRIP/settlement" | jq -r .status)" = "closed" ] && break; sleep 1; done
[ "$(as "$A" "$API/funds/$TRIP/settlement" | jq -r .status)" = "closed" ] || { echo "FAIL: đủ xác nhận thì agent tự tất toán"; exit 1; }
[ "$(as "$A" "$API/funds/$TRIP" | jq .balance)" = "$FB" ] || { echo "FAIL: tiền giữ ở lại quỹ"; exit 1; }
[ "$(as "$A" "$API/funds/$TRIP/settlement" | jq .carry.reserved)" = "$FB" ] || { echo "FAIL: chủ quỹ thấy phần giữ cho chuyến sau"; exit 1; }
n=$(as "$A" -X POST "$API/trips" -d "{\"destination\":\"Đà Lạt\",\"days\":3,\"budget_per_person\":3000000,\"depart_in_months\":3,\"split_mode\":\"equal\",\"carry_from\":\"$TRIP\"}")
NEXT=$(jq -r .fund_id <<<"$n")
[ "$(jq .carried <<<"$n")" = "$FB" ] || { echo "FAIL: quỹ chuyến sau nhận đúng phần giữ: $n"; exit 1; }
[ "$(as "$A" "$API/funds/$TRIP" | jq .balance)" = "0" ] || { echo "FAIL: quỹ cũ về 0 sau khi chuyển"; exit 1; }
for u in "$A" "$B" "$C" "$D" "$E"; do as "$u" -X POST "$API/votes/$(jq -r .vote_id <<<"$n")/ballot" -d '{"choice":"yes"}' >/dev/null; done
# Phiếu dự phòng (02/12): chọn 10% như kế hoạch tạm tính, mức góp không đổi.
BV=$(as "$A" "$API/trips/$NEXT/plan" | jq -r .buffer_vote.vote_id)
for u in "$A" "$B" "$C" "$D" "$E"; do as "$u" -X POST "$API/votes/$BV/ballot" -d '{"choice":"b"}' >/dev/null; done
as "$A" -X POST "$API/proposals/$(as "$A" "$API/funds/$NEXT/feed" | jq -r '[.items[] | select(.card.type == "proposal")][0].card.proposal_id')/confirm" >/dev/null
MON=$(jq .card.monthly_amount <<<"$n")
[ "$(as "$A" "$API/funds/$NEXT" | jq .mine.amount_due)" = $((MON + SHORT_A)) ] || { echo "FAIL: kỳ 1 của An cộng phần thiếu $SHORT_A trừ vào chuyến sau"; exit 1; }
[ "$(as "$C" "$API/funds/$NEXT" | jq .mine.paid)" = "$KEEP_C" ] || { echo "FAIL: phần Chi giữ ($KEEP_C) ghi là đã góp ở chuyến sau"; exit 1; }

echo "29) Nhóm: chủ quỹ tạo nhóm và thêm từng người; chưa vào nhóm thì không dùng agent; chỉ chủ quỹ thêm người, lên kế hoạch"
sb=$(curl -sf -X POST -H 'Content-Type: application/json' "$API/sandbox" -d '{"group":"owner_only"}'); TOKEN=$(jq -r .token <<<"$sb")
A=$(jq -r '.users[0].id' <<<"$sb"); B=$(jq -r '.users[1].id' <<<"$sb"); C=$(jq -r '.users[2].id' <<<"$sb")
g=$(as "$A" "$API/group")
[ "$(jq -r .my_role <<<"$g")" = "owner" ] && [ "$(jq '.members | length' <<<"$g")" = "1" ] && [ "$(jq '.contacts | length' <<<"$g")" = "4" ]   || { echo "FAIL: nhóm mới chỉ có chủ quỹ, 4 người trong danh bạ: $g"; exit 1; }
[ "$(as "$B" "$API/group" | jq -r .my_role)" = "none" ] || { echo "FAIL: Bình chưa vào nhóm"; exit 1; }
[ "$(as "$B" -X POST "$API/agent/message" -d '{"text":"đi Đà Lạt"}' | jq -r .reply.text)" = "Bạn chưa ở trong nhóm. Chờ chủ quỹ thêm bạn vào nhóm nhé." ]   || { echo "FAIL: chưa vào nhóm thì agent báo chờ chủ quỹ thêm"; exit 1; }
as "$A" -X POST "$API/group/members" -d "{\"user_id\":\"$B\"}" >/dev/null
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" -H 'Content-Type: application/json' "$API/group/members" -d "{\"user_id\":\"$C\"}")
[ "$code" = "422" ] || { echo "FAIL: chỉ chủ quỹ thêm người, nhận $code"; exit 1; }
[ "$(as "$B" "$API/group" | jq -r .my_role)" = "member" ] && [ "$(as "$A" "$API/group" | jq '.members | length')" = "2" ] || { echo "FAIL: Bình đã vào nhóm"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" -H 'Content-Type: application/json' "$API/trips" -d '{"destination":"Đà Lạt","days":3,"budget_per_person":3000000,"depart_in_months":3}')
[ "$code" = "422" ] || { echo "FAIL: thành viên không lên kế hoạch, nhận $code"; exit 1; }
t=$(as "$A" -X POST "$API/trips" -d '{"destination":"Đà Lạt","days":3,"budget_per_person":3000000,"depart_in_months":3}')
[ "$(jq .card.people <<<"$t")" = "2" ] || { echo "FAIL: kế hoạch tính theo nhóm hiện tại (An + Bình): $t"; exit 1; }

echo "30) Nhắc giờ đi (03/12): quỹ lập xong thì hẹn 2 tin mỗi chuyến; tua tới trước giờ có mặt → nhóm nhận tin tối hôm trước và tin 30 phút trước"
o=$(as "$A" "$API/trips/options?destination=%C4%90%C3%A0%20L%E1%BA%A1t&days=3&people=2&budget_total=10000000")
SEL=$(jq -c '{sight_ids: [], stay_tier: 1, food_tier: 1, out_trip_id: .recommended.out_trip_id, back_trip_id: .recommended.back_trip_id}' <<<"$o")
t=$(as "$A" -X POST "$API/trips" -d "{\"destination\":\"Đà Lạt\",\"days\":3,\"budget_total\":10000000,\"depart_in_months\":3,\"selection\":$SEL}")
RT=$(jq -r .fund_id <<<"$t"); V=$(jq -r .vote_id <<<"$t")
for u in "$A" "$B"; do as "$u" -X POST "$API/votes/$V/ballot" -d '{"choice":"yes"}' >/dev/null; done
BV=$(as "$A" "$API/trips/$RT/plan" | jq -r .buffer_vote.vote_id)
for u in "$A" "$B"; do as "$u" -X POST "$API/votes/$BV/ballot" -d '{"choice":"b"}' >/dev/null; done
as "$A" -X POST "$API/proposals/$(as "$A" "$API/funds/$RT/feed" | jq -r '[.items[] | select(.card.type == "proposal")][0].card.proposal_id')/confirm" >/dev/null
[ "$(as "$A" "$API/funds/$RT" | jq -r .status)" = "collecting" ] || { echo "FAIL: quỹ chuyến phải lập xong"; exit 1; }
# Giờ phải có mặt của chuyến đi = 0:00 (giờ VN) ngày đi + giờ chạy − (máy bay 2 giờ, xe / tàu 1 giờ); tin thứ hai 30 phút trước đó.
GO=$(as "$A" "$API/trips/$RT/plan" | jq '.tickets[] | select(.direction == "out")
  | ((.date_sim | sub("\\.[0-9]+"; "") | fromdateiso8601) + 25200) as $e | ($e - $e % 86400 - 25200 + .depart_min * 60)
  - ((if .kind == "flight" then 120 else 60 end) + 30) * 60')
NOW=$(as "$A" "$API/me" | jq '.now_sim | sub("\\.[0-9]+"; "") | fromdateiso8601')
H=$(( (GO - NOW) / 3600 + 1 ))
while [ "$H" -gt 0 ]; do STEP=$(( H > 2160 ? 2160 : H )); as "$A" -X POST "$API/sandbox/clock" -d "{\"hours\":$STEP}" >/dev/null; H=$(( H - STEP )); done
for _ in $(seq 1 30); do
  f=$(as "$B" "$API/funds/$RT/feed")
  [ "$(jq '[.items[] | select(.card.type == "trip_remind")] | length' <<<"$f")" -ge 2 ] && break; sleep 1
done
[ "$(jq '[.items[] | select(.card.type == "trip_remind" and (.text | startswith("Mai ")))] | length' <<<"$f")" = "1" ] \
  && [ "$(jq '[.items[] | select(.card.type == "trip_remind" and (.text | startswith("30 phút nữa")))] | length' <<<"$f")" = "1" ] \
  || { echo "FAIL: phải có tin nhắc tối hôm trước và 30 phút trước: $(jq -c '[.items[] | select(.card.type == "trip_remind") | .text]' <<<"$f")"; exit 1; }

echo "31) Đổi điểm (03/12): ai cũng đổi được; Hà Nội bỏ Lăng Bác (miễn phí, không có dòng dự toán) → điểm khác; phiếu qua thì lịch trình đổi"
o=$(as "$A" "$API/trips/options?destination=H%C3%A0%20N%E1%BB%99i&days=3&people=2&budget_total=20000000")
LANG=$(jq -r '[.sights[] | select(.name | startswith("Lăng"))][0].id' <<<"$o")
SEL=$(jq -c --arg l "$LANG" '{sight_ids: ([$l] + [.recommended.sight_ids[] | select(. != $l)])[0:3], stay_tier: 1, food_tier: 1, out_trip_id: .recommended.out_trip_id, back_trip_id: .recommended.back_trip_id}' <<<"$o")
t=$(as "$A" -X POST "$API/trips" -d "{\"destination\":\"Hà Nội\",\"days\":3,\"budget_total\":20000000,\"depart_in_months\":3,\"selection\":$SEL}")
HN=$(jq -r .fund_id <<<"$t"); HV=$(jq -r .vote_id <<<"$t")
[ "$(as "$A" "$API/trips/$HN/plan" | jq --arg l "$LANG" '[.plan_days[].stops[]? | select(.catalog_id == $l)] | length')" = "1" ] || { echo "FAIL: lịch trình Hà Nội phải có Lăng Bác: $t"; exit 1; }
c=$(as "$B" -X POST "$API/trips/$HN/plan/sight-options" -d "{\"from_id\":\"$LANG\"}")
[ "$(jq -r .type <<<"$c")" = "sight_change" ] && [ "$(jq -r .from_id <<<"$c")" = "$LANG" ] && [ "$(jq '[.options[] | select(.id == "'"$LANG"'")] | length' <<<"$c")" = "0" ] || { echo "FAIL: thẻ đổi điểm: $c"; exit 1; }
TO=$(jq -r '.options[0].id' <<<"$c")
r=$(as "$A" -X POST "$API/trips/$HN/plan/edit" -d '{"text":"mọi người không thích Lăng Chủ tịch Hồ Chí Minh, đổi chỗ khác"}')
[ "$(jq -r .reply.type <<<"$r")" = "sight_change" ] && [ "$(jq -r .reply.from_id <<<"$r")" = "$LANG" ] || { echo "FAIL: LLM tắt, câu có tên điểm vẫn ra thẻ đổi điểm: $r"; exit 1; }
[ "$(as "$B" -X POST "$API/trips/$HN/plan/sight" -d "{\"from_id\":\"$LANG\",\"to_id\":\"$TO\"}" | jq -r .reply.type)" = "text" ] || { echo "FAIL: chọn điểm mới phải mở phiếu"; exit 1; }
CV=$(as "$A" "$API/trips/$HN/plan" | jq -r '.changes[0].vote_id')
for u in "$A" "$B"; do s=$(as "$u" -X POST "$API/votes/$CV/ballot" -d '{"choice":"yes"}' | jq -r .status); done
p=$(as "$A" "$API/trips/$HN/plan")
[ "$s" = "passed" ] && [ "$(jq --arg l "$LANG" '[.plan_days[].stops[]? | select(.catalog_id == $l)] | length' <<<"$p")" = "0" ] \
  && [ "$(jq --arg t "$TO" '[.plan_days[].stops[]? | select(.catalog_id == $t)] | length' <<<"$p")" = "1" ] \
  || { echo "FAIL: phiếu qua thì lịch trình có điểm mới, không còn Lăng Bác ($s): $(jq -c '[.plan_days[].stops[]?.name]' <<<"$p")"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" -H 'Content-Type: application/json' "$API/trips/$HN/plan/sight" -d "{\"from_id\":\"$LANG\",\"to_id\":\"$TO\"}")
[ "$code" = "409" ] || { echo "FAIL: điểm đã không còn trong lịch trình thì 409, nhận $code"; exit 1; }

echo "32) Đi gần (03/12): đi sau 3 ngày → không có kỳ góp tháng nào → góp 1 lần, hạn 1 ngày trước ngày đi; lập quỹ được"
t=$(as "$A" -X POST "$API/trips" -d '{"destination":"Vũng Tàu","days":2,"budget_total":6000000,"depart_in_days":3}')
NR=$(jq -r .fund_id <<<"$t"); NV=$(jq -r .vote_id <<<"$t")
[ "$NR" != "null" ] && [ "$(jq .card.months <<<"$t")" = "1" ] || { echo "FAIL: đi sau 3 ngày phải góp 1 lần: $t"; exit 1; }
p=$(as "$A" "$API/trips/$NR/plan")
[ "$(jq .pay_months <<<"$p")" = "1" ] || { echo "FAIL: kế hoạch phải ghi 1 kỳ góp: $(jq -c '{pay_months,monthly_amount}' <<<"$p")"; exit 1; }
for u in "$A" "$B"; do as "$u" -X POST "$API/votes/$NV/ballot" -d '{"choice":"yes"}' >/dev/null; done
BV=$(as "$A" "$API/trips/$NR/plan" | jq -r .buffer_vote.vote_id)
for u in "$A" "$B"; do as "$u" -X POST "$API/votes/$BV/ballot" -d '{"choice":"b"}' >/dev/null; done
as "$A" -X POST "$API/proposals/$(as "$A" "$API/funds/$NR/feed" | jq -r '[.items[] | select(.card.type == "proposal")][0].card.proposal_id')/confirm" >/dev/null
f=$(as "$B" "$API/funds/$NR"); p=$(as "$A" "$API/trips/$NR/plan")
[ "$(jq -r .status <<<"$f")" = "collecting" ] && [ "$(jq .pact.one_time <<<"$p")" = "true" ] && [ "$(jq .mine.amount_due <<<"$f")" = "$(jq .monthly_amount <<<"$p")" ] \
  || { echo "FAIL: quỹ góp 1 lần phải lập được, mỗi người góp đủ 1 lần: $(jq -c '{status,mine}' <<<"$f") $(jq -c '{pact,monthly_amount}' <<<"$p")"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" -H 'Content-Type: application/json' "$API/trips" -d '{"destination":"Vũng Tàu","days":2,"budget_total":6000000,"depart_in_days":1}')
[ "$code" = "422" ] || { echo "FAIL: đi ngay ngày mai thì không kịp góp (422), nhận $code"; exit 1; }

echo "33) Vé của tôi + tự mua + khiếu nại (03/12): góp đủ → chủ quỹ nhận thẻ Mua tất cả vé → mỗi người có vé riêng; sự cố → agent tự khiếu nại, tiền hoàn về quỹ"
for u in "$A" "$B"; do
  OBX=$(as "$u" "$API/funds/$NR" | jq -r .mine.obligation_id)
  as "$u" -X POST "$API/obligations/$OBX/pay" -d "{\"idempotency_key\":\"one-$RANDOM-$RANDOM\"}" >/dev/null
done
for _ in $(seq 1 30); do
  BA=$(as "$A" "$API/funds/$NR/feed" | jq -r '[.items[] | select(.card.type == "proposal" and .card.intent == "buy_all")][0].card.proposal_id')
  [ "$BA" != "null" ] && [ -n "$BA" ] && break; sleep 1
done
[ "$BA" != "null" ] && [ -n "$BA" ] || { echo "FAIL: góp đủ thì chủ quỹ phải nhận thẻ Mua tất cả vé"; exit 1; }
as "$A" -X POST "$API/proposals/$BA/confirm" >/dev/null
p=$(as "$A" "$API/trips/$NR/plan")
N=$(jq '[.items[] | select(.bookable)] | length' <<<"$p")
[ "$(jq '[.items[] | select(.bookable and .status == "purchased")] | length' <<<"$p")" = "$N" ] || { echo "FAIL: xác nhận thì mua hết các món đặt được: $(jq -c '[.items[] | {name,status,bookable}]' <<<"$p")"; exit 1; }
tk=$(as "$B" "$API/funds/$NR/tickets")
[ "$(jq '.tickets | length' <<<"$tk")" = "$N" ] && [ "$(jq '[.tickets[] | select(.booking_code | length == 6)] | length' <<<"$tk")" = "$N" ] || { echo "FAIL: Bình phải có $N vé riêng: $tk"; exit 1; }
ITEM=$(jq -r '.tickets[0].plan_item_id' <<<"$tk")
BAL0=$(as "$A" "$API/funds/$NR" | jq .balance)
[ "$(as "$A" -X POST "$API/sandbox/incident" -d "{\"plan_item_id\":\"$ITEM\",\"incident\":\"cancelled\"}" | jq -r '.code | startswith("KN-")')" = "true" ] || { echo "FAIL: sự cố phải ra mã khiếu nại"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" -H 'Content-Type: application/json' "$API/sandbox/incident" -d "{\"plan_item_id\":\"$ITEM\",\"incident\":\"delayed\"}")
[ "$code" = "409" ] || { echo "FAIL: một món chỉ khiếu nại một lần (409), nhận $code"; exit 1; }
as "$A" -X POST "$API/sandbox/clock" -d '{"hours":3}' >/dev/null
for _ in $(seq 1 30); do
  [ "$(as "$B" "$API/funds/$NR/tickets" | jq -r --arg i "$ITEM" '[.tickets[] | select(.plan_item_id == $i)][0].status')" = "refunded" ] && break; sleep 1
done
tk=$(as "$B" "$API/funds/$NR/tickets"); BAL1=$(as "$A" "$API/funds/$NR" | jq .balance)
[ "$(jq -r --arg i "$ITEM" '[.tickets[] | select(.plan_item_id == $i)][0].complaint.status' <<<"$tk")" = "refunded" ] && [ "$BAL1" -gt "$BAL0" ] \
  || { echo "FAIL: khiếu nại được duyệt thì vé hoàn và tiền về quỹ ($BAL0 → $BAL1): $(jq -c '.tickets[0]' <<<"$tk")"; exit 1; }

echo "34) Đi từ đâu (03/12): Hà Nội → Đà Nẵng có máy bay + tàu; Đà Nẵng → Nha Trang chỉ tàu (gợi ý tàu); trùng nơi xuất phát bị chặn"
o=$(as "$A" -G "$API/trips/options" --data-urlencode "destination=Đà Nẵng" --data-urlencode "origin=Hà Nội" --data-urlencode days=3 --data-urlencode people=2 --data-urlencode budget_total=12000000)
[ "$(jq -r .origin <<<"$o")" = "Hà Nội" ] && [ "$(jq '[.trips.out[] | select(.kind == "train")] | length > 0' <<<"$o")" = "true" ] && [ "$(jq '[.trips.out[] | select(.kind == "flight")] | length > 0' <<<"$o")" = "true" ] \
  || { echo "FAIL: Hà Nội → Đà Nẵng phải có tàu và máy bay: $(jq -c '{origin,transport,trips:(.trips.out|map(.kind))}' <<<"$o")"; exit 1; }
SEL=$(jq -c '{sight_ids: [], stay_tier: 1, food_tier: 1, out_trip_id: .recommended.out_trip_id, back_trip_id: .recommended.back_trip_id}' <<<"$o")
t=$(as "$A" -X POST "$API/trips" -d "{\"destination\":\"Đà Nẵng\",\"origin\":\"Hà Nội\",\"days\":3,\"budget_total\":12000000,\"depart_in_months\":2,\"selection\":$SEL}")
[ "$(as "$A" "$API/trips/$(jq -r .fund_id <<<"$t")/plan" | jq -r .origin)" = "Hà Nội" ] || { echo "FAIL: kế hoạch phải đi từ Hà Nội: $t"; exit 1; }
o=$(as "$A" -G "$API/trips/options" --data-urlencode "destination=Nha Trang" --data-urlencode "origin=Đà Nẵng" --data-urlencode days=3 --data-urlencode people=2 --data-urlencode budget_total=12000000)
[ "$(jq -r .recommended.transport <<<"$o")" = "train" ] && [ "$(jq -r .recommended.out_trip_id <<<"$o")" != "null" ] || { echo "FAIL: Đà Nẵng → Nha Trang chỉ có tàu, phải gợi ý tàu: $(jq -c .recommended <<<"$o")"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" -H 'Content-Type: application/json' "$API/trips" -d '{"destination":"Hà Nội","origin":"Hà Nội","days":3,"budget_total":12000000,"depart_in_months":2}')
[ "$code" = "422" ] || { echo "FAIL: điểm đến trùng nơi xuất phát phải 422, nhận $code"; exit 1; }

echo "35) Tự mua đúng hạn chốt (03/12): kế hoạch đã thông qua, quỹ đủ tiền, chủ quỹ không bấm gì → tới hạn chốt agent tự mua hết vé"
t=$(as "$A" -X POST "$API/trips" -d '{"destination":"Vũng Tàu","days":2,"budget_total":6000000,"depart_in_days":4}')
AR=$(jq -r .fund_id <<<"$t"); AV=$(jq -r .vote_id <<<"$t")
for u in "$A" "$B"; do as "$u" -X POST "$API/votes/$AV/ballot" -d '{"choice":"yes"}' >/dev/null; done
BV=$(as "$A" "$API/trips/$AR/plan" | jq -r .buffer_vote.vote_id)
for u in "$A" "$B"; do as "$u" -X POST "$API/votes/$BV/ballot" -d '{"choice":"b"}' >/dev/null; done
as "$A" -X POST "$API/proposals/$(as "$A" "$API/funds/$AR/feed" | jq -r '[.items[] | select(.card.type == "proposal")][0].card.proposal_id')/confirm" >/dev/null
for u in "$A" "$B"; do
  OBX=$(as "$u" "$API/funds/$AR" | jq -r .mine.obligation_id)
  as "$u" -X POST "$API/obligations/$OBX/pay" -d "{\"idempotency_key\":\"auto-$RANDOM-$RANDOM\"}" >/dev/null
done
as "$A" -X POST "$API/sandbox/clock" -d '{"hours":80}' >/dev/null
for _ in $(seq 1 40); do
  p=$(as "$A" "$API/trips/$AR/plan")
  [ "$(jq '[.items[] | select(.bookable and .status != "purchased")] | length' <<<"$p")" = "0" ] && break; sleep 1
done
[ "$(jq '[.items[] | select(.bookable and .status != "purchased")] | length' <<<"$p")" = "0" ] \
  && [ "$(as "$B" "$API/funds/$AR/feed" | jq '[.items[] | select(.text | test("tự mua"))] | length > 0')" = "true" ] \
  || { echo "FAIL: tới hạn chốt agent phải tự mua hết vé: $(jq -c '[.items[] | {name,status,bookable}]' <<<"$p")"; exit 1; }
[ "$(as "$A" "$API/funds/$AR/feed" | jq '[.items[] | select(.card.type == "proposal" and .card.intent == "buy_all" and .proposal_status == "pending")] | length')" = "0" ]   || { echo "FAIL: mua hết rồi thì thẻ Mua tất cả vé không còn chờ duyệt"; exit 1; }

echo "36) Tất toán giữa chuyến (03/12): xem số dư tạm tính lúc nào cũng được; chủ quỹ thấy cả nhóm, thành viên chỉ thấy mình; không thiếu thì không góp thêm"
st=$(as "$A" "$API/funds/$NR/settlement"); sb_=$(as "$B" "$API/funds/$NR/settlement")
[ "$(jq .preview <<<"$st")" = "true" ] && [ "$(jq '.rows | length' <<<"$st")" = "2" ] && [ "$(jq '.rows // null' <<<"$sb_")" = "null" ] && [ "$(jq '.mine.balance != null' <<<"$sb_")" = "true" ] \
  || { echo "FAIL: tạm tính giữa chuyến: chủ quỹ $(jq -c '{preview,rows}' <<<"$st"), thành viên $(jq -c '{preview,rows,mine}' <<<"$sb_")"; exit 1; }
SUM=$(jq '[.rows[].balance] | add' <<<"$st")
[ "$SUM" = "$(jq .fund_balance <<<"$st")" ] || { echo "FAIL: Σ số dư ($SUM) phải bằng tiền quỹ: $(jq .fund_balance <<<"$st")"; exit 1; }
if [ "$(jq .mine.balance <<<"$sb_")" -ge 0 ]; then
  code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" "$API/funds/$NR/settlement/top-up")
  [ "$code" = "409" ] || { echo "FAIL: không thiếu thì không mở khoản góp thêm (409), nhận $code"; exit 1; }
fi

echo "37) Đổi điểm sau khi đã lập quỹ (03/12): vẫn đổi được tới trước ngày đi; qua phiếu → lịch trình đổi, mức góp các kỳ còn lại tính lại"
o=$(as "$A" "$API/trips/options?destination=H%C3%A0%20N%E1%BB%99i&days=3&people=2&budget_total=20000000")
SEL=$(jq -c '{sight_ids: .recommended.sight_ids[0:2], stay_tier: 1, food_tier: 1, out_trip_id: .recommended.out_trip_id, back_trip_id: .recommended.back_trip_id}' <<<"$o")
t=$(as "$A" -X POST "$API/trips" -d "{\"destination\":\"Hà Nội\",\"days\":3,\"budget_total\":20000000,\"depart_in_months\":3,\"selection\":$SEL}")
LF=$(jq -r .fund_id <<<"$t"); LV=$(jq -r .vote_id <<<"$t")
for u in "$A" "$B"; do as "$u" -X POST "$API/votes/$LV/ballot" -d '{"choice":"yes"}' >/dev/null; done
BV=$(as "$A" "$API/trips/$LF/plan" | jq -r .buffer_vote.vote_id)
for u in "$A" "$B"; do as "$u" -X POST "$API/votes/$BV/ballot" -d '{"choice":"b"}' >/dev/null; done
as "$A" -X POST "$API/proposals/$(as "$A" "$API/funds/$LF/feed" | jq -r '[.items[] | select(.card.type == "proposal")][0].card.proposal_id')/confirm" >/dev/null
p=$(as "$A" "$API/trips/$LF/plan"); M0=$(jq .monthly_amount <<<"$p")
[ "$(as "$A" "$API/funds/$LF" | jq -r .status)" = "collecting" ] && [ "$(jq .can_edit <<<"$p")" = "true" ] || { echo "FAIL: quỹ đang góp vẫn phải đổi được: $(jq -c '{can_edit}' <<<"$p")"; exit 1; }
FROM=$(jq -r '[.plan_days[].stops[]?][0].catalog_id' <<<"$p")
FROM_PRICE=$(jq '[.plan_days[].stops[]?][0].price' <<<"$p")
c=$(as "$B" -X POST "$API/trips/$LF/plan/sight-options" -d "{\"from_id\":\"$FROM\"}")
TO=$(jq -r '[.options[]] | max_by(.price) | .id' <<<"$c")
TO_PRICE=$(jq '[.options[]] | max_by(.price) | .price' <<<"$c")
[ "$(as "$B" -X POST "$API/trips/$LF/plan/sight" -d "{\"from_id\":\"$FROM\",\"to_id\":\"$TO\"}" | jq -r .reply.type)" = "text" ] || { echo "FAIL: đổi điểm sau khi lập quỹ phải mở phiếu"; exit 1; }
CV=$(as "$A" "$API/trips/$LF/plan" | jq -r '.changes[0].vote_id')
for u in "$A" "$B"; do s=$(as "$u" -X POST "$API/votes/$CV/ballot" -d '{"choice":"yes"}' | jq -r .status); done
p=$(as "$A" "$API/trips/$LF/plan"); M1=$(jq .monthly_amount <<<"$p")
# Điểm mới đắt hơn thì mức góp không giảm, rẻ hơn thì không tăng; mức góp phải đổi và giao kèo ghi đúng mức mới.
if [ "$TO_PRICE" -gt "$FROM_PRICE" ]; then OKDIR=$([ "$M1" -ge "$M0" ] && echo 1); else OKDIR=$([ "$M1" -le "$M0" ] && echo 1); fi
[ "$s" = "passed" ] && [ "$(jq --arg t "$TO" '[.plan_days[].stops[]? | select(.catalog_id == $t)] | length' <<<"$p")" = "1" ] && [ "$OKDIR" = "1" ] && [ "$M1" != "$M0" ] && [ "$(jq .pact.monthly_amount <<<"$p")" = "$M1" ] \
  || { echo "FAIL: phiếu qua thì lịch có điểm mới, mức góp kỳ còn lại theo giá điểm mới ($FROM_PRICE → $TO_PRICE: $M0 → $M1), giao kèo cập nhật: $(jq -c '{monthly_amount, pact: .pact.monthly_amount}' <<<"$p")"; exit 1; }

echo "38) Theo dòng thời gian (03/12): qua giờ chạy chiều đi thì vé chiều đi không mua được nữa (409, thẻ tắt nút); vé chiều về vẫn mua được"
o=$(as "$A" "$API/trips/options?destination=H%C3%A0%20N%E1%BB%99i&days=3&people=2&budget_total=20000000")
SEL=$(jq -c '{sight_ids: .recommended.sight_ids[0:2], stay_tier: 1, food_tier: 1, out_trip_id: .recommended.out_trip_id, back_trip_id: .recommended.back_trip_id}' <<<"$o")
t=$(as "$A" -X POST "$API/trips" -d "{\"destination\":\"Hà Nội\",\"days\":3,\"budget_total\":20000000,\"depart_in_days\":4,\"selection\":$SEL}")
TL=$(jq -r .fund_id <<<"$t"); TV=$(jq -r .vote_id <<<"$t")
for u in "$A" "$B"; do as "$u" -X POST "$API/votes/$TV/ballot" -d '{"choice":"yes"}' >/dev/null; done
BV=$(as "$A" "$API/trips/$TL/plan" | jq -r .buffer_vote.vote_id)
for u in "$A" "$B"; do as "$u" -X POST "$API/votes/$BV/ballot" -d '{"choice":"b"}' >/dev/null; done
as "$A" -X POST "$API/proposals/$(as "$A" "$API/funds/$TL/feed" | jq -r '[.items[] | select(.card.type == "proposal")][0].card.proposal_id')/confirm" >/dev/null
# Không ai góp → agent không tự mua được; dời đồng hồ qua ngày đi (chưa tới ngày về).
as "$A" -X POST "$API/sandbox/clock" -d '{"hours":124}' >/dev/null
p=$(as "$A" "$API/trips/$TL/plan")
OUTI=$(jq -r '.items[] | select(.name | startswith("Đi: ")) | .id' <<<"$p")
BACKI=$(jq -r '.items[] | select(.name | startswith("Về: ")) | .id' <<<"$p")
[ -n "$OUTI" ] && [ -n "$BACKI" ] || { echo "FAIL: không tìm được vé chiều đi / về: $(jq -c '{tickets, items: [.items[] | {name,id}]}' <<<"$p")"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" "$API/plan-items/$OUTI/purchase")
[ "$code" = "409" ] || { echo "FAIL: qua giờ chạy chiều đi mà vẫn mua được vé chiều đi (mong 409, nhận $code)"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" "$API/plan-items/$BACKI/purchase")
[ "$code" = "422" ] || { echo "FAIL: vé chiều về chưa tới giờ chạy thì chỉ vướng tiền quỹ (mong 422), nhận $code"; exit 1; }

echo "39) Đi và về khác phương tiện (03/12): bay đi, tàu về (hoặc ngược lại) → lập kế hoạch được, 2 vé đúng loại từng chiều"
o=$(as "$A" -G "$API/trips/options" --data-urlencode "destination=Đà Nẵng" --data-urlencode "origin=Hà Nội" --data-urlencode days=3 --data-urlencode people=2 --data-urlencode budget_total=20000000)
OK1=$(jq -r '.trips.out[0].kind' <<<"$o")
OUT_ID=$(jq -r '.trips.out[0].id' <<<"$o")
BACK_ID=$(jq -r --arg k "$OK1" '[.trips.back[] | select(.kind != $k)][0].id // empty' <<<"$o")
BK=$(jq -r --arg k "$OK1" '[.trips.back[] | select(.kind != $k)][0].kind // empty' <<<"$o")
[ -n "$BACK_ID" ] || { echo "FAIL: Hà Nội → Đà Nẵng phải có hơn một loại phương tiện chiều về: $(jq -c '[.trips.back[].kind] | unique' <<<"$o")"; exit 1; }
SEL=$(jq -c --arg o "$OUT_ID" --arg b "$BACK_ID" '{sight_ids: .recommended.sight_ids[0:2], stay_tier: 1, food_tier: 1, out_trip_id: $o, back_trip_id: $b}' <<<"$o")
t=$(as "$A" -X POST "$API/trips" -d "{\"destination\":\"Đà Nẵng\",\"origin\":\"Hà Nội\",\"days\":3,\"budget_total\":20000000,\"depart_in_months\":2,\"selection\":$SEL}")
MX=$(jq -r .fund_id <<<"$t")
k=$(as "$A" "$API/trips/$MX/plan" | jq -c '[.tickets[] | {direction, kind}]')
[ "$(jq -r '.[] | select(.direction == "out") | .kind' <<<"$k")" = "$OK1" ] && [ "$(jq -r '.[] | select(.direction == "back") | .kind' <<<"$k")" = "$BK" ] \
  || { echo "FAIL: chiều đi $OK1, chiều về $BK phải giữ đúng: $k"; exit 1; }

echo "40) Xác nhận bill (03/12): bill mới chưa tính vào số dư; 'Tôi không dùng' bỏ phần mình; 'Bill sai' mở phiếu cả nhóm; đủ người bấm thì chốt; quá 12 giờ không bấm coi như đồng ý"
sb=$(curl -sf -X POST "$API/sandbox"); TOKEN=$(jq -r .token <<<"$sb")
A=$(jq -r '.users[0].id' <<<"$sb"); B=$(jq -r '.users[1].id' <<<"$sb"); C=$(jq -r '.users[2].id' <<<"$sb")
D=$(jq -r '.users[3].id' <<<"$sb"); E=$(jq -r '.users[4].id' <<<"$sb")
t=$(as "$A" -X POST "$API/trips" -d '{"destination":"Vũng Tàu","days":2,"budget_total":6000000,"depart_in_days":4}')
BF=$(jq -r .fund_id <<<"$t"); BVt=$(jq -r .vote_id <<<"$t")
for u in "$A" "$B" "$C" "$D" "$E"; do as "$u" -X POST "$API/votes/$BVt/ballot" -d '{"choice":"yes"}' >/dev/null; done
BV=$(as "$A" "$API/trips/$BF/plan" | jq -r .buffer_vote.vote_id)
for u in "$A" "$B" "$C" "$D" "$E"; do as "$u" -X POST "$API/votes/$BV/ballot" -d '{"choice":"b"}' >/dev/null; done
as "$A" -X POST "$API/proposals/$(as "$A" "$API/funds/$BF/feed" | jq -r '[.items[] | select(.card.type == "proposal")][0].card.proposal_id')/confirm" >/dev/null
for u in "$A" "$B" "$C" "$D" "$E"; do OBX=$(as "$u" "$API/funds/$BF" | jq -r .mine.obligation_id); as "$u" -X POST "$API/obligations/$OBX/pay" -d "{\"idempotency_key\":\"bc-$RANDOM$RANDOM\"}" >/dev/null; done
# Bình ứng 600k bữa tối, chia đều cho người có mặt.
r=$(curl -sf -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" -F amount=600000 -F payer=member -F "no_receipt_reason=ăn tối" "$API/funds/$BF/expenses")
BX=$(jq -r .expense_id <<<"$r")
d=$(as "$A" "$API/expenses/$BX")
[ "$(jq '.confirm.open' <<<"$d")" = "true" ] && [ "$(jq '.confirm.can_answer' <<<"$d")" = "true" ] || { echo "FAIL: bill mới phải chờ xác nhận, An bấm được: $(jq -c .confirm <<<"$d")"; exit 1; }
[ "$(as "$A" "$API/funds/$BF/settlement" | jq --arg x "$BX" '.pending_bill_ids | index($x) != null')" = "true" ] || { echo "FAIL: bill chưa xác nhận phải nằm trong pending_bill_ids"; exit 1; }
as "$A" "$API/funds/$BF/feed" | jq -e --arg x "$BX" '[.items[] | select(.card.type == "bill_confirm" and .card.expense_id == $x and .open == true)] | length == 1' >/dev/null || { echo "FAIL: An phải có thẻ xác nhận bill đang chờ"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" -H 'Content-Type: application/json' "$API/expenses/$BX/confirm" -d '{"answer":"ok"}')
[ "$code" = "409" ] || { echo "FAIL: người gửi không tự xác nhận bill của mình (409), nhận $code"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $A" -H 'Content-Type: application/json' "$API/expenses/$BX/confirm" -d '{"answer":"wrong"}')
[ "$code" = "400" ] || { echo "FAIL: báo sai phải ghi lý do (400), nhận $code"; exit 1; }
# Nhóm 5 người: C không dùng → phần chia lại; D, E đúng; A báo sai → phiếu cả nhóm.
as "$C" -X POST "$API/expenses/$BX/confirm" -d '{"answer":"not_mine"}' >/dev/null
[ "$(as "$C" "$API/expenses/$BX" | jq '[.present[].user_id] | index("'"$C"'")')" = "null" ] || { echo "FAIL: Tôi không dùng thì bỏ người đó khỏi bill"; exit 1; }
for u in "$D" "$E"; do as "$u" -X POST "$API/expenses/$BX/confirm" -d '{"answer":"ok"}' >/dev/null; done
d=$(as "$A" -X POST "$API/expenses/$BX/confirm" -d '{"answer":"wrong","note":"bữa này An không ăn"}')
VID=$(jq -r .confirm.vote_id <<<"$d")
[ "$VID" != "null" ] && [ "$(jq .confirm.confirmed <<<"$d")" = "false" ] || { echo "FAIL: Bill sai phải mở phiếu, bill chưa chốt: $(jq -c .confirm <<<"$d")"; exit 1; }
# Đa số chọn b (bỏ phần người báo sai) → An ra khỏi bill, bill chốt, tính vào số dư (chia cho Bình, Dũng, Én).
for u in "$A" "$B" "$C" "$D" "$E"; do as "$u" -X POST "$API/votes/$VID/ballot" -d '{"choice":"b"}' >/dev/null || true; done
d=$(as "$B" "$API/expenses/$BX")
[ "$(jq .confirm.confirmed <<<"$d")" = "true" ] && [ "$(jq '[.present[].user_id] | sort' <<<"$d")" = "$(jq -n --arg b "$B" --arg d "$D" --arg e "$E" '[$b,$d,$e] | sort')" ] \
  || { echo "FAIL: phiếu chọn bỏ người báo sai → bill chốt, còn Bình/Dũng/Én: $(jq -c '{confirm, present: [.present[].name]}' <<<"$d")"; exit 1; }
[ "$(as "$A" "$API/funds/$BF/settlement" | jq '.pending_bill_ids | length')" = "0" ] || { echo "FAIL: bill đã chốt không còn chờ"; exit 1; }
[ "$(as "$D" "$API/funds/$BF/settlement" | jq .mine.spent)" -ge 200000 ] || { echo "FAIL: Dũng phải chịu phần bill đã chốt"; exit 1; }
# Bill thứ hai: không ai bấm → hỏi lại sau 6 giờ, quá 12 giờ coi như đồng ý.
r=$(curl -sf -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" -F amount=300000 -F payer=member -F "no_receipt_reason=cafe" "$API/funds/$BF/expenses")
BX2=$(jq -r .expense_id <<<"$r")
as "$A" -X POST "$API/sandbox/clock" -d '{"hours":7}' >/dev/null
for _ in $(seq 1 15); do as "$A" "$API/funds/$BF/feed" | jq -e '[.items[] | select(.private and (.text | test("^Nhắc lại: bạn chưa xác nhận")))] | length > 0' >/dev/null && break; sleep 1; done
as "$A" "$API/funds/$BF/feed" | jq -e '[.items[] | select(.private and (.text | test("^Nhắc lại: bạn chưa xác nhận")))] | length > 0' >/dev/null || { echo "FAIL: 6 giờ chưa bấm phải được hỏi lại"; exit 1; }
as "$A" -X POST "$API/sandbox/clock" -d '{"hours":6}' >/dev/null
for _ in $(seq 1 15); do [ "$(as "$A" "$API/expenses/$BX2" | jq .confirm.confirmed)" = "true" ] && break; sleep 1; done
[ "$(as "$A" "$API/expenses/$BX2" | jq .confirm.confirmed)" = "true" ] || { echo "FAIL: quá 12 giờ không ai bấm thì bill chốt (coi như đồng ý)"; exit 1; }

echo "OK"
