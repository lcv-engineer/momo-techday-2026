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

echo "OK"
