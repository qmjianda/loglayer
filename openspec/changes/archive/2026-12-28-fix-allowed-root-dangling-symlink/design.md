# Design

- **根因**：旧 `normalize_existing_or_parent` 仅在整条路径 `canonicalize` 成功时解析符号链接；失败后只寻找「存在的父目录」并字面拼回后缀，悬空符号链接（目标不存在）在 `exists()`/`canonicalize()` 下都表现为不存在，最终分量或后缀目录链接未被展开，白名单前缀比较被绕过。
- **共享防线**：`access::resolve_access_path` 逐分量处理：
  - 以绝对路径组件队列顺序推进，遇到 `Normal` 分量后 `symlink_metadata`，若为符号链接则 `read_link` 并移除链接自身分量、把目标组件（绝对/根相对目标正确处理 Unix 与 Windows 盘符/UNC 前缀）前插到待处理队列继续解析，最多 40 跳，超出（链接环）返回 `None` 供调用方 fail-closed；
  - 解析完成后 `canonicalize_existing_prefix` 对存在的最长前缀 `canonicalize` 并拼回缺失后缀，保持既有 Windows verbatim/UNC 路径形状与大小写比较语义；
  - `AccessPolicy::resolve` 根目录规范化与 `AccessPolicy::path_allowed` 目标判定共用该函数，避免判定与根解析再次漂移。
- **语义**：指向白名单外的悬空链接/目录链接/链接环一律拒绝；指向白名单内目标的悬空链接仍允许；合法已存在路径行为不变（仍 canonicalize 后比较）。
- **兼容**：`AccessPolicy::resolve` 对链接环根目录回退词法路径（不新增根），目标链接环在 `path_allowed` 中返回 false；所有宿主 RPC 与 CLI 路径入口复用 `path_allowed`/`resolve_allowed_path` 自动生效。
- **验证**：先红 2 条（`access` 单元 + `host` 导出端到端，旧代码导出成功并创建白名单外文件）→ 修复后转绿；全量 Rust 门禁与 `perf_gate` 通过。
