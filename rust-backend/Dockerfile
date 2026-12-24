# Dockerfile — Rust backend multi-stage build
#
# Stage 1 (builder): compiles the Rust binary in release mode.
#   Uses the official rust:alpine image for a small base.
#   The binary is statically linked so Stage 2 needs no Rust toolchain.
#
# Stage 2 (runtime): copies only the compiled binary into a minimal
#   debian:bookworm-slim image (~80 MB total vs ~1.5 GB for the builder).
#   This is the image deployed to Render.

# ── Stage 1: Compile ─────────────────────────────────────────────────────────
FROM rust:1.90-slim-bookworm AS builder

WORKDIR /build

# Install build dependencies for sqlx (OpenSSL) and reqwest.
RUN apt-get update && apt-get install -y \
    pkg-config libssl-dev curl ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Copy manifests first to cache the dependency download layer.
# Docker rebuilds from here only when Cargo.toml or Cargo.lock changes.
COPY Cargo.toml Cargo.lock ./

# Create dummy sources so dependencies compile without the real code.
RUN mkdir src && echo "fn main() {}" > src/main.rs && touch src/lib.rs
RUN cargo build --release --locked

# Now copy the real source and build the final binary.
COPY src ./src
# Touch main.rs to ensure cargo rebuilds the binary.
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

# ── Stage 2: Runtime image ───────────────────────────────────────────────────
FROM debian:bookworm-slim AS runtime

WORKDIR /app

# Install only the runtime libraries the binary links against.
RUN apt-get update && apt-get install -y \
    libssl3 ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Copy the compiled binary from the builder stage.
COPY --from=builder /build/target/release/modern-kikubo-api ./modern-kikubo-api

# Render injects PORT at runtime; default to 5000 for local Docker runs.
ENV PORT=5000

EXPOSE 5000

CMD ["./modern-kikubo-api"]
