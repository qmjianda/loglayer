# syntax=docker/dockerfile:1

FROM node:22-bookworm-slim AS frontend-build

WORKDIR /src
COPY package.json package-lock.json ./
RUN npm ci
COPY frontend ./frontend
COPY tsconfig.json vite.config.ts ./
RUN npm run build

FROM rust:1-bookworm AS backend-build

WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY --from=frontend-build /src/dist ./dist
RUN cargo build --release -p loglayer-local --features embed-frontend

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --shell /usr/sbin/nologin appuser

COPY --from=backend-build /src/target/release/loglayer /usr/local/bin/loglayer

USER appuser
WORKDIR /home/appuser

EXPOSE 12345
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s \
    CMD curl -fsS http://127.0.0.1:12345/api/version >/dev/null || exit 1

CMD ["loglayer", "--no-browser", "--host", "0.0.0.0", "--port", "12345"]
