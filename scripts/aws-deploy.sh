#!/usr/bin/env bash
# CI/CD một lần, chạy trong AWS CloudShell: cho GitHub Actions (chỉ nhánh main của repo này, qua OIDC, không access key)
# gửi lệnh SSM chạy scripts/prod.sh trên EC2 thuquy-prod. In ra hai lệnh `gh variable set` để chạy ở máy mình.
set -euo pipefail
export AWS_REGION="${AWS_REGION:-ap-southeast-2}"
REPO=lcv-engineer/momo-techday-2026
# Repo bật "immutable subject" cho OIDC: sub có dạng repo:<owner>@<owner_id>/<repo>@<repo_id>:ref:...
# (xem: gh api repos/$REPO/actions/oidc/customization/sub). Chấp nhận cả dạng cũ lẫn dạng này, chỉ nhánh main.
REPO_IMMUTABLE=lcv-engineer@317939469/momo-techday-2026@1465511421
ROLE=thuquy-github-deploy
ACCOUNT=$(aws sts get-caller-identity --query Account --output text)
OIDC="arn:aws:iam::$ACCOUNT:oidc-provider/token.actions.githubusercontent.com"

# 1. OIDC provider của GitHub (mỗi account một cái; đã có thì giữ).
aws iam get-open-id-connect-provider --open-id-connect-provider-arn "$OIDC" >/dev/null 2>&1 ||
  aws iam create-open-id-connect-provider --url https://token.actions.githubusercontent.com \
    --client-id-list sts.amazonaws.com --thumbprint-list 6938fd4d98bab03faadb97b34396831e3780aea1 >/dev/null

# 2. EC2 đích.
INSTANCE=$(aws ec2 describe-instances --filters Name=tag:Name,Values=thuquy-prod Name=instance-state-name,Values=running \
  --query 'Reservations[0].Instances[0].InstanceId' --output text)
[ "$INSTANCE" != None ] || { echo "không thấy EC2 thuquy-prod đang chạy" >&2; exit 1; }

# 3. Role chỉ workflow chạy trên refs/heads/main của repo này assume được.
TRUST="{\"Version\":\"2012-10-17\",\"Statement\":[{\"Effect\":\"Allow\",\"Principal\":{\"Federated\":\"$OIDC\"},
  \"Action\":\"sts:AssumeRoleWithWebIdentity\",\"Condition\":{\"StringEquals\":{
  \"token.actions.githubusercontent.com:aud\":\"sts.amazonaws.com\",
  \"token.actions.githubusercontent.com:sub\":[\"repo:$REPO:ref:refs/heads/main\",
    \"repo:$REPO_IMMUTABLE:ref:refs/heads/main\"]}}}]}"
if aws iam get-role --role-name "$ROLE" >/dev/null 2>&1; then
  aws iam update-assume-role-policy --role-name "$ROLE" --policy-document "$TRUST"
else
  aws iam create-role --role-name "$ROLE" --assume-role-policy-document "$TRUST" >/dev/null
fi

# 4. Quyền: chỉ chạy AWS-RunShellScript trên đúng máy này và đọc kết quả lệnh.
aws iam put-role-policy --role-name "$ROLE" --policy-name deploy --policy-document "{\"Version\":\"2012-10-17\",\"Statement\":[
  {\"Effect\":\"Allow\",\"Action\":\"ssm:SendCommand\",\"Resource\":[
    \"arn:aws:ec2:$AWS_REGION:$ACCOUNT:instance/$INSTANCE\",\"arn:aws:ssm:$AWS_REGION::document/AWS-RunShellScript\"]},
  {\"Effect\":\"Allow\",\"Action\":\"ssm:GetCommandInvocation\",\"Resource\":\"*\"}]}"

echo "Chạy ở máy mình (repo $REPO):"
echo "gh variable set AWS_DEPLOY_ROLE --repo $REPO --body arn:aws:iam::$ACCOUNT:role/$ROLE"
echo "gh variable set EC2_INSTANCE_ID --repo $REPO --body $INSTANCE"
