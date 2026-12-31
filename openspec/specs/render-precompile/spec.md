# render-precompile Specification

## Purpose
TBD - created by archiving change optimize-render-precompile. Update Purpose after archive.
## Requirements
### Requirement: 预编译渲染计划与旧逐行渲染实现逐字段等价

核心渲染 MUST 在保持旧逐行实现全部输出语义不变的前提下，为视图级配置预编译可复用渲染计划（图层匹配正则、整词包装、默认/配置颜色与透明度、样式 token、JSON 字段配置等只解析/编译一次），并在逐行求值时复用该计划。对同一内容与渲染图层/`json_lines` 配置，预编译计划输出 MUST 与旧逐行实现逐字段完全一致：`RenderedRow.line`、`segments` 的数量/顺序/每个 `start`/`end`/`style_token` 字符串（逐字节）、`row_style` 的 `background_token`/`color_token` 存在性与字符串值均 MUST 相同。覆盖全部渲染层类型 HIGHLIGHT、ROWTINT、LEVEL、JSON_STRUCTURED、JSON_FIELD_HIGHLIGHT 及其任意组合、顺序、禁用/系统托管/文件夹级联禁用、未知类型、空配置、缺失字段、空值/`null`、非法配置/非法正则；覆盖多编码（UTF-8/GBK/UTF-16 LE/BE）、CRLF、UTF-8 BOM、行内 LF、空行、超长行截断与标记、无图层、`json_lines=true` 自动结构化（含无显式图层及与显式 JSON_STRUCTURED 并存）；覆盖 whole-word/regex/caseSensitive 边界、重叠/嵌套高亮与后续层样式覆盖合并；不得合并、排序、去重或改变段顺序。

#### Scenario: 全部渲染层类型与组合顺序逐字段一致

- **WHEN** 使用预编译渲染计划与旧逐行实现分别对同一批包含 HIGHLIGHT、ROWTINT、LEVEL、JSON_STRUCTURED、JSON_FIELD_HIGHLIGHT 单层及多层任意顺序组合（含相同层重复、禁用层、未知 kind 层、`groupId` 父级禁用/系统托管层）的行求值
- **THEN** 每一行的 `line`、`segments` 长度与顺序、每段 `(start, end, style_token)` 与 `row_style` 的 `background_token`/`color_token` 逐字段完全相等
- **AND** 重叠或嵌套的高亮区间按图层顺序原样保留，不合并、不重排、不丢段
- **AND** 行样式按层顺序合并：后层非 `None` 的 `background_token`/`color_token` 分别覆盖对应通道，后层为 `None` 的通道不覆盖前层；无命中/空图层时 `row_style` 为 `None`

#### Scenario: 禁用、非法、缺失与空配置静默降级一致

- **WHEN** 图层配置包含空 query/空 pattern、缺失 query（回退 `pattern`）、非法正则、非数组/混合类型 levels、空级别、重复级别、非数字/超界/字符串 opacity、非法 JSON_FIELD operator、空 field/value、非法正则/非法数值阈值、非 hex 颜色或 `null` 配置值
- **THEN** 预编译计划与旧逐行实现对每一行返回完全相同的 segments 与 rowStyle（非法层按旧语义不产生输出且不影响其他层），不 panic、不报错、不改变返回结构
- **AND** 编译期判定的 no-op 与旧实现逐行遇到该配置时返回空输出逐字段等价

#### Scenario: 多编码、CRLF、BOM、超长行与无图层一致

- **WHEN** 对 UTF-8、GBK、UTF-16 LE、UTF-16 BE、CRLF/LF、行首 UTF-8 BOM、空行、包含行内 LF 的行以及超过 10000 字节需按 UTF-8 边界截断的行（含 200 字节不追加标记的预览路径）应用渲染与变换计划
- **THEN** 输出内容、段偏移/样式 token 与旧实现的截断、去 CR、行内 LF 转空格、BOM 保留、UTF-8 字符边界截断语义逐字段一致
- **AND** 无图层且 `json_lines=false` 时返回空 segments 与 `row_style=None`，与旧实现一致

#### Scenario: JSONL 自动结构化与显式 JSON_STRUCTURED 一致（不在本轮共享解析）

- **WHEN** 对 JSONL 行分别以 `json_lines=true`（无显式图层）、显式 JSON_STRUCTURED、以及显式 JSON_STRUCTURED + `json_lines=true` 并存运行预编译计划与旧实现
- **THEN** 无图层自动结构化输出与显式 JSON_STRUCTURED 默认配置输出逐字段一致；`json_lines=true` 自动结构化操作由 `RenderPlan` 编译进操作序列并在显式操作之后执行（无显式图层时也必须执行）；显式与自动并存时仍按旧顺序输出两份相同 segments（不因解析复用去重）
- **AND** 非 JSON 前缀（非 `{` 开头）、非法 JSON、JSON 数组/标量/null 行返回空 segments 与无 rowStyle，与旧实现一致
- **AND** 本轮不缓存/不共享逐行 `serde_json::from_str` 结果：每个 JSON_STRUCTURED、JSON_FIELD_HIGHLIGHT 与自动结构化操作仍按旧实现各自对 `content.trim()` 解析并各自判定对象/失败回退；不得改变每行解析调用次数、输入文本或错误回退语义

#### Scenario: whole-word、正则与大小写边界及整词包装回退一致

- **WHEN** 使用字面量查询、regex 查询、`caseSensitive` 开/关、`wholeWord` 开/关、regex+wholeWord（含多分支如 `foo|foobar` 与整词包装编译失败回退路径）渲染包含中英文混排、全角标点、词内子串与重叠匹配的文本
- **THEN** 两种实现的匹配区间与样式 token 逐字段一致，整词边界判定沿用既有 `word_boundary_ok`/包装正则语义
- **AND** 整词包装正则不可用时（返回 `None`）仍按旧回退语义使用普通匹配加词边界判定，不整层丢弃

### Requirement: 预编译变换计划逐行语义与旧实现一致

变换计划 MUST 对所有 `LayerSpec` 按原图层顺序一次性编译 TRANSFORM/REPLACE（含 `regex`/`caseSensitive`/`wholeWord`、捕获组/命名组/`$$` 转义、非法替换模板整体 no-op）与 `demo.basics:anonymize`，逐行按层链式应用（后一层接收前一层输出）；未启用/未知类型/空 `find`/非法正则/模板引用了不存在的捕获组等 MUST 静默 no-op 且不影响后续层。预编译变换计划输出 MUST 与旧逐行重新 `CompiledTransform::compile` 的实现逐字节一致，且 `transform_content` 既有公共签名与输出保持兼容。

#### Scenario: TRANSFORM/REPLACE 模板、捕获组与整词语义一致

- **WHEN** 对同一内容分别用预编译变换计划与旧逐行编译实现在字面量/正则、大小写敏感/不敏感、整词（含 regex+wholeWord 多分支）、数字捕获组 `$1`/`${1}`、命名组 `${name}`、`$1` 与 `$$` 转义、不存在组号、空/缺省 replace、空 find、非法正则、未启用及 `demo.basics:anonymize` 配置下变换
- **THEN** 输出字符串逐字节一致，捕获组扩展、组位移、转义与整词边界替换结果完全相同
- **AND** 非法/未启用变换按旧语义整体 no-op，不修改内容且不阻断后续变换层

#### Scenario: 多层变换按行顺序链式应用

- **WHEN** 图层包含 `[TRANSFORM(A→B), REPLACE(B→C), TRANSFORM(C→D)]` 等多种交错顺序，或 `format_view_line` 先清洗/截断（含 CR/LF/10000 字节标记、200 字节预览无标记）再应用变换
- **THEN** 每一行从原始/截断文本开始按图层顺序逐层应用，最终文本与旧实现逐字节一致，且每行独立应用不跨行累积状态
- **AND** `transform_content` 保持原函数签名/返回类型，对旧调用方输出不变；`render_visible_rows` 对窗口内所有行应用同一变换计划且输出不变

#### Scenario: JSON_FIELD_HIGHLIGHT 解析失败与非对象回退一致

- **WHEN** JSON_FIELD_HIGHLIGHT 使用 equals/contains/regex/exists/gt/lt（含嵌套点路径/数组下标/字面点号键/ignoreCase/缺失字段/类型不符）对合法 JSON 对象、非法 JSON、非 `{` 开头行、数组/标量 JSON、空/非法配置行求值
- **THEN** 命中/未命中结果、rowStyle token 与旧逐行实现逐字段一致，配置非法（空 field/未知 operator/空 value 非 exists/非法 regex/非法数值阈值）/解析失败/非对象/缺失字段/类型不符均返回空且无 rowStyle
- **AND** 同一行多个 JSON 图层（显式 JSON_STRUCTURED、多个 JSON_FIELD_HIGHLIGHT、自动结构化）各自执行旧实现的解析与匹配/输出，不共享解析结果，不改变段顺序/重复输出/样式合并/失败回退语义

### Requirement: 预编译计划与视图图层/源状态同步且会话隔离

宿主会话 MUST 在打开初始化以及所有改变图层、配置或 `json_lines` 检测结果的提交路径（`CommitPlan`、`SetDecorations`、`CommitEncoding`、`CommitWatch` 的 append/rewrite/truncate 刷新、打开构造等）同步重建该视图的预编译渲染/变换计划，读取与导出路径 MUST 始终使用最新计划；旧视图/旧文件/旧会话的计划 MUST 不泄漏到新视图/新文件/新会话。计划 MUST 归会话/视图快照所有并保持不可变，`ExportSnapshot` 在会话后续图层变化时仍使用快照时的图层计划输出一致内容；`ExportSnapshot` 自身 MUST 持有快照时的预编译变换计划（而非每行按 `layers` 重新编译），且快照构造时一次性构建/克隆。会话的渲染输入（图层/`json_lines`）与计划 MUST 经统一受控更新入口原子同步（字段私有化或封装于私有渲染状态，编译期阻止绕过刷新直接赋值），不得仅依赖调用者记得调用刷新；测试构造亦须走受控入口。所有热读取/导出调用点（`read_display_rows`、`read_visible_lines`、`read_lines_by_indices`、`search_results_page`、`export_view::rows_window`、`render_visible_rows`）MUST 复用预编译计划，循环内不得残留逐行 `render_line_content`/`transform_content`/`format_view_line` 重编译调用。公共 core API（`render_line_content`、`render_visible_rows`、`transform_content`、`clean_and_truncate_line`）签名与行为 MUST 兼容，协议 DTO/字段/生成类型/前端可见的 `segments`/`rowStyle` 结构 MUST 不变。

#### Scenario: 打开、提交计划、装饰层、编码与监视刷新后使用最新图层

- **WHEN** 同一会话依次执行打开（含打开 JSONL 文件无显式图层即自动结构化）、`CommitPlan`（图层新增/删除/禁用/重排/配置修改含仅颜色变化/query 变化/`json_lines` 变化）、`SetDecorations`（含仅颜色变化后 segments token 更新）、`CommitEncoding`（编码切换改变行内容且 `json_info.is_json_lines` 可能变化）、`CommitWatch` 纯追加与重写/截断刷新，并在每次提交后调用 `read_display_rows`、`read_visible_lines`、`read_lines_by_indices`、`search_results_page` 与导出 `rows_window`
- **THEN** 每次读取/导出结果与该时刻最新图层及最新 `json_lines`/源内容即时编译的结果逐字段一致，不出现旧图层样式/旧颜色 token/旧 `json_lines` 自动结构化/旧变换
- **AND** 未改变图层/源码状态的重复读取复用同一预编译计划（确定性计划身份/编译计数验证，不重复编译），状态变更后计划被替换且旧计划不可再被新视图读取；`CommitPlan` 计划缓存命中与未命中两条路径均刷新；`SetDecorations` 不依赖 `replace_result` 也刷新

#### Scenario: 跨文件、并发会话与旧快照隔离

- **WHEN** 同一进程存在多个不同图层配置的会话并发/交替读取，旧会话被新打开/替换/关闭，或在导出快照创建后会话图层继续修改
- **THEN** 各会话只使用自身图层对应的计划，输出互不串扰；旧会话/旧文件计划不作用于新会话
- **AND** 导出快照持有快照时的不可变计划，锁外导出输出与快照时图层语义一致，不受会话后续变更影响；无 panic/死锁/数据竞争

#### Scenario: 协议、前端与公共 API 无变化

- **WHEN** 运行工作区类型检查与协议校验（`npm run protocol:check` 等效）并调用既有 `render_line_content`、`render_visible_rows`、`transform_content`、`clean_and_truncate_line`、`format_view_line`
- **THEN** 既有公共函数签名/返回类型/序列化输出保持兼容，新增预编译计划为增量接口；`layers_json`、`DisplayRow`、`DisplayRows`、`RenderSegment`、`RowStyleTokens` 等字段与序列化不变，前端无需改动
- **AND** 不新增或修改 RPC 命令、事件、字段、错误码或协议生成类型，不新增外部依赖

### Requirement: 预编译性能目标与回归护栏（可验证基准，不写脆弱耗时单测）

预编译计划 MUST 使逐行渲染/变换热路径（含宿主 `read_display_rows` 主视图窗口 100/730 行）在保持上述逐字段等价的前提下显著降低耗时：对典型 730/100 行窗口的 HIGHLIGHT（字面量/regex/wholeWord/regex+wholeWord）、ROWTINT、LEVEL（默认/配置）、JSON_STRUCTURED 显式与 JSONL 自动、JSON_FIELD_HIGHLIGHT（含 regex 配置）、TRANSFORM/REPLACE（字面量/regex 捕获/regex+wholeWord/组合）及组合场景，相对**同机同轮旧实现**实测基线中位数达到至少 5× 加速（编译占比 80% 以上的场景设计目标 ≥10×）；具体阈值见 `design.md` 验收矩阵（如核心 730 行 LEVEL 135.497ms→≤27.10ms/10×≤13.55ms、JSONL 自动 125.139ms→≤25.03ms/10×≤12.51ms、TRANSFORM 字面量 54.051ms→≤10.81ms/10×≤5.41ms；宿主 730 行 LEVEL 204.82ms→≤40.96ms、JSONL 139.68ms→≤27.94ms、HIGHLIGHT 32.81ms→≤6.56ms；100 行按对应 ≥5× 与无回退口径）。无图层、空配置、全部禁用层与直接单行公共 API MUST NOT 回退超过测量噪声（中位数回退 ≤10%）；视图提交新增计划构建 MUST 不显著影响 `CommitPlan`/`SetDecorations`/`open_file` ack（典型配置单次计划构建 ≤0.5ms 量级、ack 中位数绝对增量 ≤2ms 且相对增幅 ≤10%，重配置 regex+wholeWord ~1ms 量级如实记录，不得百毫秒级回退）。性能验收 MUST 使用真实 fixture/临时基准记录环境/命令/每轮原始值/中位数，不以绝对耗时作为常规单测硬断言；计划复用 MUST 有确定性测试（编译计数/计划身份）且内存必须有界。

#### Scenario: 730/100 行窗口核心与宿主性能显著下降

- **WHEN** 在固定机器/fixture（1.3GB 日志真实 730 行窗口及 730 行 JSONL）上，以 release 构建、预热后多轮（如 5 轮）取中位数，分别运行核心渲染/变换基准与宿主 `read_display_rows`（100 行与 730 行）同机同轮未修改旧实现/基线二进制与预编译新实现对比
- **THEN** 核心与宿主上述全部场景（含 Phase 1 未测宿主场景的同轮旧基线）相对基线中位数均达到 ≥5× 加速（编译主导场景达到 ≥10× 设计目标），记录每轮原始值、中位数、环境与命令；具体阈值与矩阵按 `design.md` 验收表逐项核对
- **AND** 宿主无图层 100/730 行（基线 0.63/1.76ms）与核心无图层路径（0.026ms/730 行）中位数回退不超过 10% 测量噪声；直接单行 `render_line_content`/`transform_content` 对空图层/空配置/全部禁用层不回退且不编译正则
- **AND** 同机同轮测量 `CommitPlan`/`SetDecorations`/`open_file` ack 中位数与计划构建耗时：典型配置单次计划构建 ≤0.5ms 量级、ack 绝对增量 ≤2ms 且相对增幅 ≤10%（若基线 <10ms 以绝对 ≤2ms 为准）；regex+wholeWord 重配置单次 ~1ms 量级如实记录，不出现百 ms 级 ack 增加

#### Scenario: 确定性计划复用与不重复编译

- **WHEN** 以相同视图状态连续读取多个窗口/多行，以及图层变更后再次读取
- **THEN** 自动化测试通过计划身份（如 `Arc::ptr_eq`）或 `#[cfg(test)]` 编译计数断言同一视图计划只编译一次并在窗口内复用，图层变更后重新编译一次并产生新计划；不使用绝对耗时阈值、sleep 或易抖动的时间断言
- **AND** 无图层/空配置/禁用全部层时执行路径不编译任何正则，不产生额外每行分配

#### Scenario: 计划内存有界且无全局缓存增长

- **WHEN** 对同一会话执行多次不同窗口读取、反复切换视图/图层，或在多个会话与导出快照间并发使用计划
- **THEN** 每视图计划内存只与图层数量/配置正则大小线性相关（O(layers)），不随行数/窗口大小增长；不做跨行/跨图层 JSON 解析缓存（每个 JSON 操作按旧实现局部解析后即释放，不保留 `Value`）
- **AND** 不引入全局/线程局部动态缓存或按历史视图累积的条目；视图替换/会话关闭/快照释放后旧计划可被回收，无内存无界增长

