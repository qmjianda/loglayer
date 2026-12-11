# syntax=docker/dockerfile:1

FROM node:22-bookworm-slim AS frontend-build

WORKDIR /src
COPY package.json package-lock.json ./
RUN npm ci
COPY frontend ./frontend
COPY tsconfig.json vite.config.ts ./
RUN npm run build

FROM python:3.12-slim AS runtime

ENV PYTHONDONTWRITEBYTECODE=1 \
    PYTHONUNBUFFERED=1

WORKDIR /app

COPY pyproject.toml MANIFEST.in README.md LICENSE DEPLOY.md ./
COPY backend ./backend
COPY bin ./bin

# 把前端与 ripgrep 放进包资源目录，再以标准包方式安装
COPY --from=frontend-build /src/dist ./backend/loglayer/assets/www
RUN mkdir -p backend/loglayer/assets/bin/linux backend/loglayer/assets/bin/windows \
             backend/loglayer/assets/licenses/ripgrep/linux backend/loglayer/assets/licenses/ripgrep/windows \
    && cp bin/linux/rg backend/loglayer/assets/bin/linux/rg \
    && cp bin/windows/rg.exe backend/loglayer/assets/bin/windows/rg.exe \
    && cp bin/linux/ripgrep-*/COPYING bin/linux/ripgrep-*/LICENSE-MIT bin/linux/ripgrep-*/UNLICENSE backend/loglayer/assets/licenses/ripgrep/linux/ \
    && cp bin/windows/ripgrep-*/COPYING bin/windows/ripgrep-*/LICENSE-MIT bin/windows/ripgrep-*/UNLICENSE backend/loglayer/assets/licenses/ripgrep/windows/ \
    && cp LICENSE backend/loglayer/assets/licenses/LICENSE \
    && pip install --no-cache-dir .

RUN useradd --create-home --shell /usr/sbin/nologin appuser \
    && chown -R appuser:appuser /app
USER appuser

EXPOSE 12345
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s \
    CMD python -c "import urllib.request; urllib.request.urlopen('http://127.0.0.1:12345/api/version', timeout=3)"

CMD ["loglayer", "--no-browser", "--host", "0.0.0.0", "--port", "12345"]
