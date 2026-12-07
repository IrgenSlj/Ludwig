# Use the official Rust image as base
FROM rust:1.95-slim

# Install additional tools we might need for development
RUN apt-get update && apt-get install -y \
    git \
    curl \
    clang \
    lldb \
    llvm \
    && rm -rf /var/lib/apt/lists/*

# Set the working directory
WORKDIR /workspaces/ludwig

# Copy the Cargo manifest files first (for caching)
COPY Cargo.toml ./Cargo.toml
COPY crates/geometry/Cargo.toml crates/geometry/Cargo.toml
COPY crates/engine/Cargo.toml crates/engine/Cargo.toml
COPY crates/mcp/Cargo.toml crates/mcp/Cargo.toml

# Create directories structure to prevent 'No such file or directory' errors during build
RUN mkdir -p crates/engine/src crates/geometry/src crates/mcp/src

# Set up environment variables for proper error messages and debugging
ENV RUST_BACKTRACE=1
ENV RUSTFLAGS="-D warnings"