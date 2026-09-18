# Mock provider Dockerfile — for benchmark stack
FROM rust:1.96.0-bookworm AS builder

WORKDIR /app

# Copy all workspace manifests for dependency caching
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/

# Build the mock provider
RUN cargo build --release --bin mock-provider

FROM debian:bookworm-slim AS runtime
RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates curl && \
    rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /app/target/release/mock-provider /app/mock-provider
EXPOSE 8081
ENTRYPOINT ["/app/mock-provider"]
