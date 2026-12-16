# Design

## Context

参见 `proposal.md - Why`。上一步 `design-system-foundation` 已完成主题 Token 与对比度基础；本步只处理字号下限与中文字体栈，不改动组件结构、间距或日志字号设置。当前源码共 179 处 `text-[Npx]`（N < 12），集中在辅助标签、快捷键、徽标与紧凑控件。

## Goals / Non-Goals

**Goals:**
- 消除所有 < 11px 的硬编码字号，保持原有相对层级：8/9/10px → 11px，11px → 12px。
- 为全局字体栈补齐中文回退，不改拉丁优先顺序。
- 用静态契约测试锁定字号下限与字体栈。

**Non-Goals:**
- 不引入新的字号 Token 命名体系或替换 Tailwind 默认 `text-xs`/`text-sm`。
- 不调整行高、间距、组件尺寸或日志查看器的可配置字号范围（仍为 10–24px）。
- 不做浅色主题硬编码色收敛与弹窗可访问性改造（后续步骤）。

## Decisions

1. **按档位机械替换，而非全部拉平到 12px**
   - 8/9/10px → 11px，11px → 12px，现有 12px 保持不变。
   - 理由：一次全拉到 12px 会让原本 8/9px 的徽标/快捷键与 11px 标签失去层级，且对固定高度控件布局冲击更大；分两档可在消除过小字的同时保留微标签层级。
   - 备选：全部替换为 Tailwind `text-xs`（12px）——会引入 16px 行高改变并放大固定高度布局风险；仅提升最小值到 10px——改善不明显。均未采用。

2. **替换为 `text-[11px]` / `text-[12px]` 保持行高继承**
   - 理由：原任意字号工具类不强制写 line-height，替换后继承行为不变，降低紧凑控件溢出风险；后续若建立完整字阶 Token 再统一收敛。

3. **中文字体按平台常见字形顺序追加在拉丁系统字体之后**
   - `-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", "Noto Sans SC", Helvetica, Arial, sans-serif`
   - 理由：拉丁字符仍优先使用系统 UI 字体，中文字符回退到系统中文黑体，覆盖 macOS/Windows/Linux；不引入网络字体或新依赖。

4. **静态源码契约测试**
   - 扫描非测试 TS/TSX 的 `text-[Npx]` 并解析字体声明块，验证字号下限与中文回退存在；无需启动浏览器，执行快。

## Risks / Trade-offs

- [11px/12px 替换后紧凑布局可能轻微增高或换行] → 替换不改变行高；运行全量前端单测与构建验证，必要时对具体溢出控件微调（本步不做额外布局改动）。
- [源码中动态拼接的字号可能绕过静态正则] → 扫描已覆盖当前全部静态工具类；运行时动态字号由后续组件审查覆盖。
- [Linux 无中文字体时回退到 sans-serif] → `Noto Sans SC` 提供常见 Linux 回退，最终仍有系统 sans-serif 兜底。

## Migration Plan

1. 先写 `typography.test.ts` 并运行确认失败（红）。
2. 用脚本批量替换非测试源码中的字号工具类并更新 `index.css` 字体栈。
3. 运行目标测试、全量 `npm test`、类型检查、lint、格式检查与构建。
4. 回滚简单：纯样式类与字体声明改动。
