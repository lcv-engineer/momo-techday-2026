#!/usr/bin/env bash
# Dựng phần đọc bill trên AWS (TS §13), chạy trong AWS CloudShell: bash aws-bill.sh receipt.zip
# Tạo (hoặc cập nhật) bucket S3 riêng tư, role + hàm Lambda, và thêm quyền cho role EC2 `thuquy-ec2`.
# Chạy lại được: bước nào đã có thì bỏ qua, mã Lambda luôn được cập nhật. Không in bí mật nào.
set -euo pipefail
ZIP="${1:?cách dùng: bash aws-bill.sh receipt.zip (build bằng scripts/lambda.sh)}"
export AWS_REGION="${AWS_REGION:-ap-southeast-2}"
ACCOUNT=$(aws sts get-caller-identity --query Account --output text)
BUCKET="thuquy-receipts-$ACCOUNT"
TABLE=thuquy-rate-limit
FN=thuquy-receipt
ROLE=thuquy-receipt-lambda
SECRET_ARN="arn:aws:secretsmanager:$AWS_REGION:$ACCOUNT:secret:thuquy/prod-??????"

# 1. Bucket riêng tư, chặn mọi truy cập công khai. Ảnh nằm ở receipts/<receipt_id>.
if ! aws s3api head-bucket --bucket "$BUCKET" 2>/dev/null; then
  aws s3api create-bucket --bucket "$BUCKET" --create-bucket-configuration LocationConstraint="$AWS_REGION" >/dev/null
fi
aws s3api put-public-access-block --bucket "$BUCKET" --public-access-block-configuration \
  BlockPublicAcls=true,IgnorePublicAcls=true,BlockPublicPolicy=true,RestrictPublicBuckets=true

# 2. Role của Lambda: ghi log, đọc ảnh, ghi kết quả vào DynamoDB, đọc ANTHROPIC_API_KEY từ secret thuquy/prod.
if ! aws iam get-role --role-name "$ROLE" >/dev/null 2>&1; then
  aws iam create-role --role-name "$ROLE" --assume-role-policy-document \
    '{"Version":"2012-10-17","Statement":[{"Effect":"Allow","Principal":{"Service":"lambda.amazonaws.com"},"Action":"sts:AssumeRole"}]}' >/dev/null
  aws iam attach-role-policy --role-name "$ROLE" \
    --policy-arn arn:aws:iam::aws:policy/service-role/AWSLambdaBasicExecutionRole
  sleep 15   # role mới cần vài giây mới gắn vào Lambda được
fi
aws iam put-role-policy --role-name "$ROLE" --policy-name app --policy-document "{\"Version\":\"2012-10-17\",\"Statement\":[
  {\"Effect\":\"Allow\",\"Action\":\"s3:GetObject\",\"Resource\":\"arn:aws:s3:::$BUCKET/receipts/*\"},
  {\"Effect\":\"Allow\",\"Action\":\"dynamodb:PutItem\",\"Resource\":\"arn:aws:dynamodb:$AWS_REGION:$ACCOUNT:table/$TABLE\"},
  {\"Effect\":\"Allow\",\"Action\":\"secretsmanager:GetSecretValue\",\"Resource\":\"$SECRET_ARN\"}]}"

# 3. Hàm Lambda (Rust, provided.al2023, x86_64). Không thử lại khi lỗi: hàm tự ghi kết quả dự phòng, thử lại chỉ tốn thêm tiền Claude.
ENV="Variables={RECEIPTS_BUCKET=$BUCKET,TABLE=$TABLE,SECRET_ID=thuquy/prod,LLM_MODEL=claude-haiku-5-5}"
if aws lambda get-function --function-name "$FN" >/dev/null 2>&1; then
  aws lambda update-function-code --function-name "$FN" --zip-file "fileb://$ZIP" >/dev/null
  aws lambda wait function-updated --function-name "$FN"
  aws lambda update-function-configuration --function-name "$FN" --environment "$ENV" >/dev/null
else
  aws lambda create-function --function-name "$FN" --runtime provided.al2023 --architectures x86_64 \
    --handler bootstrap --zip-file "fileb://$ZIP" --timeout 30 --memory-size 256 \
    --role "arn:aws:iam::$ACCOUNT:role/$ROLE" --environment "$ENV" >/dev/null
fi
aws lambda wait function-active-v2 --function-name "$FN"
aws lambda put-function-event-invoke-config --function-name "$FN" \
  --maximum-retry-attempts 0 --maximum-event-age-in-seconds 300 >/dev/null

# 4. Role EC2: api ghi/đọc ảnh và gọi Lambda; worker đọc kết quả (dynamodb:GetItem đã có trong policy `app`).
aws iam put-role-policy --role-name thuquy-ec2 --policy-name bill --policy-document "{\"Version\":\"2012-10-17\",\"Statement\":[
  {\"Effect\":\"Allow\",\"Action\":[\"s3:PutObject\",\"s3:GetObject\"],\"Resource\":\"arn:aws:s3:::$BUCKET/receipts/*\"},
  {\"Effect\":\"Allow\",\"Action\":\"lambda:InvokeFunction\",\"Resource\":\"arn:aws:lambda:$AWS_REGION:$ACCOUNT:function:$FN\"}]}"

echo "Xong. Thêm vào .env trên EC2 rồi chạy lại scripts/prod.sh:"
echo "RECEIPTS_BUCKET=$BUCKET"
echo "RECEIPT_LAMBDA=$FN"
