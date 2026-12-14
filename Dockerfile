FROM rust:1.83-bookworm AS builder
WORKDIR /app
COPY . .
RUN cargo build --release -p sesmotion-cli -p sesmotion-mcp

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ffmpeg ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/sesmotion /usr/local/bin/sesmotion
COPY --from=builder /app/target/release/sesmotion-mcp /usr/local/bin/sesmotion-mcp

ENV SESMOTION_WORKSPACE_ROOT=/data/workspaces
RUN mkdir -p /data/workspaces
EXPOSE 8080

ENTRYPOINT ["sesmotion-mcp", "--http", "0.0.0.0:8080"]
