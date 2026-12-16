# ── Stage 1: Build Rust binary ────────────────────────────────────────────────
FROM rust:1-bookworm AS builder

# Version injected at build time (e.g., "MCP-1.2.3"); passed to build.rs
# via the CS_MCP_VERSION env var to embed in the binary.
ARG VERSION=dev

WORKDIR /build

# Copy only what the build needs (keeps layer cache friendly)
COPY Cargo.toml Cargo.lock build.rs cli-checksums.sha256 ./
COPY src/ src/
COPY skills/ skills/

RUN CS_MCP_VERSION="${VERSION}" cargo build --release

# ── Stage 2: Minimal runtime image ───────────────────────────────────────────
FROM debian:bookworm-slim

# git   – needed by several MCP tools that inspect repositories
# openssh-client – evaluates SSH host aliases for repository matching
# curl  – used to fetch the pinned CodeScene CLI archive
# ca-certificates – TLS for outbound HTTPS calls
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates git openssh-client curl unzip \
    && rm -rf /var/lib/apt/lists/*

# Allow git to operate on bind-mounted repos owned by a different user.
# Written to the *system* gitconfig so it applies regardless of which
# UID the container runs as (the default mcp user, or a --user override).
RUN git config --system safe.directory '*'

# OpenSSH requires a passwd entry even for config-only evaluation. Allow test
# images to match the UID/GID used for bind-mounted repositories.
ARG MCP_UID=1000
ARG MCP_GID=1000
RUN groupadd -g "${MCP_GID}" mcp && useradd -u "${MCP_UID}" -g mcp -m mcp

# Install the same immutable CLI release as build.rs, verified against the
# committed archive manifest. A mutable installer/latest URL can change between
# releases even when this repository's CLI pin has not changed.
# Keep this pin in sync with CLI_VERSION in build.rs and cli-checksums.sha256.
ARG CS_CLI_VERSION="bebf876c80ba9d934ed434e9158127297d3054b8"
COPY cli-checksums.sha256 /tmp/cs-cli-checksums.sha256
RUN set -eu; \
    case "$(dpkg --print-architecture)" in \
        amd64) cli_arch=amd64 ;; \
        arm64) cli_arch=aarch64 ;; \
        *) echo "Unsupported CLI architecture" >&2; exit 1 ;; \
    esac; \
    archive="cs-linux-${cli_arch}-${CS_CLI_VERSION}.zip"; \
    checksum="$(awk -v file="$archive" '$2 == file { print $1 }' /tmp/cs-cli-checksums.sha256)"; \
    test -n "$checksum"; \
    curl --proto '=https' --tlsv1.2 -fsSL -o "/tmp/$archive" \
         "https://downloads.codescene.io/enterprise/cli/$archive" && \
    printf '%s  %s\n' "$checksum" "/tmp/$archive" | sha256sum --strict -c - && \
    mkdir -p /home/mcp/.local/bin && \
    unzip -p "/tmp/$archive" cs > /home/mcp/.local/bin/cs && \
    chmod 0755 /home/mcp/.local/bin/cs && \
    rm "/tmp/$archive" /tmp/cs-cli-checksums.sha256 && \
    chown -R mcp:mcp /home/mcp/.local

# Pre-create the config directory with correct ownership so that
# Docker named volumes inherit mcp:mcp permissions when first mounted.
RUN mkdir -p /home/mcp/.config/codehealth-mcp && \
    chown -R mcp:mcp /home/mcp/.config

# Copy the binary from the builder stage
COPY --from=builder /build/target/release/cs-mcp /usr/local/bin/cs-mcp

# Switch to the non-root user for all subsequent operations.
USER mcp:mcp

# Ensure the CodeScene CLI is on PATH
ENV PATH="/home/mcp/.local/bin:${PATH}"

LABEL io.modelcontextprotocol.server.name="com.codescene/codehealth-mcp-server"

ENTRYPOINT ["/usr/local/bin/cs-mcp"]
