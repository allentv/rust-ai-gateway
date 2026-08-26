# syntax=docker/dockerfile:1

# ---------- Build stage ----------
FROM rust:1.96-slim AS builder

WORKDIR /build

# Cache dependencies first
COPY Cargo.toml Cargo.lock* ./
COPY crates crates
COPY config config

RUN cargo build --release --workspace --locked || cargo build --release --workspace

# ---------- Runtime stage ----------
FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /build/target/release/gateway-api /usr/local/bin/gateway-api
COPY config/default.yaml /app/config/default.yaml

EXPOSE 8080

ENV RUST_LOG=info

ENTRYPOINT ["gateway-api", "--config", "/app/config/default.yaml"]