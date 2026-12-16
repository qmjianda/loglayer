import React, { useState, useRef } from 'react';
import { LogLayer, LayerType, LayerPreset, LogLevelStats } from '../types';
import { LayersPanel } from './LayersPanel';
import { InspectorSummary } from './InspectorSummary';
import { InspectorBookmarks } from './InspectorBookmarks';
import { InspectorJsonFields } from './InspectorJsonFields';
import { DynamicForm } from './DynamicUI/DynamicForm';
import { useLayerRegistry } from '../hooks/useLayerRegistry';
import { AddLayerMenu } from './inspector/AddLayerMenu';
import { SavePresetPopover } from './inspector/SavePresetPopover';
import { FileData } from '../hooks/useFileManagement';
import { getLayerConfigIssues } from '../utils/layerValidation';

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
  onToggleBookmark: (lineIndex: number) => void;
  onClearBookmarks: () => void;
  onJumpToBookmark: (idx: number) => void;

  // 统计摘要
  logLevelStats: LogLevelStats;
  activeLevels?: string[];
  onToggleLevel?: (level: string) => void;
  /** [perf-deepening] 统计拉取中（驱动 InspectorSummary 骨架屏） */
  statsLoading?: boolean;
}

type InspectorSection = 'layers' | 'bookmarks';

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
  onToggleBookmark,
  onClearBookmarks,
  onJumpToBookmark,
  logLevelStats,
  activeLevels,
  onToggleLevel,
  statsLoading,
}) => {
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

  const { registry } = useLayerRegistry();

  // 过滤系统托管图层
  const visibleLayers = layers.filter((l) => !l.isSystemManaged);
  const selectedLayer = selectedLayerId ? layers.find((l) => l.id === selectedLayerId) : null;
  const selectedLayerIssues = selectedLayer
    ? getLayerConfigIssues(selectedLayer.type, selectedLayer.config)
    : [];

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

  const SectionHeader: React.FC<{
    title: string;
    count?: number;
    section: InspectorSection;
    onToggle: () => void;
  }> = ({ title, count, section, onToggle }) => (
    <div
      className="flex items-center px-3 py-2 bg-header border-b border-theme-subtle cursor-pointer hover:bg-theme-elevated select-none shrink-0"
      onClick={onToggle}
    >
      <svg
        className={`w-3 h-3 mr-2 transition-transform ${expandedSections[section] ? '' : 'rotate-90'}`}
        fill="currentColor"
        viewBox="0 0 20 20"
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
            打开日志文件后，这里会显示摘要、图层、书签和级别统计。
          </p>
        </div>
      </div>
    );
  }

  return (
    <div className="flex-1 flex flex-col overflow-hidden">
      {/* 1. 属性区（两用）：未选中图层→文件摘要；选中图层→配置表单。固定高度防切换跳动 */}
      <div className="shrink-0 border-b border-theme-subtle overflow-y-auto custom-scrollbar h-56">
        {selectedLayer && registry[selectedLayer.type] ? (
          <div className="px-3 py-2.5 space-y-2.5 bg-theme-elevated select-none">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11px] uppercase font-black tracking-wider opacity-60 truncate">
                图层配置 · {selectedLayer.name}
              </span>
              <button
                onClick={() => setSelectedLayerId(null)}
                className="p-1 text-theme-muted hover:text-theme-primary hover:bg-theme-elevated rounded transition-colors shrink-0"
                title="关闭配置，显示文件摘要"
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
          <InspectorSummary
            activeFile={activeFile}
            logLevelStats={logLevelStats}
            activeLevels={activeLevels}
            onToggleLevel={onToggleLevel}
            loading={statsLoading}
          />
        )}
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
                onAddLayer(LayerType.JSON_FIELD, { field: path, operator: 'exists' })
              }
              onHighlightField={(path) =>
                onAddLayer(LayerType.JSON_FIELD_HIGHLIGHT, { field: path, operator: 'exists' })
              }
              onSelectFieldValue={(path, value) =>
                onAddLayer(LayerType.JSON_FIELD, {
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
            section="layers"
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
                    onMouseDown={(e) => {
                      e.stopPropagation();
                      toggleAddMenu();
                    }}
                    className={`w-6 h-6 flex items-center justify-center rounded transition-colors ${addMenuRect ? 'bg-theme-accent-strong text-white' : 'text-theme-primary hover:bg-theme-elevated'}`}
                    title="添加图层"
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
                  onMouseDown={(e) => {
                    e.stopPropagation();
                    onAddLayer(LayerType.FOLDER);
                  }}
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
          <div
            className="flex items-center px-3 py-2 bg-header border-b border-theme-subtle cursor-pointer hover:bg-theme-elevated select-none shrink-0"
            onClick={() => toggleSection('bookmarks')}
          >
            <svg
              className={`w-3 h-3 mr-2 transition-transform ${expandedSections.bookmarks ? '' : 'rotate-90'}`}
              fill="currentColor"
              viewBox="0 0 20 20"
            >
              <path
                fillRule="evenodd"
                d="M7.293 14.707a1 1 0 010-1.414L10.586 10 7.293 6.707a1 1 0 011.414-1.414l4 4a1 1 0 010 1.414l-4 4a1 1 0 01-1.414 0z"
                clipRule="evenodd"
              />
            </svg>
            <span className="text-[11px] uppercase font-black tracking-wider opacity-60">书签</span>
            <span className="ml-2 text-[11px] bg-theme-elevated px-1.5 py-0.5 rounded text-theme-muted font-mono border border-theme-subtle">
              {Object.keys(bookmarks).length}
            </span>
            {Object.keys(bookmarks).length > 0 && (
              <button
                onClick={(e) => {
                  e.stopPropagation();
                  onClearBookmarks();
                }}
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
