FROM rust:1.82-slim AS builder

WORKDIR /app
COPY crates/mock-provider/ crates/mock-provider/
RUN cargo build --release --manifest-path crates/mock-provider/Cargo.toml

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y curl && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/mock-provider /usr/local/bin/mock-provider

EXPOSE 8081
ENTRYPOINT ["mock-provider"]
