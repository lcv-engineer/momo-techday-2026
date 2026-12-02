# Thủ quỹ AI

Bài dự thi MoMo Tech Contest 2026. Agent lo trọn phần việc của người thủ quỹ trên tính năng Quỹ: đòi tiền, giữ giao kèo, chi minh bạch, chốt sổ công bằng. Đây là ví mô phỏng với dữ liệu tổng hợp, không kết nối hệ thống thật của MoMo hay ngân hàng nào.

- Ý tưởng: [idea-thu-quy-ai.md](idea-thu-quy-ai.md)
- Business: [business-logic-thu-quy-ai.md](business-logic-thu-quy-ai.md)
- Tech spec (bản nháp): [tech-spec-thu-quy-ai.md](tech-spec-thu-quy-ai.md)
- Sơ đồ kiến trúc, triển khai AWS và tech stack: [design-thu-quy-ai.md §A9](design-thu-quy-ai.md#a9-sơ-đồ-hệ-thống-tech-stack-và-giao-tiếp)
- Hệ thống AI agent (6 vai, Orchestrator, Guard): [ai-agents-thu-quy-ai.md](ai-agents-thu-quy-ai.md)
- Thể lệ cuộc thi: [momo-techday-2026-research.md](momo-techday-2026-research.md)

## Cấu trúc

```
momo-techday-2026/
├── README.md
├── Cargo.toml                   Rust workspace: 6 crate, dependency dùng chung
├── rustfmt.toml                 định dạng code (max_width 120)
├── docker-compose.yml           chạy local: db (Postgres 16), api, worker, web
├── Dockerfile                   image distroless cho api và worker
├── .env.example                 biến môi trường mẫu (LLM, AWS, Cloudflare); .env không commit
├── .github/workflows/ci.yml     CI: fmt, test, clippy, smoke test với Postgres
├── CLAUDE.md, .claude/          quy tắc và cấu hình cho Claude Code
│
├── crates/                                                              ┐
│   ├── domain/                  lõi nghiệp vụ, hàm thuần, không IO:     │
│   │                            tiền, sổ cái, nghĩa vụ góp, dự toán,    │
│   │                            khớp mã, biểu quyết, xác nhận, tất toán,│
│   │                            chia bill (bill.rs)                     │
│   ├── ai/                      AI gateway, AI không có quyền ghi       │ Backend
│   │   ├── src/client.rs        LlmClient: Claude API / Bedrock /       │ (Rust)
│   │   │                        Disabled (LLM_PROVIDER=none: câu mẫu)   │
│   │   ├── src/structured.rs    structured output: schema từ struct,    │
│   │   │                        timeout, lỗi/sai khuôn → câu mẫu        │
│   │   ├── src/router.rs        agent Router (intent.route)             │
│   │   ├── src/planner.rs       agent Planner (trip.plan), chỉ chọn mục │
│   │   ├── src/receipt.rs       agent Bill: đọc ảnh bill (receipt.extract)│
│   │   ├── src/bill.rs          agent Bill: ngoại lệ chia bill          │
│   │   │                        (bill.exception), chỉ đề xuất mã        │
│   │   ├── 3 agent (chưa code)  Treasurer, Messenger, Reporter          │
│   │   ├── Guard                domain::guard (số tiền phải có trong    │
│   │   │                        câu); điều phối nằm ở api/routes/agent  │
│   │   └── tests/fixtures/      bộ thử từng agent, chạy tay (chưa có)   │
│   ├── store/                   truy cập Postgres dùng chung            │
│   │   └── src/                 ledger, periods, votes, messages, jobs, │
│   │                            schedule (lịch giờ VN), llm, bills      │
│   ├── api/                     HTTP API (Axum)                         │
│   │   ├── src/routes/          mỗi nhóm route một file: trips, funds,  │
│   │   │                        payments, votes, agent, pay, proposals, │
│   │   │                        expenses (bill)                         │
│   │   ├── src/receipts.rs      ảnh bill: S3 + gọi Lambda, hoặc Postgres│
│   │   └── src/rate_limit.rs    đếm tần suất bằng DynamoDB (/pay, AI)   │
│   ├── worker/                  việc theo lịch (SKIP LOCKED)            │
│   │   └── src/jobs/            mỗi loại việc một file: remind, cash,   │
│   │                            period, bill; mod.rs chọn theo kind     │
│   └── receipt-lambda/          Lambda đọc bill: S3 → Claude → DynamoDB ┘
├── migrations/                  schema Postgres (sqlx), chạy khi api khởi động
│
├── web/                                                                 ┐
│   ├── src/app/                 Next.js App Router: màn demo            │ Frontend
│   ├── src/components/          khung điện thoại thành viên             │
│   ├── src/lib/api.ts           client gọi API, kiểu dữ liệu            │
│   └── src/lib/useAction.tsx    nút gọi API dùng chung                  ┘
│
├── scripts/smoke.sh             kịch bản E2E gọi API, dùng cho CI
├── scripts/staging.sh           staging: Compose + Cloudflare Quick Tunnel
├── scripts/prod.sh              deploy prod trên EC2
├── scripts/lambda.sh            build Lambda đọc bill → target/lambda/receipt.zip
├── scripts/aws-bill.sh          dựng S3 + Lambda + quyền IAM (chạy trong CloudShell)
│
├── idea-thu-quy-ai.md           ý tưởng: vấn đề, giải pháp              ┐
├── business-logic-thu-quy-ai.md luật nghiệp vụ (BL)                     │
├── tech-spec-thu-quy-ai.md      tech spec (TS): dữ liệu, API, lịch làm  │ Tài liệu
├── design-thu-quy-ai.md         kiến trúc, triển khai AWS + Cloudflare  │
├── ai-agents-thu-quy-ai.md      hệ thống 6 agent, Orchestrator, Guard   │
└── momo-techday-2026-research.md thể lệ cuộc thi                        ┘
```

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
cargo test --workspace
bash scripts/smoke.sh http://localhost:8080
cd web && npm run lint && npm run build
```

## Dữ liệu (khai báo theo thể lệ)

- Mọi người dùng, giao dịch và tin nhắn đều là **dữ liệu tổng hợp**. Seed nằm trong `crates/api/src/routes/sandbox.rs`.
- Không dùng dữ liệu cá nhân thật. Tên người là tên tiếng Việt phổ biến được ghép ngẫu nhiên.

## Công nghệ, thư viện mã nguồn mở, công cụ AI

| Loại | Dùng |
|---|---|
| Backend | Rust, Axum, Tokio, SQLx, serde, schemars, reqwest, aws-sdk-bedrockruntime |
| Frontend | Next.js, React, Tailwind CSS (khởi tạo bằng `create-next-app`) |
| Hạ tầng | PostgreSQL, Docker, GitHub Actions, AWS `ap-southeast-2` (EC2, RDS, DynamoDB, S3, Lambda), Cloudflare (Tunnel, Turnstile, Workers, Access) |
| Mô hình AI trong sản phẩm | Claude (`claude-haiku-5-5`) qua Claude API (code còn hỗ trợ Amazon Bedrock) |
| Công cụ AI dùng khi phát triển | Claude Code (hỗ trợ viết code và tài liệu) |

Tài sản có sẵn trước cuộc thi: không có. Toàn bộ mã nguồn được viết trong thời gian thi.
