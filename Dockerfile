# Stage 0: Embedded UI — rust-embed embeds dist/ at compile time, and dist/
# is gitignored, so release binaries and images must build it themselves.
FROM node:24-bookworm-slim AS ui
WORKDIR /ui
RUN npm install -g pnpm@12
COPY crates/gateway-api/src/ui/package.json \
     crates/gateway-api/src/ui/pnpm-lock.yaml \
     crates/gateway-api/src/ui/pnpm-workspace.yaml \
     crates/gateway-api/src/ui/.npmrc ./
RUN pnpm install --frozen-lockfile
COPY crates/gateway-api/src/ui/ ./
RUN pnpm build

# Stage 1: Build
FROM rust:1.98-bookworm AS builder

WORKDIR /app

# Cache dependencies: copy manifests first, create dummy sources, build deps
COPY Cargo.toml Cargo.lock ./
COPY crates/gateway-core/Cargo.toml crates/gateway-core/Cargo.toml
COPY crates/gateway-api/Cargo.toml crates/gateway-api/Cargo.toml
COPY crates/gateway-cli/Cargo.toml crates/gateway-cli/Cargo.toml
COPY crates/gateway-config/Cargo.toml crates/gateway-config/Cargo.toml
COPY crates/gateway-events/Cargo.toml crates/gateway-events/Cargo.toml
COPY crates/mock-provider/Cargo.toml crates/mock-provider/Cargo.toml

# Create dummy source files to satisfy cargo build
RUN mkdir -p crates/gateway-core/src crates/gateway-api/src crates/gateway-cli/src crates/gateway-config/src crates/gateway-events/src crates/mock-provider/src && \
    echo "fn main() {}" > crates/gateway-api/src/main.rs && \
    echo "fn main() {}" > crates/gateway-cli/src/main.rs && \
    echo "" > crates/gateway-core/src/lib.rs && \
    echo "" > crates/gateway-api/src/lib.rs && \
    echo "" > crates/gateway-cli/src/lib.rs && \
    echo "" > crates/gateway-config/src/lib.rs && \
    echo "" > crates/gateway-events/src/lib.rs && \
    echo "" > crates/mock-provider/src/lib.rs

# Build dependencies (cached layer)
RUN cargo build --release 2>/dev/null || true

# Now copy actual source code
COPY crates/ crates/
# Embed the UI built in the ui stage (rust-embed compiles it into the binary)
COPY --from=ui /ui/dist crates/gateway-api/src/ui/dist

# Build the release binary
RUN cargo build --release --bin gateway-api

# Stage 2: Runtime
FROM debian:bookworm-slim AS runtime

RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates curl && \
    rm -rf /var/lib/apt/lists/*

# Create non-root user
RUN groupadd -r gateway && useradd -r -g gateway gateway

WORKDIR /app

# Copy binary from builder
COPY --from=builder /app/target/release/gateway-api /app/gateway-api

# Copy default config
COPY config/ /app/config/

# Set ownership
RUN chown -R gateway:gateway /app

USER gateway

EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8080/health || exit 1

ENTRYPOINT ["/app/gateway-api"]
CMD ["--config", "/app/config/default.yaml"]
