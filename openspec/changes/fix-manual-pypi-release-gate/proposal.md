# Proposal

## Why

用户要求：后续只有用户明确同意才能发布 Python/PyPI 版本；否则 tag 发布只发布 GitHub Release（原生二进制与 `SHA256SUMS`）与 Docker 镜像。当前 `release.yml` 的 `python-wheel` / `publish-pypi` 在 tag 推送时自动发布 PyPI，不符合该要求。

## What Changes

- `release.yml`：`python-wheel` 与 `publish-pypi` 仅在 `workflow_dispatch` 且 `publish_pypi == true` 时运行；tag `v*` 只构建并发布 GitHub Release/Docker。
- AGENTS.md 写入发布纪律：未经用户明确同意不得发布 Python/PyPI 版本；tag 默认只发布 Release 与 Docker。
- DEPLOY.md 同步说明。
- 保留 `workflow_dispatch` + `publish_pypi=true` 作为获得同意后的手动发布入口。

## Capabilities

### Modified Capabilities

- `pip-distribution`：PyPI 发布改为用户明确同意后的手动触发，tag 自动发布不再上传 PyPI。

## Impact

- `.github/workflows/release.yml`、`AGENTS.md`、`DEPLOY.md`；不改应用代码。
