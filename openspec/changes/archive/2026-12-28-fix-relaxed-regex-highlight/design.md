# Design

## 背景

搜索与图层实际由两条路径执行：

1. 后端 Rust `regex` 引擎负责搜索匹配、过滤/转换、引擎渲染 style_token；
2. 前端 JS `RegExp` 负责搜索高亮（`LogRow` 行内搜索片段、`HighlightedText` 结果行）、无 engine segments 时的本地渲染回退、规则引擎与 `JSON_FIELD_HIGHLIGHT` 本地匹配。

Rust 的 `(?i)`/`(?-i)` 全局内联标志与 `(?P<name>...)` 在 JS 中语法不同或不存在；之前只放宽了输入校验，没有让本地 JS 编译路径理解这些语法，导致“后端有命中、前端无高亮”与渲染图层误报。

## 方案

新增纯函数模块 `utils/regexCompat.ts`：

- `translateRustRegex(pattern, initialFlags)` 返回 `{source, flags} | null`；
  - 扫描时跳过转义字符与字符类内容，避免误识别类内 `(?` 字面量；
  - 起始（尚未输出任何 token、顶层）全局内联标志修改 `i/m/s`（支持 `-` 取反，拒绝重复/空标志），其余位置只有在与当前有效标志一致时才安全退化移除；
  - 作用域标志 `(?flags:...)` 仅在标志与当前一致时退化为 `(?:`，否则放弃转换，避免错误匹配；
  - `(?P<name>...)` → `(?<name>...)`（JS 命名捕获组）；
  - 关于 `x/U/u/R` 等 Rust 专有/语义不同标志保守返回 null。
- `isRustOnlyFlagSyntax(pattern)` 用于后端校验对 JS 无法表达的 Rust 合法标志保持宽松；真正非法模式（如 `(?i)[`、`(?#...)`）经转换或 JS 编译仍判定无效。

调用方：

- `registry.buildMatcher` 用转换结果构建 `base`，`wholeWord` 包裹与 `u` 标志尝试基于转换后 flags；
- `ruleEngine`、`jsonHighlightRenderer` 同步接入；
- `layerValidation.regexInvalid` 先尝试转换后 JS 校验，失败再有限宽松放行 Rust 专有标志；
- 无法转换或非法模式在渲染路径按既有错误隔离降级为 no-op，不抛出到组件。

## 风险与限制

- 作用域标志改状态（`(?i:...)` 当外层非 i）、中段全局标志、`x/U/u/R` 标志仍无法在 JS 本地精确等价执行：后端仍正确匹配/渲染 engine segments，本地回退降级为无本地片段（登记为残留候选）。
- 转换不改变字面量搜索路径；字面量仍严格经字符转义。
