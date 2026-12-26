# e2e 测试（前端 UI 交互与显示验证）

用 pytest + Playwright 驱动真实浏览器，验证前端 UI 交互与原生 Rust 宿主 API 的集成行为。

## 前置条件

```bash
python3 -m pip install pytest playwright requests
python3 -m playwright install chromium
npm ci
# Rust 工具链（cargo/rustc）可用
```

## 运行

```bash
# 推荐：一键编排（默认 light，不含 1.3GB 大文件测试）
npm run e2e

# 大文件专项（5 个 heavy 测试，需 tests/logs/large_test.log，峰值内存高）
npm run e2e -- --heavy

# 首次初始化：装 pytest/playwright/浏览器/npm 依赖、生成大日志
npm run e2e -- --setup

# 复用已在跑的 Rust 宿主(12345)+vite(3000)，跳过杀进程/重启
npm run e2e -- --reuse

# 直接跑全部（等价 light + heavy；conftest 自动起服务）
python3 -m pytest tests/e2e -v

# 单个文件
python3 -m pytest tests/e2e/test_large_file_rendering.py -v
```

## 服务生命周期（重要）

conftest 会构建并启动 `target/debug/loglayer` 与 Vite；默认**强制杀掉**占用 12345/3000 的既有进程后再启动，保证测试基于最新代码。设 `LOGLAYER_E2E_REUSE=1` 或 `--reuse` 才复用已在跑的实例（需自行保证代码为最新）。

WSL 下不要复用 Windows 宿主跑 e2e：测试临时日志位于 WSL `/tmp`，Windows 进程无法访问。`npm run e2e:env` 会检查平台/依赖/内存/端口。

## 测试分层

| 层级 | 触发 | 内容 | 资源要求 |
|------|------|------|----------|
| light e2e | 每个 PR + 每日定时 | `npm run e2e`（`e2e and not heavy`） | 可用内存 ≥3GB |
| Rust 语义/单元门禁 | 每次 CI | `cargo test --workspace` | — |
| heavy 1.3GB 专项 | 每周定时 + `workflow_dispatch` 或本地手动 | `npm run e2e -- --heavy`（5 个 heavy 测试） | 建议 ≥10GB 总内存（12GB 更佳） |

- heavy 模式缺少 `tests/logs/large_test.log` 或可用内存不足时，环境自检直接 crit（退出码 2）。
- 本地生成大日志：`python3 scripts/gen_big_file.py tests/logs/large_test.log`。
- light 模式缺大日志仅警告，相关 heavy 用例被 skip。

## 结构

```
tests/e2e/
├── conftest.py        # Rust 宿主 + Vite 进程管理 + Playwright browser/page fixture
├── helpers.py         # UI 交互（打开文件）与渲染断言工具
├── test_*.py          # 具体测试
└── README.md
```

新增用例：在 `tests/e2e/test_xxx.py` 标记 `pytestmark = pytest.mark.e2e`，复用 `page`/`servers` fixture 与 `helpers.py`。
