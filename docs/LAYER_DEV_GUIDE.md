# LogLayer 图层与插件开发指南

> 本文档介绍如何为 LogLayer 添加新的图层或插件。

---

## 目录

1. [架构概述](#架构概述)
2. [图层类型](#图层类型)
3. [创建新图层](#创建新图层)
4. [UI 输入组件](#ui-输入组件)
5. [注册图层](#注册图层)
6. [完整示例](#完整示例)

---

## 架构概述

LogLayer 图层系统分为三类：

```
backend/loglayer/
├── core.py          # 图层基类定义
├── ui.py            # UI 输入组件
├── registry.py      # 图层注册表
└── builtin/         # 内置图层
    ├── filter.py    # 过滤图层
    ├── level.py     # 等级图层
    ├── highlight.py # 高亮图层
    └── ...
```

---

## 图层类型

### 1. 过滤层 (FilterLayer)
- **职责**: 决定日志行是否可见
- **基类**: `FilterLayer` 或 `NativeFilterLayer` (使用 ripgrep)
- **方法**: `filter_line(content, index) -> bool`

### 2. 转换层 (TransformLayer)
- **职责**: 修改日志内容
- **基类**: `TransformLayer`
- **方法**: `process_line(content) -> ProcessedLine`（基类已提供 `stage = logic`、无状态 `reset()` 与不改可见性的 `filter_line()`）
- **顺序语义**: 当 native 过滤（内置 FILTER/LEVEL）排在 TRANSFORM 之后时，管线自动切换为按配置顺序逐行执行，native 过滤检查转换后的文本；其它情况保持 ripgrep 快速路径。

### 3. 渲染层 (RenderingLayer)
- **职责**: 添加视觉装饰（高亮、颜色等）
- **基类**: `RenderingLayer`
- **方法**: 
  - `highlight_line(content) -> list` - 高亮区域
  - `get_row_style(content) -> dict` - 整行样式

### 4. 原生处理层 (NativeFilterLayer)
- **职责**: 使用 ripgrep 进行高性能过滤
- **基类**: `NativeFilterLayer`
- **方法**: `get_rg_args() -> list`；如需支持排在 TRANSFORM 之后的有序回退，实现 `supports_python_filter() -> True` 与语义等价的 `filter_line(content, index)`（内置 FILTER/LEVEL 已实现）

### 5. 可选预过滤 (build_prefilter)

内置过滤层可以实现可选的 `build_prefilter`，把“逐行回调”升级为“一次扫描得到精确可见行集”：

```python
from loglayer.core import FilterLayer, PrefilterResult

class MyIndexedFilter(FilterLayer):
    def build_prefilter(self, reader, *, cancel=None, progress=None, cache=None):
        # reader.line_count / reader.read_line(i) / reader.read_prefix(i, n)
        indices = ...  # array('I')，升序物理行号，必须与 filter_line 完全等价
        return PrefilterResult(indices)
```

约定：

- 默认实现返回 `None`，插件不实现时行为完全不变；P0 仅内置时间图层使用。
- 返回的可见行集必须与逐行 `filter_line` 的结果完全一致（有序、乱序、缺失行都要一致）。
- 预过滤在图层原位置生效：它之前的图层仍照常执行；它之后的图层只对通过预过滤的行执行。
- 只有当该图层及其之前图层的 `process_line` 不改变文本时才可启用；`PipelineWorker` 会自动检测并回退。
- 增量 watch（`bounded_input`）不启用预过滤，回退逐行快速解析。
- 索引类结果可放在 `cache`（会话级字典）中，按 `(pattern, format)` 等不可变配置做 key。

---

## 创建新图层

### 步骤 1: 创建图层文件

在 `backend/loglayer/builtin/` 目录下创建新文件，例如 `mylayer.py`:

```python
from loglayer.ui import StrInput, BoolInput
from loglayer.core import NativeFilterLayer

class MyLayer(NativeFilterLayer):
    """我的自定义图层"""
    display_name = "我的图层"
    description = "这是一个自定义过滤图层"
    icon = "filter"  # 可选: 用于 UI 显示的图标
    
    # 定义配置表单
    inputs = [
        StrInput("pattern", "匹配模式", value=""),
        BoolInput("caseSensitive", "大小写敏感", value=False)
    ]
    
    def get_rg_args(self):
        if not self.pattern:
            return []
        args = []
        if not self.caseSensitive:
            args.append("-i")
        args.extend(["-e", self.pattern])
        return args
```

### 步骤 2: 注册图层

编辑 `backend/loglayer/registry.py`:

```python
# 在文件顶部导入
from loglayer.builtin.mylayer import MyLayer

# 在 LayerRegistry.__init__ 中注册
self.register_builtin("MY_LAYER", MyLayer)
```

---

## UI 输入组件

| 组件 | 用途 | 示例 |
|------|------|------|
| `StrInput` | 文本输入 | `StrInput("pattern", "匹配模式", value="")` |
| `IntInput` | 整数输入 | `IntInput("count", "数量", value=10)` |
| `BoolInput` | 开关 | `BoolInput("enabled", "启用", value=True)` |
| `RangeInput` | 滑动条 | `RangeInput("opacity", "透明度", min=0, max=100, value=50)` |
| `DropdownInput` | 下拉选择 | `DropdownInput("level", "等级", options=["INFO", "WARN", "ERROR"])` |
| `MultiSelectInput` | 多选 | `MultiSelectInput("levels", "等级", options=["INFO", "WARN"], value=["INFO"])` |
| `SearchInput` | 搜索框 | `SearchInput("query", "搜索", regex=True, caseSensitive=False)` |
| `ColorInput` | 颜色选择 | `ColorInput("color", "高亮颜色", value="#ff0000")` |

### SearchInput 特殊属性

```python
SearchInput(
    name="query",
    display_name="搜索内容",
    value="",              # 默认值
    regex=False,           # 是否支持正则
    caseSensitive=False,   # 是否大小写敏感
    wholeWord=False,      # 是否全词匹配
    info="提示信息"        # 鼠标悬停提示
)
```

---

## 完整示例

### 示例 1: 过滤图层 (使用 ripgrep)

```python
# backend/loglayer/builtin/keyword_filter.py
from loglayer.ui import MultiSelectInput
from loglayer.core import NativeFilterLayer

class KeywordFilterLayer(NativeFilterLayer):
    """关键词过滤图层"""
    display_name = "关键词过滤"
    description = "按关键词过滤日志"
    icon = "filter"
    
    inputs = [
        MultiSelectInput(
            "keywords",
            "排除关键词",
            options=["DEBUG", "TRACE", "VERBOSE"],
            value=[]
        )
    ]
    
    def get_rg_args(self):
        if not self.keywords:
            return []
        # 使用 ripgrep 的 -v (反向) 和 -e (模式) 实现排除
        pattern = "|".join(self.keywords)
        return ["-v", "-e", pattern]
```

### 示例 2: 渲染图层 (高亮)

```python
# backend/loglayer/builtin/error_highlight.py
import re
from loglayer.ui import ColorInput
from loglayer.core import RenderingLayer

class ErrorHighlightLayer(RenderingLayer):
    """错误高亮图层"""
    display_name = "错误高亮"
    description = "高亮显示错误日志"
    icon = "highlight"
    
    inputs = [
        ColorInput("errorColor", "错误颜色", value="#ff4444"),
        ColorInput("warnColor", "警告颜色", value="#ffaa00")
    ]
    
    def highlight_line(self, content):
        """返回高亮区域列表"""
        highlights = []
        
        # 高亮 ERROR
        for match in re.finditer(r'\bERROR\b', content, re.IGNORECASE):
            highlights.append({
                "start": match.start(),
                "end": match.end(),
                "color": self.errorColor,
                "bold": True
            })
        
        # 高亮 WARN
        for match in re.finditer(r'\bWARN\b', content, re.IGNORECASE):
            highlights.append({
                "start": match.start(),
                "end": match.end(),
                "color": self.warnColor,
                "bold": False
            })
        
        return highlights
```

### 示例 3: 转换图层 (脱敏)

```python
# backend/loglayer/builtin/mask_transform.py
import re
from loglayer.ui import BoolInput
from loglayer.core import TransformLayer, ProcessedLine

class MaskTransformLayer(TransformLayer):
    """数据脱敏图层"""
    display_name = "数据脱敏"
    description = "脱敏手机号、邮箱等敏感信息"
    icon = "replace"
    
    inputs = [
        BoolInput("maskPhone", "脱敏手机号", value=True),
        BoolInput("maskEmail", "脱敏邮箱", value=True)
    ]
    
    def process_line(self, content):
        masked = content
        
        if self.maskPhone:
            # 脱敏手机号: 138****1234
            masked = re.sub(r'1[3-9]\d(\d{4})(\d{4})', r'1***\1\2', masked)
        
        if self.maskEmail:
            # 脱敏邮箱: t***@example.com
            masked = re.sub(r'(\w)(\w+)@', r'\1***@', masked)
        
        return ProcessedLine(content=masked)
```

---

## 调试技巧

1. **查看所有可用图层**: 访问 `/api/layers/registry` API
2. **日志输出**: 使用 `print()` 在图层方法中添加调试信息
3. **测试 ripgrep**: 在命令行手动测试 `rg` 参数

```bash
# 测试 ripgrep 参数
rg -i -e "ERROR" -v test.log
```

---

## 标准插件开发

新插件使用 `loglayer.plugin.json` manifest 和 `loglayer.plugins` entry point，
通过 `RegistryFacade` 注册能力。支持四类能力：`FILTER` 和 `TRANSFORM` 在后端
流水线运行，`RENDERING` 使用应用内静态 renderer，`UIWidget` 只能使用
`sidebar`、`inspector`、`statusbar`、`editor_toolbar` 固定槽位。

外部插件必须声明 `id`、`name`、`version`、`api`、`entry` 和 `capabilities`：

```json
{
  "id": "acme.redaction",
  "name": "Redaction",
  "version": "1.0.0",
  "api": ">=1.0,<2.0",
  "entry": "plugin:plugin",
  "capabilities": [
    {"id": "mask", "type": "TRANSFORM", "version": "1.0.0"}
  ]
}
```

插件包可以在 `pyproject.toml` 中声明：

```toml
[project.entry-points."loglayer.plugins"]
redaction = "acme_redaction.plugin:plugin"
```

源码开发使用 `pip install -e .`；Frozen onedir 应用从可执行文件同级的
`plugins/` 目录加载受信任插件，不依赖当前工作目录。插件只有一种格式：
manifest（`loglayer.plugin.json`）+ 标准 Hook。最小模板见
`templates/loglayer-plugin/`，完整示例见 `examples/plugins/demo-plugin/`。

插件运行在应用进程内，拥有该进程的文件、网络和环境变量权限。本版本不提供
沙箱或权限隔离，也不支持任意 React、JavaScript 或远程前端模块加载。

---

## 相关文件

| 文件 | 用途 |
|------|------|
| `backend/loglayer/core.py` | 图层基类定义 |
| `backend/loglayer/ui.py` | UI 组件定义 |
| `backend/loglayer/registry.py` | 图层注册逻辑 |
| `frontend/src/components/LayersPanel.tsx` | 图层管理 UI |
