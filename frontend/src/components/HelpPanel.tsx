import React from 'react';
import { SHORTCUTS, formatShortcut } from '../constants/shortcuts';

const layerGroups = [
  {
    title: '处理图层',
    items: [
      ['过滤图层', '按文本或正则表达式过滤，可切换排除模式。'],
      [
        'JSON Lines 字段过滤',
        '按 JSON 字段路径和值筛选行（等于/包含/正则/存在/大于/小于）。仅支持每行一个完整 JSON 对象的 JSON Lines 文件，不支持多行格式化 JSON。',
      ],
      ['等级图层', '按 INFO、WARN、ERROR、DEBUG、TRACE、FATAL 等级过滤。'],
      ['范围图层', '只保留指定的起止行号。'],
      ['自定义时间范围', '按自定义时间正则与 strptime 格式筛选日志（起止留空表示不限）。'],
      ['时间范围过滤', '自动识别或按指定格式（ISO/标准/Unix）解析时间戳并筛选（起止留空不限）。'],
      ['相对时间过滤', '保留最近 N 分钟、小时或天的日志。'],
      [
        '替换图层',
        '按字面量或正则替换视图文本（支持大小写、整词开关与 $1 捕获引用），原文件不变。',
      ],
    ],
  },
  {
    title: '显示图层',
    items: [
      ['高亮图层', '为匹配文本设置颜色和不透明度。'],
      [
        'JSON Lines 字段高亮',
        '按 JSON 字段条件（含数值阈值与嵌套路径）给整行着色，保留上下文。仅支持 JSON Lines 文件。',
      ],
      ['行背景图层', '为匹配行设置背景色。'],
      ['书签标记', '书签由系统管理，可在行号区域添加并在右侧面板查看。'],
    ],
  },
];

const GuideCard: React.FC<{
  index: string;
  title: string;
  accent: string;
  children: React.ReactNode;
}> = ({ index, title, accent, children }) => (
  <section className="bg-theme-surface p-5 rounded-lg border border-theme-subtle">
    <h3 className={`text-sm font-bold ${accent} mb-3 flex items-center`}>
      <span className="w-6 h-6 rounded-md bg-theme-elevated flex items-center justify-center mr-2 text-xs">
        {index}
      </span>
      {title}
    </h3>
    <div className="text-xs text-theme-secondary space-y-2 leading-relaxed">{children}</div>
  </section>
);

export const HelpPanel: React.FC = () => {
  return (
    <div className="p-8 flex flex-col h-full overflow-y-auto custom-scrollbar bg-theme-base text-theme-primary select-text">
      <div className="max-w-4xl mx-auto w-full">
        <header className="mb-8 border-b border-theme-subtle pb-6">
          <h2 className="text-2xl font-black text-theme-accent-text mb-2 flex items-center tracking-tight">
            <svg className="w-8 h-8 mr-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path
                strokeWidth="2.5"
                d="M12 6.253v13m0-13C10.832 5.477 9.246 5 7.5 5S4.168 5.477 3 6.253v13C4.168 18.477 5.754 18 7.5 18s3.332.477 4.5 1.253m0-13C13.168 5.477 14.754 5 16.5 5c1.747 0 3.332.477 4.5 1.253v13C19.832 18 18.247 18 16.5 18c-1.746 0-3.332.477-4.5 1.253"
              />
            </svg>
            LogLayer 使用手册
          </h2>
          <p className="text-sm text-theme-secondary leading-relaxed">
            LogLayer v{__APP_VERSION__} 是运行在本机的浏览器日志分析工具。它通过索引、虚拟化渲染和
            ripgrep，帮助你浏览、搜索和标记大型日志文件；原始文件始终保持不变。
          </p>
        </header>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-6 mb-10">
          <GuideCard index="1" title="打开文件与工作区" accent="text-theme-accent-text">
            <p>
              在<strong className="text-theme-primary">工作区</strong>
              视图中打开文件或文件夹；也可以从系统文件管理器复制路径后，用“浏览并打开”定位。
            </p>
            <p>
              打开文件夹会建立工作区并列出其中的日志文件；文件不会全部自动加载，点击需要分析的文件即可打开。
            </p>
            <p>首次打开文件会建立行偏移索引，大文件可能需要等待；之后可复用工作区缓存。</p>
            <p>
              文件树支持右键打开、复制路径、刷新目录、关闭文件或从历史移除；行也可用 Enter/Space
              打开，用左右方向键展开或折叠文件夹。
            </p>
            <p>
              开启文件监视后，查看历史时不会被拉到末尾。开启“自动跟随”并停在末尾时，新日志会自动显示；
              “回到末尾”只跳转一次。截断或轮转会重建索引，文件暂不可读时会自动重试。
            </p>
          </GuideCard>

          <GuideCard index="2" title="搜索与定位" accent="text-theme-cyan">
            <p>
              <strong className="text-theme-primary">Ctrl/Cmd + F</strong>{' '}
              打开当前编辑面板的查找框，左侧
              <strong className="text-theme-primary">搜索</strong>视图提供当前文件的搜索结果列表。
            </p>
            <p>查找框支持“高亮”和“过滤”模式，并可切换正则、区分大小写、全字匹配。</p>
            <p>
              左侧搜索结果按需分页并虚拟滚动，命中文本会高亮；点击结果跳转，滚动到底部自动加载下一页。
            </p>
            <p>
              Ctrl/Cmd + G 会预填当前行并全选；直接输入新行号即可覆盖。JSON 行右键可选择“展开
              JSON”。Ctrl/Cmd + Shift + F 在工作区所有文件中搜索。
            </p>
          </GuideCard>

          <GuideCard index="3" title="图层分析" accent="text-theme-violet">
            <p>
              在右侧操作台点击<strong className="text-theme-primary">添加图层</strong>
              ，配置后可启用、禁用、拖拽排序，并使用撤销/重做。
            </p>
            <p>图层按顺序组合：处理图层改变可见内容，显示图层只改变视觉呈现。</p>
            <p>可将当前图层组合保存为预设，在其他文件上复用。</p>
            <p>
              按等级过滤可在“添加图层”中选择等级图层；编辑器上方的过滤条会汇总当前过滤条件并可逐项移除。
            </p>
          </GuideCard>

          <GuideCard index="4" title="书签与文件监视" accent="text-theme-warning">
            <p>
              点击日志行号区域添加书签；再次点击已有书签会打开注释浮层，可编辑备注或移除书签。右侧书签面板可跳转和清空书签。
            </p>
            <p>使用 F2 / Shift + F2 在书签之间移动，命令面板中的“导出书签”可保存 JSON。</p>
            <p>
              文件监视约每 1.2
              秒检查一次变化并增量读取追加内容；阅读历史时保留当前位置，开启“自动跟随”且位于底部时才自动滚动。截断或轮转会重建索引，文件暂不可读时保留上次结果并继续重试。
            </p>
          </GuideCard>

          <GuideCard index="5" title="分屏与复制" accent="text-theme-success">
            <p>
              右键日志标签页可向右/向下分屏、复制文件路径、关闭当前面板或其他面板；分屏布局会随工作区保存。
            </p>
            <p>选中日志文本后可复制选中内容；右键行菜单可复制整行。复制成功会在右下角显示提示。</p>
            <p>JSON 行右键可展开 JSON 树，节点支持键盘展开/折叠，悬停叶子值可复制原始值。</p>
            <p>使用 Ctrl/Cmd + = / - / 0 调整日志字体大小，或按 F1 从命令面板查找全部操作。</p>
            <p>
              命令面板可把当前过滤视图导出为 TXT/JSON/CSV；标签会显示监视/过滤状态，Ctrl/Cmd + Alt +
              T 可重新打开最近关闭的标签。侧栏“最近文件”跨工作区保留最近打开的日志。
            </p>
          </GuideCard>
        </div>

        <div className="space-y-8 pb-16">
          <section className="bg-theme-accent/10 border border-theme-accent/20 p-6 rounded-lg">
            <h3 className="text-sm font-black text-theme-accent-text mb-4 uppercase tracking-widest">
              内置图层
            </h3>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-x-8 gap-y-5 text-xs">
              {layerGroups.map((group) => (
                <div key={group.title}>
                  <h4 className="text-theme-primary font-semibold mb-2">{group.title}</h4>
                  <ul className="space-y-2 text-theme-secondary">
                    {group.items.map(([name, description]) => (
                      <li key={name}>
                        <strong className="text-theme-primary">{name}：</strong>
                        {description}
                      </li>
                    ))}
                  </ul>
                </div>
              ))}
            </div>
            <p className="text-[12px] text-theme-muted mt-5 border-t border-theme-subtle pt-4">
              图层只在视图和处理管线中生效，不会写回原始日志。受信任插件还可以向添加图层菜单和状态栏注册扩展能力。
            </p>
          </section>

          <section className="bg-theme-surface p-6 rounded-lg border border-theme-subtle">
            <h3 className="text-sm font-black text-theme-success mb-4 uppercase tracking-widest">
              工作区数据与设置
            </h3>
            <div className="text-xs text-theme-secondary space-y-3 leading-relaxed">
              <p>
                选择工作区后，文件历史、打开状态、图层、书签和编辑器布局会保存到工作区目录的
                <code className="text-theme-success mx-1">.loglayer/workspace.db</code>。
              </p>
              <p>
                行偏移索引缓存位于同目录的{' '}
                <code className="text-theme-success mx-1">.loglayer/cache.db</code>，可在设置的“高级
                → 缓存”中调整上限或清空。清空缓存不会删除工作区配置。
              </p>
              <p>
                设置面板可调整主题、字体、行高、行号、虚拟行号、标尺、空白字符、搜索默认选项、搜索历史上限、缓存大小和调试模式；虚拟滚动下自动换行暂不可用。
              </p>
            </div>
          </section>

          <section className="bg-theme-surface p-6 rounded-lg border border-theme-subtle">
            <h3 className="text-sm font-black text-theme-primary mb-4 uppercase tracking-widest">
              常用快捷键
            </h3>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-x-6 gap-y-2">
              {SHORTCUTS.map((shortcut) => (
                <div
                  key={shortcut.id}
                  className="bg-theme-base p-2.5 rounded border border-theme-subtle flex justify-between items-center gap-3"
                >
                  <span className="text-xs text-theme-secondary">{shortcut.description}</span>
                  <kbd className="shrink-0 text-[11px] font-mono bg-theme-elevated px-2 py-1 rounded text-theme-primary">
                    {formatShortcut(shortcut.keys)}
                  </kbd>
                </div>
              ))}
            </div>
            <p className="text-[12px] text-theme-muted mt-4">
              macOS 使用 Command；查找框内 Enter / Shift + Enter 可移动匹配项，Esc
              会先收起查找框，再清空搜索。
            </p>
          </section>

          <section className="bg-theme-surface p-6 rounded-lg border border-theme-subtle">
            <h3 className="text-sm font-black text-theme-warning mb-4 uppercase tracking-widest">
              服务与 API
            </h3>
            <div className="text-xs text-theme-secondary space-y-2 leading-relaxed">
              <p>
                LogLayer 由本地 FastAPI 服务和浏览器前端组成。默认地址为
                <code className="text-theme-warning mx-1">http://127.0.0.1:12345</code>
                ，开发前端地址为
                <code className="text-theme-warning mx-1">http://127.0.0.1:3000</code>。
              </p>
              <p>
                FastAPI 交互文档位于服务地址的{' '}
                <code className="text-theme-warning mx-1">/docs</code>
                ，备用文档位于
                <code className="text-theme-warning mx-1">/redoc</code>；实时信号使用
                <code className="text-theme-warning mx-1">/ws</code>。
              </p>
              <p className="text-theme-warning/80">
                默认服务只监听本机。使用 <code className="mx-1">--host 0.0.0.0</code>{' '}
                前请确认网络可信；可通过 <code className="mx-1">--token</code> 启用令牌鉴权、
                <code className="mx-1">--read-only</code> 进入只读模式、{' '}
                <code className="mx-1">--allowed-root</code>{' '}
                限制允许访问的目录（非回环监听未配置令牌时会自动生成访问令牌）。
              </p>
            </div>
          </section>

          <section className="bg-theme-surface p-6 rounded-lg border border-theme-subtle">
            <h3 className="text-sm font-black text-theme-danger mb-4 uppercase tracking-widest">
              性能与已知限制
            </h3>
            <ul className="text-xs text-theme-secondary space-y-2 leading-relaxed list-disc pl-5">
              <li>
                系统自动检测常见日志编码（UTF-8、UTF-16、GBK、GB18030
                等）；可在状态栏的编码控件中手动切换或恢复自动检测。
              </li>
              <li>
                JSON Lines 日志会自动识别，右侧操作台列出采样字段与最多 5
                个高频候选值：点击字段生成过滤配置、相邻按钮一键高亮，展开候选值点击可生成等于过滤；结构化渲染只处理可见行。仅支持单行
                JSON 对象，不包含完整 JSONPath、字段倒排索引或跨文件字段聚合。多行格式化 JSON
                无法按字段过滤，可先转换：
                <code className="text-theme-warning">jq -c . input.json &gt; output.jsonl</code>。
              </li>
              <li>
                视图使用虚拟化渲染，但完整行偏移索引仍会占用内存；文件越大，建议预留更多内存。
              </li>
              <li>
                搜索、过滤和等级匹配依赖 ripgrep。发布包自带对应平台二进制，源码运行需保留 bin
                目录或让 rg 在 PATH 中可用。
              </li>
              <li>打开文件夹不会自动载入所有文件；按需打开文件可以减少启动时的索引和内存压力。</li>
            </ul>
          </section>
        </div>

        <footer className="text-center pb-8 opacity-50">
          <div className="text-[11px] font-mono tracking-widest uppercase">
            LogLayer v{__APP_VERSION__} · 本地服务模式
          </div>
        </footer>
      </div>
    </div>
  );
};
