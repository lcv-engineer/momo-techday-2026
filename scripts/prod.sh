#!/usr/bin/env bash
# Deploy prod (TS §13): chạy trên EC2, trong thư mục repo. Lấy code mới nhất, đọc bí mật từ Secrets Manager
# (quyền qua instance profile), build và chạy api, worker, web; mở ra ngoài bằng Cloudflare Quick Tunnel.
# Postgres là RDS nên không chạy service db. Cách dựng hạ tầng một lần: README, mục "Deploy prod".
# Dừng (DATABASE_URL chỉ để compose đọc được file, không dùng): DATABASE_URL=x docker compose -p thuquy-prod -f docker-compose.yml -f docker-compose.prod.yml --profile staging down
set -euo pipefail
cd "$(dirname "$0")/.."
export AWS_REGION="${AWS_REGION:-ap-southeast-2}"
P="docker compose -p thuquy-prod -f docker-compose.yml -f docker-compose.prod.yml --profile staging"

[ -f .env ] || { echo "thiếu .env (chỉ để giá trị không bí mật, xem README mục Deploy prod)" >&2; exit 1; }
secret=$(aws secretsmanager get-secret-value --secret-id "${SECRET_ID:-thuquy/prod}" --query SecretString --output text)
DATABASE_URL=$(jq -er .DATABASE_URL <<<"$secret")
ANTHROPIC_API_KEY=$(jq -r '.ANTHROPIC_API_KEY // ""' <<<"$secret")
export DATABASE_URL ANTHROPIC_API_KEY

tunnel_url() { # đợi cloudflared in ra địa chỉ trycloudflare.com (giống scripts/staging.sh)
  for _ in $(seq 1 60); do
    url=$($P logs "$1" 2>/dev/null | grep -o 'https://[a-z0-9-]*\.trycloudflare\.com' | tail -1 || true)
    [ -n "$url" ] && { echo "$url"; return; }
    sleep 1
  done
  echo "không lấy được địa chỉ tunnel của $1" >&2; exit 1
}

git pull --ff-only
# Không có buildx thì compose build bằng builder cũ (chậm, không chia sẻ stage builder giữa api và worker).
docker buildx version >/dev/null 2>&1 || {
  sudo -n apt-get update -qq && sudo -n env DEBIAN_FRONTEND=noninteractive apt-get install -y -qq docker-buildx
} >&2
$P up -d --build --no-deps api worker tunnel-api
API_URL=$(tunnel_url tunnel-api)
echo "api: $API_URL"
NEXT_PUBLIC_API_URL="$API_URL" $P up -d --build --no-deps web tunnel-web
echo "web: $(tunnel_url tunnel-web)"
