#!/usr/bin/env bash
# Kịch bản E2E tối thiểu: tạo sandbox → chuyển 20 triệu thay vì 2 triệu → phải có cảnh báo
# → chuyển nhầm sang ví B → B bấm Hoàn tiền → số dư A khôi phục; /accept kèm body phải bị 422.
# Dùng cho CI và làm nền cho canary (tech spec §6).
set -euo pipefail
API="${1:-http://localhost:8080}"
need() { command -v "$1" >/dev/null || { echo "thiếu $1"; exit 1; }; }
need curl; need jq

sb=$(curl -sf -X POST "$API/sandbox")
TOKEN=$(jq -r .token <<<"$sb")
A=$(jq -r '.users[] | select(.role=="sender") | .id' <<<"$sb")
B=$(jq -r '.users[] | select(.role=="receiver") | .id' <<<"$sb")
B_NUM=$(jq -r '.users[] | select(.role=="receiver") | .account_number' <<<"$sb")
as() { local who=$1; shift; curl -sf -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $who" -H 'Content-Type: application/json' "$@"; }

echo "1) Hộ Vệ: gõ 20.000.000 cho Mẹ"
pc=$(as "$A" -X POST "$API/transfers/precheck" -d '{"to_account_number":"0912345678","amount":20000000,"memo":"tiền chợ"}')
jq -e '.alert == true and .suggested_amount == 2000000' <<<"$pc" >/dev/null || { echo "FAIL: không có cảnh báo: $pc"; exit 1; }
echo "   $(jq -r .message <<<"$pc")"

echo "2) Chuyển nhầm 1.000.000 sang ví B rồi đòi lại"
before=$(as "$A" "$API/me" | jq .balance)
tx=$(as "$A" -X POST "$API/transfers" -d "{\"to_account_number\":\"$B_NUM\",\"amount\":1000000,\"idempotency_key\":\"smoke-$RANDOM-$RANDOM\"}" | jq -r .transaction_id)
case_id=$(as "$A" -X POST "$API/refund-cases" -d "{\"original_tx_id\":\"$tx\",\"reason\":\"gõ nhầm số\"}" | jq -r .case_id)

code=$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $TOKEN" -H "X-Acting-User: $B" \
  -H 'Content-Type: application/json' -X POST "$API/refund-cases/$case_id/accept" -d '{"amount":1,"to_account_number":"0977777777"}')
[ "$code" = "422" ] || { echo "FAIL: /accept kèm body phải trả 422, nhận $code"; exit 1; }

as "$B" -X POST "$API/refund-cases/$case_id/accept" >/dev/null
after=$(as "$A" "$API/me" | jq .balance)
[ "$before" = "$after" ] || { echo "FAIL: số dư A $before → $after"; exit 1; }
as "$A" "$API/refund-cases/$case_id" | jq -e '.state == "REFUNDED" and .chain_intact == true' >/dev/null \
  || { echo "FAIL: trạng thái vụ việc"; exit 1; }

echo "3) Tua đồng hồ không lỗi"
as "$A" -X POST "$API/sandbox/clock" -d '{"hours":24}' >/dev/null

echo "OK"
