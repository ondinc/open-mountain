FROM rust:1-bookworm AS builder
WORKDIR /app

COPY Cargo.toml Cargo.lock* ./
COPY assets ./assets
COPY docs ./docs
COPY src ./src
RUN cargo build --release --locked || cargo build --release

FROM debian:bookworm-slim AS runner
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --no-create-home omn

WORKDIR /app
COPY --from=builder /app/target/release/open-mountain-hub /usr/local/bin/open-mountain-hub

USER 10001
ENV PORT=8080
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
  CMD curl -sf "http://127.0.0.1:${PORT}/healthz" >/dev/null || exit 1
CMD ["open-mountain-hub"]
