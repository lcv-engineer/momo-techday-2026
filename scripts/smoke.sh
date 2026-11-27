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

echo "OK"
