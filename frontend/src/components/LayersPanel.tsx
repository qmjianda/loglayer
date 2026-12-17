import React, { useState, useCallback, useRef, useEffect, useMemo } from 'react';
import { LogLayer, LayerType } from '../types';
import { useLayerRegistry } from '../hooks/useLayerRegistry';
import { getLayerConfigIssues } from '../utils/layerValidation';
import { buildLayersById, isLayerEffectivelyEnabled } from '../utils/layerEnabled';

interface LayersPanelProps {
  layers: LogLayer[];
  stats: Record<string, { count: number; distribution: number[] }>;
  selectedId: string | null;
  onSelect: (id: string | null) => void;
  onRemove: (id: string) => void;
  onToggle: (id: string) => void;
  onUpdate: (id: string, update: any) => void;
  onDrop: (
    draggedId: string,
    targetId: string | null,
    position: 'inside' | 'before' | 'after',
  ) => void;
  onJumpToLine?: (index: number) => void;
  isReadOnly?: boolean;
  fileId?: string | null;
}

export const LayersPanel: React.FC<LayersPanelProps> = ({
  layers,
  stats,
  selectedId,
  onSelect,
  onRemove,
  onToggle,
  onUpdate,
  onDrop,
  isReadOnly = false,
  fileId,
}) => {
  const [dragOverId, setDragOverId] = useState<string | null>(null);
  const [draggedLayerId, setDraggedLayerId] = useState<string | null>(null);
  const [dropPosition, setDropPosition] = useState<'inside' | 'before' | 'after' | null>(null);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [isInputActive, setIsInputActive] = useState(false);
  const [editValue, setEditValue] = useState('');

  const { registry } = useLayerRegistry();
  const layersById = useMemo(() => buildLayersById(layers), [layers]);

  const handleDragStart = (e: React.DragEvent, id: string) => {
    // Only allow dragging from a specific handle or if not clicking on controls
    const target = e.target as HTMLElement;
    if (
      target.closest('.no-drag') ||
      target.tagName === 'INPUT' ||
      target.tagName === 'BUTTON' ||
      target.closest('button')
    ) {
      e.preventDefault();
      return;
    }

    setDraggedLayerId(id);
    (window as any).__draggedLayerId = id;

    e.dataTransfer.setData('layerId', id);
    e.dataTransfer.setData('text/plain', id);
    e.dataTransfer.effectAllowed = 'move';

    // Set a clear drag image if possible (optional but good for consistency)
    const currentTarget = e.currentTarget as HTMLElement;
    currentTarget.classList.add('dragging');
    e.dataTransfer.dropEffect = 'move';
  };

  const handleDragEnd = (e: React.DragEvent) => {
    (e.currentTarget as HTMLElement).classList.remove('dragging');
    setDragOverId(null);
    setDropPosition(null);
    setDraggedLayerId(null);
    (window as any).__draggedLayerId = null;
  };

  const handleDragOver = (e: React.DragEvent, id: string, type: LayerType) => {
    e.preventDefault(); // IMPORTANT: Required to allow drop
    e.stopPropagation(); // STOP BUBBLING to prevent the parent from resetting state
    e.dataTransfer.dropEffect = 'move';

    const draggedId = (window as any).__draggedLayerId || draggedLayerId;
    if (draggedId === id) return;

    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const y = e.clientY - rect.top;
    setDragOverId(id);

    if (type === LayerType.FOLDER) {
      if (y > rect.height * 0.25 && y < rect.height * 0.75) setDropPosition('inside');
      else if (y < rect.height / 2) setDropPosition('before');
      else setDropPosition('after');
    } else {
      if (y < rect.height / 2) setDropPosition('before');
      else setDropPosition('after');
    }
  };

  const handleDropLocal = (e: React.DragEvent, targetId: string) => {
    e.preventDefault();
    e.stopPropagation();
    if (isReadOnly) return;

    const draggedId =
      e.dataTransfer.getData('layerId') || (window as any).__draggedLayerId || draggedLayerId;

    if (draggedId && draggedId !== targetId && dropPosition) {
      onDrop(draggedId, targetId, dropPosition);
    }

    setDragOverId(null);
    setDropPosition(null);
    setDraggedLayerId(null);
    (window as any).__draggedLayerId = null;
  };

  const getLayerIcon = (layer: LogLayer, configColor: string | null) => {
    const entry = registry[layer.type];
    const iconKey = entry?.icon || 'default';

    const ICON_LIBRARY: Record<string, React.ReactNode> = {
      filter: (
        <svg
          className="w-3.5 h-3.5 text-current"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.5"
          viewBox="0 0 24 24"
        >
          <path d="M3 4h18l-7 9v6l-4 2V13L3 4z" />
        </svg>
      ),
      highlight: (
        <svg className="w-3.5 h-3.5 text-current" fill="currentColor" viewBox="0 0 24 24">
          <path d="M12 21a9 9 0 110-18 9 9 0 010 18z" />
        </svg>
      ),
      range: (
        <svg
          className="w-3.5 h-3.5 text-current"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.5"
          viewBox="0 0 24 24"
        >
          <path d="M7 8l-4 4 4 4M17 8l4 4-4 4M13 4l-2 16" />
        </svg>
      ),
      time: (
        <svg
          className="w-3.5 h-3.5 text-current"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.5"
          viewBox="0 0 24 24"
        >
          <path d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z" />
        </svg>
      ),
      transform: (
        <svg
          className="w-3.5 h-3.5 text-current"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.5"
          viewBox="0 0 24 24"
        >
          <path d="M4 4h16v16H4V4zm4 4h8v8H8V8z" />
        </svg>
      ),
      json: (
        <svg
          className="w-3.5 h-3.5 text-current"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          viewBox="0 0 24 24"
        >
          <path d="M8 3a2 2 0 00-2 2v3a2 2 0 01-2 2 2 2 0 012 2v3a2 2 0 002 2M16 3a2 2 0 012 2v3a2 2 0 002 2 2 2 0 00-2 2v3a2 2 0 01-2 2" />
        </svg>
      ),
      clock: (
        <svg
          className="w-3.5 h-3.5 text-current"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.5"
          viewBox="0 0 24 24"
        >
          <path d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z" />
        </svg>
      ),
      history: (
        <svg
          className="w-3.5 h-3.5 text-current"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.5"
          viewBox="0 0 24 24"
        >
          <path d="M3 12a9 9 0 109-9 9.75 9.75 0 00-6.74 2.74L3 8M3 3v5h5M12 7v5l4 2" />
        </svg>
      ),
      folder: (
        <svg className="w-4 h-4 text-theme-secondary" fill="currentColor" viewBox="0 0 20 20">
          <path d="M2 6a2 2 0 012-2h5l2 2h5a2 2 0 012 2v6a2 2 0 01-2 2H4a2 2 0 01-2-2V6z" />
        </svg>
      ),
      level: (
        <svg
          className="w-3.5 h-3.5 text-current"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.5"
          viewBox="0 0 24 24"
        >
          <path d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z" />
        </svg>
      ),
      rowtint: (
        <svg className="w-3.5 h-3.5 text-current" fill="currentColor" viewBox="0 0 24 24">
          <path d="M4 5h16v3H4V5zm0 5h16v3H4v-3zm0 5h16v3H4v-3z" />
        </svg>
      ),
      bookmark: (
        <svg className="w-3.5 h-3.5 text-current" fill="currentColor" viewBox="0 0 24 24">
          <path d="M17 3H7c-1.1 0-2 .9-2 2v16l7-3 7 3V5c0-1.1-.9-2-2-2z" />
        </svg>
      ),
      default: (
        <svg className="w-3.5 h-3.5 text-theme-muted" fill="currentColor" viewBox="0 0 24 24">
          <path d="M4 6h16M4 12h16M4 18h16" />
        </svg>
      ),
    };

    if (layer.type === LayerType.FOLDER) return ICON_LIBRARY.folder;
    return ICON_LIBRARY[iconKey] || ICON_LIBRARY.default;
  };

  const renderStatsBar = (layer: LogLayer) => {
    const distribution = stats[layer.id]?.distribution || [];
    if (distribution.length === 0) return null;
    return (
      <div className="flex h-1 gap-[1px] mt-0.5 opacity-60 px-4">
        {distribution.map((v, i) => (
          <div key={i} className="flex-1 bg-theme-accent/20 rounded-full overflow-hidden">
            <div className="h-full bg-theme-accent" style={{ width: `${v * 100}%` }} />
          </div>
        ))}
      </div>
    );
  };

  const renderLayerCard = (layer: LogLayer, depth: number = 0) => {
    const isSelected = selectedId === layer.id;
    const isDragOver = dragOverId === layer.id;
    const isFolder = layer.type === LayerType.FOLDER;
    const isEditing = editingId === layer.id;
    const effectivelyDisabled = !isLayerEffectivelyEnabled(layer, layersById);
    const layerCount = stats[layer.id]?.count || 0;
    const configColor = typeof layer.config?.color === 'string' ? layer.config.color : null;
    const matchPreview =
      typeof layer.config?.query === 'string'
        ? layer.config.query
        : typeof layer.config?.pattern === 'string'
          ? layer.config.pattern
          : null;
    const configIssues = isFolder ? [] : getLayerConfigIssues(layer.type, layer.config);

    const saveName = () => {
      if (editValue.trim() && editValue.trim() !== layer.name) {
        onUpdate(layer.id, { name: editValue.trim() });
      }
      setEditingId(null);
      setIsInputActive(false);
    };

    return (
      <div
        key={layer.id}
        data-testid={`layer-row-${layer.id}`}
        role="treeitem"
        aria-selected={isSelected}
        aria-level={depth + 1}
        aria-expanded={isFolder ? !layer.isCollapsed : undefined}
        tabIndex={0}
        draggable={!isEditing && !isInputActive && !isReadOnly}
        onDragStart={(e) => (isReadOnly ? e.preventDefault() : handleDragStart(e, layer.id))}
        onDragEnd={handleDragEnd}
        onDragOver={(e) => handleDragOver(e, layer.id, layer.type)}
        onDragLeave={(e) => {
          if (!e.currentTarget.contains(e.relatedTarget as Node)) {
            setDragOverId(null);
            setDropPosition(null);
          }
        }}
        onDrop={(e) => handleDropLocal(e, layer.id)}
        onKeyDown={(e) => {
          const target = e.target as HTMLElement;
          if (target.closest('input, textarea, select, button')) return;
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            if (isReadOnly) return;
            if (selectedId !== layer.id) {
              onSelect(layer.id);
              if (layer.isCollapsed) onUpdate(layer.id, { isCollapsed: false });
            }
          } else if (e.key === 'F2' && !isReadOnly) {
            e.preventDefault();
            setEditingId(layer.id);
            setEditValue(layer.name);
            setIsInputActive(true);
          }
        }}
        className={`layer-row flex flex-col border-b border-theme-subtle relative group transition-all duration-200 select-none overflow-hidden focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-theme-accent focus-visible:ring-inset
          ${isSelected ? 'bg-theme-elevated' : 'bg-theme-surface hover:bg-theme-elevated'}
          ${isDragOver && dropPosition === 'inside' ? 'bg-theme-accent/15 ring-2 ring-theme-accent/50 ring-inset' : ''}
          ${effectivelyDisabled ? 'opacity-40' : ''}`}
      >
        {/* Layer Header */}
        <div
          className="flex items-center min-h-[36px] px-2 space-x-1 relative"
          style={{ paddingLeft: `${depth * 14 + 4}px` }}
          onClick={(e) => {
            if (isReadOnly) return;
            const target = e.target as HTMLElement;
            if (
              target.tagName === 'INPUT' ||
              target.tagName === 'BUTTON' ||
              target.closest('button') ||
              target.closest('.no-drag')
            )
              return;

            if (selectedId !== layer.id) {
              onSelect(layer.id);
              if (layer.isCollapsed) onUpdate(layer.id, { isCollapsed: false });
            }
          }}
          onDoubleClick={() => {
            if (!isReadOnly) {
              setEditingId(layer.id);
              setEditValue(layer.name);
              setIsInputActive(true);
            }
          }}
        >
          {/* Collapse toggle arrow（仅文件夹；非文件夹属性区已固定，无需折叠） */}
          {isFolder && (
            <button
              type="button"
              className={`no-drag w-5 h-5 flex items-center justify-center shrink-0 text-theme-muted transition-transform cursor-pointer hover:text-theme-primary rounded focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-theme-accent
              ${layer.isCollapsed ? '-rotate-90' : ''}`}
              title={layer.isCollapsed ? '展开' : '折叠'}
              aria-label={layer.isCollapsed ? '展开分组' : '折叠分组'}
              onClick={(e) => {
                e.stopPropagation();
                onUpdate(layer.id, { isCollapsed: !layer.isCollapsed });
              }}
            >
              <svg className="w-3 h-3" fill="currentColor" viewBox="0 0 20 20">
                <path
                  fillRule="evenodd"
                  d="M5.293 7.293a1 1 0 011.414 0L10 10.586l3.293-3.293a1 1 0 111.414 1.414l-4 4a1 1 0 01-1.414 0l-4-4a1 1 0 010-1.414z"
                  clipRule="evenodd"
                />
              </svg>
            </button>
          )}

          {/* Drag Handle Icon (visible on hover) */}
          <div
            className="w-4 h-5 flex items-center justify-center shrink-0 cursor-grab active:cursor-grabbing text-theme-muted group-hover:text-theme-secondary transition-colors"
            title="拖拽排序"
            aria-hidden="true"
          >
            <svg className="w-3 h-3" fill="currentColor" viewBox="0 0 20 20">
              <path d="M7 7a1 1 0 100-2 1 1 0 000 2zm3 0a1 1 0 100-2 1 1 0 000 2zm3 0a1 1 0 100-2 1 1 0 000 2zm-6 4a1 1 0 100-2 1 1 0 000 2zm3 0a1 1 0 100-2 1 1 0 000 2zm3 0a1 1 0 100-2 1 1 0 000 2z" />
            </svg>
          </div>

          <div
            className="shrink-0 w-6 h-6 flex items-center justify-center"
            data-testid={`layer-color-${layer.id}`}
            style={configColor ? { color: configColor } : undefined}
          >
            {getLayerIcon(layer, configColor)}
          </div>

          {/* Name/Edit area */}
          <div className="flex-1 min-w-0 flex items-center">
            {isEditing ? (
              <input
                autoFocus
                className="no-drag w-full bg-theme-base border border-theme-accent text-[12px] px-1 rounded text-theme-primary h-6 outline-none shadow-[0_0_5px_rgba(59,130,246,0.3)]"
                aria-label="重命名图层"
                value={editValue}
                onChange={(e) => setEditValue(e.target.value)}
                onBlur={saveName}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') saveName();
                  if (e.key === 'Escape') {
                    e.preventDefault();
                    e.stopPropagation();
                    setEditingId(null);
                    setIsInputActive(false);
                  }
                }}
                onMouseDown={(e) => e.stopPropagation()}
              />
            ) : (
              <span
                className={`text-[12px] truncate leading-tight flex-1 ${isFolder ? 'font-bold text-theme-primary' : 'text-theme-secondary'} ${isSelected ? 'text-theme-primary' : ''}`}
              >
                {layer.name}
              </span>
            )}
            {!isFolder && matchPreview && (
              <span
                data-testid={`layer-preview-${layer.id}`}
                className="text-[11px] text-theme-muted truncate max-w-[90px] shrink ml-1.5 font-mono"
              >
                {matchPreview}
              </span>
            )}
            {!isFolder && configIssues.length > 0 && (
              <span
                data-testid={`layer-warning-${layer.id}`}
                title={configIssues.join('；')}
                aria-label={`图层配置提示：${configIssues.join('；')}`}
                className="ml-1 shrink-0 text-theme-warning flex items-center"
              >
                <svg
                  className="w-3 h-3"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="2"
                  viewBox="0 0 24 24"
                  aria-hidden="true"
                >
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    d="M12 9v4m0 3h.01M10.29 3.86L1.82 18a2 2 0 001.71 3h16.94a2 2 0 001.71-3L13.71 3.86a2 2 0 00-3.42 0z"
                  />
                </svg>
              </span>
            )}
            {!isFolder && layerCount > 0 && (
              <span className="text-[11px] bg-theme-elevated px-1.5 py-0.5 rounded text-theme-muted font-mono ml-2 shrink-0 border border-theme-subtle">
                {layerCount.toLocaleString()}
              </span>
            )}
          </div>

          {/* Actions */}
          {/* Actions - Visible on Hover OR if Selected */}
          <div className="no-drag flex items-center">
            <button
              onClick={(e) => {
                e.stopPropagation();
                setEditingId(layer.id);
                setEditValue(layer.name);
                setIsInputActive(true);
              }}
              className="p-1.5 text-theme-secondary hover:text-theme-accent-text hover:bg-theme-hover rounded transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-theme-accent"
              title="重命名"
              aria-label="重命名"
            >
              <svg className="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  strokeWidth="2"
                  d="M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z"
                />
              </svg>
            </button>
            <button
              onClick={(e) => {
                e.stopPropagation();
                onToggle(layer.id);
              }}
              className={`p-1.5 ${layer.enabled ? 'text-theme-accent' : 'text-theme-secondary'} hover:bg-theme-hover rounded focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-theme-accent`}
              title={layer.enabled ? '禁用' : '启用'}
              aria-label={layer.enabled ? '禁用' : '启用'}
            >
              <svg className="w-3.5 h-3.5" fill="currentColor" viewBox="0 0 24 24">
                <path d="M12 4.5C7 4.5 2.73 7.61 1 12c1.73 4.39 6 7.5 11 7.5s9.27-3.11 11-7.5c-1.73-4.39-6-7.5-11-7.5zM12 17c-2.76 0-5-2.24-5-5s2.24-5 5-5 5 2.24 5 5-2.24 5-5 5zm0-8c-1.66 0-3 1.34-3 3s1.34 3 3 3 3-1.34 3-3-1.34-3-3-3z" />
              </svg>
            </button>
            <button
              onClick={(e) => {
                e.stopPropagation();
                onRemove(layer.id);
              }}
              className="p-1.5 text-theme-secondary hover:text-theme-danger hover:bg-theme-danger/10 rounded transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-theme-accent"
              title="删除"
              aria-label="删除"
            >
              <svg className="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path
                  strokeWidth="2"
                  d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16"
                />
              </svg>
            </button>
          </div>
        </div>

        {/* Drop Indicators */}
        {isDragOver && dropPosition === 'before' && (
          <div className="absolute top-0 left-0 right-0 h-[2px] bg-theme-accent z-[100] pointer-events-none shadow-[0_0_5px_rgba(59,130,246,0.8)]" />
        )}
        {isDragOver && dropPosition === 'after' && (
          <div className="absolute bottom-0 left-0 right-0 h-[2px] bg-theme-accent z-[100] pointer-events-none shadow-[0_0_5px_rgba(59,130,246,0.8)]" />
        )}

        {/* Render stats bar at bottom of card */}
        {!isFolder && isSelected && renderStatsBar(layer)}
      </div>
    );
  };

  const renderRecursive = (parentId: string | undefined = undefined, depth: number = 0) => {
    return layers
      .filter((l) => l.groupId === parentId)
      .map((layer) => (
        <React.Fragment key={layer.id}>
          {renderLayerCard(layer, depth)}
          {layer.type === LayerType.FOLDER &&
            !layer.isCollapsed &&
            renderRecursive(layer.id, depth + 1)}
        </React.Fragment>
      ));
  };

  return (
    <div
      className="flex flex-col select-none"
      role="tree"
      aria-label="图层列表"
      onClick={(e) => {
        if (e.target === e.currentTarget) {
          onSelect(null);
        }
      }}
      onDragOver={(e) => {
        e.preventDefault();
        e.dataTransfer.dropEffect = 'move';
        if (dragOverId === null) {
          setDragOverId('root');
          setDropPosition('after');
        }
      }}
      onDrop={(e) => {
        if (isReadOnly) return;
        const draggedId = e.dataTransfer.getData('layerId') || (window as any).__draggedLayerId;
        if (draggedId) {
          onDrop(draggedId, null, 'after');
        }
        setDragOverId(null);
        setDropPosition(null);
      }}
    >
      {layers
        .filter((l) => l.groupId === undefined)
        .map((layer) => (
          <React.Fragment key={layer.id}>
            {renderLayerCard(layer, 0)}
            {layer.type === LayerType.FOLDER && !layer.isCollapsed && renderRecursive(layer.id, 1)}
          </React.Fragment>
        ))}

      {dragOverId === 'root' && (
        <div className="h-[2px] bg-theme-accent m-4 rounded-full animate-pulse shadow-[0_0_10px_rgba(59,130,246,0.8)]" />
      )}
    </div>
  );
};
