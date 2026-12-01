#!/usr/bin/env bash
# Build Lambda đọc bill (TS §13) thành target/lambda/receipt.zip cho runtime provided.al2023, x86_64.
# Build trong container Amazon Linux 2023 để glibc khớp với runtime Lambda. Cần Docker; lần đầu khoảng 10 phút.
# Dựng hoặc cập nhật hàm trên AWS: scripts/aws-bill.sh (chạy trong CloudShell), README mục "Bill: S3 + Lambda".
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target/lambda
MSYS_NO_PATHCONV=1 docker run --rm --platform linux/amd64 \
  -v "$PWD:/src" -v thuquy-lambda-target:/build -v thuquy-lambda-cargo:/root/.cargo \
  -v thuquy-lambda-rustup:/root/.rustup \
  -w /src public.ecr.aws/amazonlinux/amazonlinux:2023 bash -euo pipefail -c '
    dnf install -y -q gcc gcc-c++ make cmake zip >/dev/null
    [ -x /root/.cargo/bin/cargo ] || curl -sSf https://sh.rustup.rs | sh -s -- -y -q --profile minimal
    . /root/.cargo/env
    # Toolchain nằm ở /root/.rustup (volume riêng); trước đây chỉ giữ /root/.cargo nên có cargo mà không có toolchain.
    cargo --version >/dev/null 2>&1 || { rustup toolchain install stable --profile minimal && rustup default stable; } >/dev/null 2>&1
    CARGO_TARGET_DIR=/build cargo build --release -p receipt-lambda
    cp /build/release/receipt-lambda /tmp/bootstrap
    cd /tmp && rm -f /src/target/lambda/receipt.zip && zip -q -j /src/target/lambda/receipt.zip bootstrap'
ls -l target/lambda/receipt.zip
