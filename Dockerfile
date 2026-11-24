# Build api + worker một lần, xuất hai image: `--target api` và `--target worker`.
FROM rust:1-bookworm AS chef
RUN cargo install cargo-chef --locked
WORKDIR /app

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json
# Lớp cache dependency: chỉ build lại khi Cargo.toml/Cargo.lock đổi.
RUN cargo chef cook --release --recipe-path recipe.json
COPY . .
RUN cargo build --release --bin api --bin worker

# TODO(28/11): thêm binary Typst vào image api khi làm PDF hồ sơ.
FROM gcr.io/distroless/cc-debian12:nonroot AS api
COPY --from=builder /app/target/release/api /usr/local/bin/api
ENV PORT=8080
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/api"]

FROM gcr.io/distroless/cc-debian12:nonroot AS worker
COPY --from=builder /app/target/release/worker /usr/local/bin/worker
ENTRYPOINT ["/usr/local/bin/worker"]
