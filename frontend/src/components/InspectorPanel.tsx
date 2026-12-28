import React, { useState, useRef } from 'react';
import { useGlobalDrag } from '../hooks/useGlobalDrag';
import { LogLayer, LayerType, LayerPreset } from '../types';
import { STORAGE_KEYS, readJson, writeJson } from '../utils/storage';
import { LayersPanel } from './LayersPanel';
import { InspectorFileHeader } from './InspectorFileHeader';
import { InspectorBookmarks } from './InspectorBookmarks';
import { InspectorJsonFields } from './InspectorJsonFields';
import { DynamicForm } from './DynamicUI/DynamicForm';
import { useLayerRegistry } from '../hooks/useLayerRegistry';
import { AddLayerMenu } from './inspector/AddLayerMenu';
import { SavePresetPopover } from './inspector/SavePresetPopover';
import { FileData } from '../hooks/useFileManagement';
import { getLayerConfigIssues } from '../utils/layerValidation';
import { handleActivationKey } from '../utils/keyboard';

interface InspectorPanelProps {
  // 文件
  activeFile: FileData | undefined;

  // 图层
  layers: LogLayer[];
  selectedLayerId: string | null;
  setSelectedLayerId: (id: string | null) => void;
  layerStats: Record<string, { count: number; distribution: number[] }>;
  onLayerRemove: (id: string) => void;
  onLayerToggle: (id: string) => void;
  onLayerUpdate: (id: string, update: Partial<LogLayer>) => void;
  onLayerDrop: (
    draggedId: string,
    targetId: string | null,
    position: 'inside' | 'before' | 'after',
  ) => void;
  onAddLayer: (type: LayerType, initialConfig?: Record<string, unknown>) => void;
  onJumpToLine: (idx: number) => void;

  // 撤销/重做
  canUndo: boolean;
  canRedo: boolean;
  onUndo: () => void;
  onRedo: () => void;

  // 预设
  presets: LayerPreset[];
  onPresetApply: (preset: LayerPreset) => void;
  onPresetDelete: (id: string) => void;
  onSavePresetWithName: (name: string) => void;
  saveStatus: 'idle' | 'saved';

  // 书签
  bookmarks: Record<number, string>;
  bookmarkPreviews: Record<number, string>;
  danglingBookmarks?: Record<number, boolean>;
  onToggleBookmark: (lineIndex: number) => void;
  onClearBookmarks: () => void;
  onJumpToBookmark: (idx: number) => void;
}

type InspectorSection = 'layers' | 'bookmarks';

const CONFIG_HEIGHT_DEFAULT = 320;
const CONFIG_HEIGHT_MIN = 160;
const CONFIG_HEIGHT_MAX = 640;
const CONFIG_HEIGHT_STEP = 16;
const CONFIG_MIN_REST_HEIGHT = 120;

/** localStorage 外部输入：仅接受有限数字并收敛到合法范围，其余回退默认高度。 */
function normalizeConfigHeight(raw: unknown): number {
  if (typeof raw !== 'number' || !Number.isFinite(raw)) return CONFIG_HEIGHT_DEFAULT;
  return Math.round(Math.min(CONFIG_HEIGHT_MAX, Math.max(CONFIG_HEIGHT_MIN, raw)));
}

/** JSON 字段过滤/高亮条件归一化 key，用于重复点击时复用等价图层。 */
function jsonConditionKey(type: LayerType, config?: Record<string, unknown>): string {
  const field = typeof config?.field === 'string' ? config.field.trim() : '';
  const operator =
    typeof config?.operator === 'string' && config.operator ? config.operator : 'equals';
  const value = operator === 'exists' || config?.value == null ? '' : String(config.value);
  const ignoreCase = Boolean(config?.ignoreCase);
  return JSON.stringify([type, field, operator, value, ignoreCase]);
}

/** 判断事件目标是否处于可编辑控件内（输入态 Escape 不应触发取消选中图层）。 */
function isEditableTarget(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  if (!el || typeof el.closest !== 'function') return false;
  return Boolean(el.closest('input, textarea, select, [contenteditable="true"]'));
}

/** 折叠分区标题；定义为模块级组件，避免每次渲染重建类型导致 DOM 重挂载与焦点丢失。 */
const SectionHeader: React.FC<{
  title: string;
  count?: number;
  expanded: boolean;
  onToggle: () => void;
}> = ({ title, count, expanded, onToggle }) => (
  <div
    role="button"
    tabIndex={0}
    aria-expanded={expanded}
    className="flex items-center px-3 py-2 bg-header border-b border-theme-subtle cursor-pointer hover:bg-theme-elevated select-none shrink-0"
    onClick={onToggle}
    onKeyDown={(e) => handleActivationKey(e, onToggle)}
  >
    <svg
      className={`w-3 h-3 mr-2 transition-transform ${expanded ? 'rotate-90' : ''}`}
      fill="currentColor"
      viewBox="0 0 20 20"
      aria-hidden="true"
    >
      <path
        fillRule="evenodd"
        d="M7.293 14.707a1 1 0 010-1.414L10.586 10 7.293 6.707a1 1 0 011.414-1.414l4 4a1 1 0 010 1.414l-4 4a1 1 0 01-1.414 0z"
        clipRule="evenodd"
      />
    </svg>
    <span className="text-[11px] uppercase font-black tracking-wider opacity-60">{title}</span>
    {count !== undefined && (
      <span className="ml-2 text-[11px] bg-theme-elevated px-1.5 py-0.5 rounded text-theme-muted font-mono border border-theme-subtle">
        {count}
      </span>
    )}
  </div>
);

export const InspectorPanel: React.FC<InspectorPanelProps> = ({
  activeFile,
  layers,
  selectedLayerId,
  setSelectedLayerId,
  layerStats,
  onLayerRemove,
  onLayerToggle,
  onLayerUpdate,
  onLayerDrop,
  onAddLayer,
  onJumpToLine,
  canUndo,
  canRedo,
  onUndo,
  onRedo,
  presets,
  onPresetApply,
  onPresetDelete,
  onSavePresetWithName,
  saveStatus,
  bookmarks,
  bookmarkPreviews,
  danglingBookmarks = {},
  onToggleBookmark,
  onClearBookmarks,
  onJumpToBookmark,
}) => {
  const { startDrag } = useGlobalDrag();

  // 各折叠区状态（正向布尔：true=展开；默认图层展开、书签折叠）
  const [expandedSections, setExpandedSections] = useState<Record<InspectorSection, boolean>>({
    layers: true,
    bookmarks: false,
  });

  // 添加图层下拉菜单状态（rect 在打开时读取，菜单组件自行处理外部关闭）
  const [addMenuRect, setAddMenuRect] = useState<{
    top: number;
    bottom: number;
    right: number;
  } | null>(null);
  const addButtonRef = useRef<HTMLDivElement>(null);

  // 保存为预设命名浮层状态
  const [isSaveOpen, setIsSaveOpen] = useState(false);

  // 配置区高度：默认稳定不跳动，用户可拖拽/键盘调整并持久化
  const panelContainerRef = useRef<HTMLDivElement>(null);
  const [configHeight, setConfigHeight] = useState(() =>
    readJson(STORAGE_KEYS.inspectorConfigHeight, normalizeConfigHeight, CONFIG_HEIGHT_DEFAULT),
  );

  const maxConfigHeight = () => {
    const containerHeight = panelContainerRef.current?.clientHeight ?? 0;
    if (containerHeight <= 0) return CONFIG_HEIGHT_MAX;
    return Math.min(
      CONFIG_HEIGHT_MAX,
      Math.max(CONFIG_HEIGHT_MIN, containerHeight - CONFIG_MIN_REST_HEIGHT),
    );
  };

  const commitConfigHeight = (next: number) => {
    const clamped = normalizeConfigHeight(Math.min(maxConfigHeight(), next));
    setConfigHeight(clamped);
    writeJson(STORAGE_KEYS.inspectorConfigHeight, clamped);
  };

  const { registry } = useLayerRegistry();

  // 过滤系统托管图层
  const visibleLayers = layers.filter((l) => !l.isSystemManaged);
  const selectedLayer = selectedLayerId ? layers.find((l) => l.id === selectedLayerId) : null;
  const selectedLayerIssues = selectedLayer
    ? getLayerConfigIssues(selectedLayer.type, selectedLayer.config)
    : [];
  const isJsonFieldLayer =
    selectedLayer?.type === LayerType.JSON_FIELD ||
    selectedLayer?.type === LayerType.JSON_FIELD_HIGHLIGHT;
  const showJsonLinesWarning = isJsonFieldLayer && activeFile?.jsonLines !== true;

  // JSON 字段/候选值入口去重：已有等价层则选中并启用，避免重复点击堆叠同配置图层。
  const handleAddJsonLayer = (type: LayerType, config: Record<string, unknown>) => {
    const key = jsonConditionKey(type, config);
    const existing = layers.find(
      (layer) =>
        !layer.isSystemManaged &&
        layer.type === type &&
        jsonConditionKey(layer.type, layer.config) === key,
    );
    if (!existing) {
      onAddLayer(type, config);
      return;
    }
    if (!existing.enabled) {
      onLayerUpdate(existing.id, { enabled: true });
    }
    if (existing.groupId) {
      const parent = layers.find((layer) => layer.id === existing.groupId);
      if (parent && !parent.enabled) {
        onLayerUpdate(parent.id, { enabled: true });
      }
    }
    setSelectedLayerId(existing.id);
  };

  const toggleSection = (section: InspectorSection) => {
    setExpandedSections((prev) => ({ ...prev, [section]: !prev[section] }));
  };

  const toggleAddMenu = () => {
    if (addMenuRect) {
      setAddMenuRect(null);
      return;
    }
    const rect = addButtonRef.current?.getBoundingClientRect();
    if (!rect) return;
    setAddMenuRect({ top: rect.top, bottom: rect.bottom, right: rect.right });
  };

  if (!activeFile) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center gap-3 px-6 text-center select-none">
        <div className="w-10 h-10 rounded-lg border border-theme-subtle bg-theme-elevated flex items-center justify-center text-theme-muted">
          <svg className="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth="1.5"
              d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z"
            />
          </svg>
        </div>
        <div>
          <p className="text-xs font-medium text-theme-secondary">未打开文件</p>
          <p className="text-[12px] text-theme-muted mt-1 leading-relaxed">
            打开日志文件后，这里会显示文件栏、图层和书签。
          </p>
        </div>
      </div>
    );
  }

  const handleConfigResizeStart = (e: React.MouseEvent) => {
    e.preventDefault();
    const startY = e.clientY;
    const startHeight = configHeight;
    let lastY = startY;
    startDrag(
      document,
      (moveEvent) => {
        lastY = moveEvent.clientY;
        const next = startHeight + (lastY - startY);
        setConfigHeight(normalizeConfigHeight(Math.min(maxConfigHeight(), next)));
      },
      () => commitConfigHeight(startHeight + (lastY - startY)),
    );
  };

  return (
    <div
      ref={panelContainerRef}
      className="flex-1 flex flex-col overflow-hidden"
      onKeyDown={(e) => {
        if (!selectedLayerId || e.key !== 'Escape') return;
        if (e.defaultPrevented || isEditableTarget(e.target)) return;
        e.stopPropagation();
        setSelectedLayerId(null);
      }}
    >
      <InspectorFileHeader activeFile={activeFile} />
      {/* 1. 属性区（仅图层配置）：未选中→空态提示；选中→配置表单。区域高度稳定不跳动，可拖拽调整 */}
      <div
        data-testid="inspector-config-pane"
        className="shrink-0 overflow-y-auto custom-scrollbar"
        style={{
          height: `${configHeight}px`,
          maxHeight: `calc(100% - ${CONFIG_MIN_REST_HEIGHT}px)`,
        }}
      >
        {selectedLayer && registry[selectedLayer.type] ? (
          <div className="px-3 py-2.5 space-y-2.5 bg-theme-elevated select-none">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11px] uppercase font-black tracking-wider opacity-60 truncate">
                图层配置 · {selectedLayer.name}
              </span>
              <button
                onClick={() => setSelectedLayerId(null)}
                className="p-1 text-theme-muted hover:text-theme-primary hover:bg-theme-elevated rounded transition-colors shrink-0"
                title="关闭配置"
              >
                <svg className="w-3 h-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeWidth="2.5"
                    d="M6 18L18 6M6 6l12 12"
                  />
                </svg>
              </button>
            </div>
            {showJsonLinesWarning && (
              <div
                role="note"
                data-testid="json-lines-format-warning"
                className="rounded border border-theme-warning/40 bg-theme-warning/10 px-2 py-1.5 text-[11px] leading-snug text-theme-warning space-y-1"
              >
                <div className="font-medium">当前文件不是 JSON Lines 格式</div>
                <p>
                  JSON 字段过滤只匹配每行一个完整 JSON 对象的行；多行格式化 JSON
                  或纯文本行不会匹配。
                </p>
                <code className="block font-mono text-[11px] bg-theme-base/40 rounded px-1 py-0.5 break-all">
                  jq -c . input.json &gt; output.jsonl
                </code>
              </div>
            )}
            {selectedLayerIssues.length > 0 && (
              <div
                role="status"
                data-testid="layer-config-issues"
                className="rounded border border-theme-warning/40 bg-theme-warning/10 px-2 py-1.5 text-[11px] leading-snug text-theme-warning"
              >
                <div className="font-medium mb-0.5">配置提示</div>
                <ul className="list-disc pl-4 space-y-0.5">
                  {selectedLayerIssues.map((issue) => (
                    <li key={issue}>{issue}</li>
                  ))}
                </ul>
              </div>
            )}
            <DynamicForm
              registryEntry={registry[selectedLayer.type]}
              config={selectedLayer.config ?? {}}
              fileId={activeFile.id}
              autoFocusQuery={true}
              onUpdate={(cfg: any) =>
                onLayerUpdate(selectedLayer.id, { config: { ...selectedLayer.config, ...cfg } })
              }
            />
          </div>
        ) : (
          <div
            data-testid="inspector-config-empty"
            className="h-full px-4 flex flex-col items-center justify-center gap-1.5 text-center select-none"
          >
            <span className="text-xs text-theme-secondary">未选中图层</span>
            <span className="text-[11px] text-theme-muted leading-relaxed">
              在上方图层列表中选择一个图层，查看或编辑其配置。
            </span>
          </div>
        )}
      </div>

      {/* 配置区高度分隔条（稳定边界 + 用户可调，避免切换图层时鼠标漂移） */}
      <div
        role="separator"
        aria-orientation="horizontal"
        aria-label="调整图层配置区高度"
        aria-valuenow={configHeight}
        aria-valuemin={CONFIG_HEIGHT_MIN}
        aria-valuemax={CONFIG_HEIGHT_MAX}
        tabIndex={0}
        title="拖拽调整配置区高度（双击复位）"
        onMouseDown={handleConfigResizeStart}
        onDoubleClick={() => commitConfigHeight(CONFIG_HEIGHT_DEFAULT)}
        onKeyDown={(e) => {
          if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return;
          e.preventDefault();
          const delta = e.key === 'ArrowDown' ? CONFIG_HEIGHT_STEP : -CONFIG_HEIGHT_STEP;
          commitConfigHeight(configHeight + delta);
        }}
        className="shrink-0 h-1.5 cursor-row-resize flex items-center justify-center bg-theme-surface hover:bg-theme-accent/20 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-theme-accent transition-colors border-b border-theme-subtle"
      >
        <div className="w-8 h-0.5 rounded-full bg-theme-subtle" />
      </div>

      {/* 可滚动区域：JSON 字段 / 图层 / 书签 */}
      <div className="flex-1 overflow-y-auto custom-scrollbar bg-theme-surface min-h-0">
        {activeFile.jsonLines &&
          activeFile.jsonFieldPaths &&
          activeFile.jsonFieldPaths.length > 0 && (
            <InspectorJsonFields
              fieldPaths={activeFile.jsonFieldPaths}
              fieldValues={activeFile.jsonFieldValues}
              onSelectField={(path) =>
                handleAddJsonLayer(LayerType.JSON_FIELD, { field: path, operator: 'exists' })
              }
              onHighlightField={(path) =>
                handleAddJsonLayer(LayerType.JSON_FIELD_HIGHLIGHT, {
                  field: path,
                  operator: 'exists',
                })
              }
              onSelectFieldValue={(path, value) =>
                handleAddJsonLayer(LayerType.JSON_FIELD, {
                  field: path,
                  operator: 'equals',
                  value,
                })
              }
            />
          )}

        {/* 2. 图层区（默认展开） */}
        <div className="border-b border-theme-subtle">
          <SectionHeader
            title="图层"
            count={visibleLayers.length}
            expanded={expandedSections.layers}
            onToggle={() => toggleSection('layers')}
          />
          {expandedSections.layers && (
            <div className="relative">
              {/* 工具栏：撤销/重做 + 添加图层 + 保存为预设 */}
              <div className="shrink-0 p-2 bg-theme-elevated border-b border-theme-subtle flex flex-wrap gap-1 items-center">
                <button
                  onClick={onUndo}
                  disabled={!canUndo}
                  className={`w-6 h-6 flex items-center justify-center rounded ${canUndo ? 'hover:bg-theme-elevated text-theme-primary' : 'opacity-30 cursor-not-allowed text-theme-muted'}`}
                  title="撤销 (Ctrl+Z)"
                >
                  <svg
                    className="w-3.5 h-3.5"
                    fill="none"
                    stroke="currentColor"
                    viewBox="0 0 24 24"
                  >
                    <path
                      strokeLinecap="round"
                      strokeLinejoin="round"
                      strokeWidth="2.5"
                      d="M3 10h10a8 8 0 018 8v2M3 10l6 6m-6-6l6-6"
                    />
                  </svg>
                </button>
                <button
                  onClick={onRedo}
                  disabled={!canRedo}
                  className={`w-6 h-6 flex items-center justify-center rounded ${canRedo ? 'hover:bg-theme-elevated text-theme-primary' : 'opacity-30 cursor-not-allowed text-theme-muted'}`}
                  title="重做 (Ctrl+Y)"
                >
                  <svg
                    className="w-3.5 h-3.5"
                    fill="none"
                    stroke="currentColor"
                    viewBox="0 0 24 24"
                  >
                    <path
                      strokeLinecap="round"
                      strokeLinejoin="round"
                      strokeWidth="2.5"
                      d="M21 10H11a8 8 0 00-8 8v2M21 10l-6 6m6-6l-6-6"
                    />
                  </svg>
                </button>
                <div className="w-px h-4 bg-theme-subtle mx-0.5" />

                {/* 添加图层下拉 */}
                <div className="relative" ref={addButtonRef}>
                  <button
                    type="button"
                    onMouseDown={(e) => e.stopPropagation()}
                    onClick={(e) => {
                      e.stopPropagation();
                      toggleAddMenu();
                    }}
                    className={`w-6 h-6 flex items-center justify-center rounded transition-colors ${addMenuRect ? 'bg-theme-accent-strong text-white' : 'text-theme-primary hover:bg-theme-elevated'}`}
                    title="添加图层"
                    aria-label="添加图层"
                    aria-haspopup="menu"
                    aria-expanded={addMenuRect !== null}
                  >
                    <svg
                      className="w-3.5 h-3.5"
                      fill="none"
                      stroke="currentColor"
                      viewBox="0 0 24 24"
                    >
                      <path strokeWidth="3" d="M12 4v16m8-8H4" />
                    </svg>
                  </button>
                  {addMenuRect && (
                    <AddLayerMenu
                      anchorRect={addMenuRect}
                      registry={registry}
                      presets={presets}
                      onAddLayer={onAddLayer}
                      onApplyPreset={onPresetApply}
                      onDeletePreset={onPresetDelete}
                      onClose={() => setAddMenuRect(null)}
                    />
                  )}
                </div>

                {/* 新建分组 */}
                <button
                  type="button"
                  onClick={() => onAddLayer(LayerType.FOLDER)}
                  className="w-6 h-6 flex items-center justify-center rounded text-theme-primary hover:bg-theme-elevated transition-colors"
                  title="新建分组"
                >
                  <svg className="w-3.5 h-3.5" fill="currentColor" viewBox="0 0 20 20">
                    <path d="M2 6a2 2 0 012-2h5l2 2h5a2 2 0 012 2v6a2 2 0 01-2 2H4a2 2 0 01-2-2V6z" />
                  </svg>
                </button>

                <div className="flex-1" />

                {/* 保存为预设 */}
                <div className="relative">
                  <button
                    onClick={() => setIsSaveOpen(true)}
                    className={`w-6 h-6 flex items-center justify-center rounded transition-colors ${saveStatus === 'saved' ? 'text-theme-success' : 'text-theme-primary hover:bg-theme-elevated'}`}
                    title="保存为预设"
                  >
                    <svg
                      className="w-3.5 h-3.5"
                      fill="none"
                      stroke="currentColor"
                      viewBox="0 0 24 24"
                    >
                      <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        strokeWidth="2"
                        d="M8 7H5a2 2 0 00-2 2v9a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-3m-1 4l-3 3m0 0l-3-3m3 3V4"
                      />
                    </svg>
                  </button>

                  {/* 保存命名浮层 */}
                  {isSaveOpen && (
                    <SavePresetPopover
                      onConfirm={onSavePresetWithName}
                      onClose={() => setIsSaveOpen(false)}
                    />
                  )}
                </div>
              </div>

              {/* LayersPanel 原样复用（DOM 结构/类名不变） */}
              <LayersPanel
                layers={visibleLayers}
                stats={layerStats}
                selectedId={selectedLayerId}
                fileId={activeFile.id}
                onSelect={setSelectedLayerId}
                onDrop={onLayerDrop}
                onRemove={onLayerRemove}
                onToggle={onLayerToggle}
                onUpdate={onLayerUpdate}
                onJumpToLine={onJumpToLine}
                isReadOnly={false}
              />
            </div>
          )}
        </div>

        {/* 3. 书签区（默认折叠） */}
        <div className="border-b border-theme-subtle">
          <div className="flex items-center px-3 py-2 bg-header hover:bg-theme-elevated select-none shrink-0">
            <div
              role="button"
              tabIndex={0}
              aria-expanded={expandedSections.bookmarks}
              className="flex items-center flex-1 min-w-0 cursor-pointer"
              onClick={() => toggleSection('bookmarks')}
              onKeyDown={(e) => handleActivationKey(e, () => toggleSection('bookmarks'))}
            >
              <svg
                className={`w-3 h-3 mr-2 transition-transform ${expandedSections.bookmarks ? 'rotate-90' : ''}`}
                fill="currentColor"
                viewBox="0 0 20 20"
                aria-hidden="true"
              >
                <path
                  fillRule="evenodd"
                  d="M7.293 14.707a1 1 0 010-1.414L10.586 10 7.293 6.707a1 1 0 011.414-1.414l4 4a1 1 0 010 1.414l-4 4a1 1 0 01-1.414 0z"
                  clipRule="evenodd"
                />
              </svg>
              <span className="text-[11px] uppercase font-black tracking-wider opacity-60">
                书签
              </span>
              <span className="ml-2 text-[11px] bg-theme-elevated px-1.5 py-0.5 rounded text-theme-muted font-mono border border-theme-subtle">
                {Object.keys(bookmarks).length}
              </span>
            </div>
            {Object.keys(bookmarks).length > 0 && (
              <button
                type="button"
                onClick={onClearBookmarks}
                className="ml-auto text-[11px] text-theme-muted hover:text-theme-danger transition-colors"
              >
                清除全部
              </button>
            )}
          </div>
          {expandedSections.bookmarks && (
            <InspectorBookmarks
              bookmarks={bookmarks}
              previews={bookmarkPreviews}
              danglingBookmarks={danglingBookmarks}
              onToggleBookmark={onToggleBookmark}
              onClearBookmarks={onClearBookmarks}
              onJumpToBookmark={onJumpToBookmark}
            />
          )}
        </div>
      </div>
    </div>
  );
};
