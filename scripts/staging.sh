#!/usr/bin/env bash
# Staging (TS §13): chạy cả hệ thống bằng Docker Compose rồi mở ra internet bằng Cloudflare Quick Tunnel,
# để điện thoại thật mở được /pay. Không cần tài khoản Cloudflare; địa chỉ đổi mỗi lần chạy.
# Dừng: docker compose -p thuquy-staging --profile staging down
set -euo pipefail
P="docker compose -p thuquy-staging --profile staging"

tunnel_url() { # đợi cloudflared in ra địa chỉ trycloudflare.com
  for _ in $(seq 1 60); do
    url=$($P logs "$1" 2>/dev/null | grep -o 'https://[a-z0-9-]*\.trycloudflare\.com' | tail -1 || true)
    [ -n "$url" ] && { echo "$url"; return; }
    sleep 1
  done
  echo "không lấy được địa chỉ tunnel của $1" >&2; exit 1
}

$P up -d --build db api worker tunnel-api
API_URL=$(tunnel_url tunnel-api)
echo "api: $API_URL"
NEXT_PUBLIC_API_URL="$API_URL" $P up -d --build web tunnel-web
echo "web: $(tunnel_url tunnel-web)"
