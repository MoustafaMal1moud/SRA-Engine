# Multi-stage Dockerfile for SRA Engine
# Optimized for production deployment with minimal image size

# ============================================================================
# Stage 1: Builder - Compile the Rust application
# ============================================================================
FROM rust:1.75-slim-bookworm AS builder

# Install build dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Create app directory
WORKDIR /build

# Copy manifest files first for better caching
COPY Cargo.toml Cargo.lock ./

# Create dummy main.rs to cache dependencies
RUN mkdir src && \
    echo "fn main() {}" > src/main.rs && \
    echo "pub fn dummy() {}" > src/lib.rs

# Build dependencies (this layer will be cached)
RUN cargo build --release --features server && \
    rm -rf src

# Copy the actual source code
COPY . .

# Touch files to ensure they're rebuilt
RUN touch src/main.rs src/lib.rs

# Build the actual application with server feature
RUN cargo build --release --features server

# Strip the binary to reduce size
RUN strip /build/target/release/sra-engine

# ============================================================================
# Stage 2: Runtime - Create minimal runtime image
# ============================================================================
FROM debian:bookworm-slim

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    curl \
    && rm -rf /var/lib/apt/lists/*

# Create non-root user
RUN useradd -m -u 1000 -s /bin/bash sra && \
    mkdir -p /app/config /app/logs /app/snapshots /app/data && \
    chown -R sra:sra /app

# Set working directory
WORKDIR /app

# Copy binary from builder
COPY --from=builder /build/target/release/sra-engine /usr/local/bin/sra-engine
RUN chmod +x /usr/local/bin/sra-engine

# Copy default configuration files
COPY --chown=sra:sra config/ /app/config/

# Create empty directories with proper permissions
RUN chown -R sra:sra /app

# Switch to non-root user
USER sra

# Expose REST API port
EXPOSE 8080

# Health check
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -f http://localhost:8080/health || exit 1

# Environment variables
ENV RUST_LOG=info \
    RUST_BACKTRACE=0 \
    CONFIG_DIR=/app/config

# Labels for metadata
LABEL maintainer="SRA Team" \
      version="0.2.0" \
      description="SRA Engine - Structured Randomness Algorithm for Intelligent Irrigation" \
      org.opencontainers.image.source="https://github.com/yourusername/sra-engine" \
      org.opencontainers.image.licenses="MIT"

# Default command: Start REST server
CMD ["sra-engine", "rest-server", "--port", "8080", "--config", "/app/config"]

# Alternative entrypoint for flexibility
# ENTRYPOINT ["sra-engine"]
