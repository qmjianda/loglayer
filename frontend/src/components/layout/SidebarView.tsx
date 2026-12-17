/**
 * SidebarView - 左侧边栏与视图切换区（refactor-app-orchestration）。
 *
 * 承载：Sidebar 按钮列 + 侧栏面板容器（资源管理器/搜索视图）+ 宽度拖拽 handle。
 * 从 App.tsx 提取，通过 props 契约接收数据与回调。
 */
import React from 'react';
import { Sidebar } from '../Sidebar';
import { UnifiedPanel } from '../UnifiedPanel';
import { SearchPanel } from '../SearchPanel';
import { SearchResultsPanel } from '../SearchResultsPanel';
import { WorkspaceSearchPanel } from '../WorkspaceSearchPanel';
import { PluginWidgetSlot } from '../PluginWidgetSlot';
import type { FileData } from '../../hooks/useFileManagement';
import type { SearchConfig, LogLayer } from '../../types';

const SIDEBAR_MIN_WIDTH = 200;
const SIDEBAR_MAX_WIDTH = 600;
const RESIZE_KEY_STEP = 16;

export interface SidebarViewProps {
  activeView: 'main' | 'search' | 'workspace' | 'help';
  /** 侧栏面板实际渲染的视图；help 打开时仍保留上一视图 */
  panelView: 'main' | 'search' | 'workspace';
  setActiveView: (v: 'main' | 'search' | 'workspace' | 'help') => void;
  sidebarWidth: number;
  setSidebarWidth: (w: number) => void;
  isMobile: boolean;
  workspaceRoot: { path: string; name: string } | null;
  files: FileData[];
  activeFileId: string | null;
  activeFile: FileData | undefined;
  searchConfig: SearchConfig;
  setSearchConfig: React.Dispatch<React.SetStateAction<SearchConfig>>;
  searchQuery: string;
  setSearchQuery: (q: string) => void;
  searchMatchCount: number;
  currentMatchNumber: number;
  /** 后端处理结果更新版本号（管线完成/文件加载），用于刷新搜索结果 hidden/内容 */
  pipelineRevision?: number;
  isWatching: boolean;
  hasNewContent: boolean;
  onToggleWatch: () => void;
  onOpenSettings: () => void;
  onOpenFileByPath: (path: string, name: string) => void;
  onOpen: () => void;
  onFileActivate: (fileId: string) => void;
  onFileRemove: (fileId: string) => void;
  onFileRemoveFromHistory: (fileId: string) => void;
  onFindNavigate: (direction: 'next' | 'prev') => void;
  onJumpToLine: (idx: number) => void;
  onJumpToRank: (rank: number) => Promise<number>;
  onWorkspaceResult: (path: string, line: number, query: string, config: SearchConfig) => void;
  recentFiles: import('../../hooks/useRecentFiles').RecentFile[];
  onOpenRecent: (path: string, name: string) => void;
  onRemoveRecent: (path: string) => void;
  onClearRecent: () => void;
}

export const SidebarView: React.FC<SidebarViewProps> = ({
  activeView,
  panelView,
  setActiveView,
  sidebarWidth,
  setSidebarWidth,
  isMobile,
  workspaceRoot,
  files,
  activeFileId,
  activeFile,
  searchConfig,
  setSearchConfig,
  searchQuery,
  setSearchQuery,
  searchMatchCount,
  currentMatchNumber,
  pipelineRevision = 0,
  isWatching,
  hasNewContent,
  onToggleWatch,
  onOpenSettings,
  onOpenFileByPath,
  onOpen,
  onFileActivate,
  onFileRemove,
  onFileRemoveFromHistory,
  onFindNavigate,
  onJumpToLine,
  onJumpToRank,
  onWorkspaceResult,
  recentFiles,
  onOpenRecent,
  onRemoveRecent,
  onClearRecent,
}) => {
  return (
    <>
      {/* 左侧侧边栏按钮（Explorer, Search, Help） */}
      <Sidebar
        activeView={activeView}
        onSetActiveView={setActiveView}
        onOpenSettings={onOpenSettings}
        isWatching={isWatching}
        onToggleWatch={onToggleWatch}
        hasNewContent={hasNewContent}
      />

      {/* 侧边栏面板容器 */}
      <div
        className={`bg-secondary border-r border-subtle flex flex-col shrink-0 shadow-lg group/sidebar
          ${isMobile ? 'absolute inset-y-0 left-12 z-40' : 'relative'}`}
        style={{
          width: isMobile ? (sidebarWidth > 0 ? sidebarWidth : 280) : sidebarWidth,
          display: isMobile && sidebarWidth === 0 ? 'none' : 'flex',
        }}
      >
        {/* 拖拽/键盘调整宽度的 Handle：8px 命中区，聚焦时可见 */}
        <div
          role="separator"
          aria-orientation="vertical"
          aria-label="调整侧栏宽度"
          aria-valuenow={Math.max(SIDEBAR_MIN_WIDTH, sidebarWidth)}
          aria-valuemin={SIDEBAR_MIN_WIDTH}
          aria-valuemax={SIDEBAR_MAX_WIDTH}
          tabIndex={0}
          className="absolute top-0 right-0 -mr-1 h-full w-2 cursor-col-resize z-50 opacity-0 group-hover/sidebar:opacity-100 focus-visible:opacity-100 focus-visible:outline-none transition-opacity"
          onMouseDown={(e) => {
            e.preventDefault();
            const startX = e.clientX;
            const startWidth = sidebarWidth;
            const handleMouseMove = (moveEvent: MouseEvent) => {
              const newWidth = Math.max(
                SIDEBAR_MIN_WIDTH,
                Math.min(SIDEBAR_MAX_WIDTH, startWidth + (moveEvent.clientX - startX)),
              );
              setSidebarWidth(newWidth);
            };
            const handleMouseUp = () => {
              document.removeEventListener('mousemove', handleMouseMove);
              document.removeEventListener('mouseup', handleMouseUp);
            };
            document.addEventListener('mousemove', handleMouseMove);
            document.addEventListener('mouseup', handleMouseUp);
          }}
          onKeyDown={(e) => {
            if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
            e.preventDefault();
            const delta = e.key === 'ArrowRight' ? RESIZE_KEY_STEP : -RESIZE_KEY_STEP;
            setSidebarWidth(
              Math.max(SIDEBAR_MIN_WIDTH, Math.min(SIDEBAR_MAX_WIDTH, sidebarWidth + delta)),
            );
          }}
        >
          <div className="absolute inset-y-0 right-1 w-1 bg-theme-accent/50" />
        </div>

        {/* 资源管理器视图：文件树 + 历史文件（纯导航） */}
        {panelView === 'main' && (
          <UnifiedPanel
            workspaceRoot={workspaceRoot}
            onOpenFileByPath={onOpenFileByPath}
            files={files}
            activeFileId={activeFileId}
            onOpen={onOpen}
            onFileActivate={onFileActivate}
            onFileRemove={onFileRemove}
            onFileRemoveFromHistory={onFileRemoveFromHistory}
            recentFiles={recentFiles}
            onOpenRecent={onOpenRecent}
            onRemoveRecent={onRemoveRecent}
            onClearRecent={onClearRecent}
          />
        )}

        {/* 全局搜索视图 */}
        {panelView === 'search' && (
          <>
            <SearchPanel
              onSearch={setSearchQuery}
              config={searchConfig}
              setConfig={setSearchConfig}
              matchCount={searchMatchCount}
              onNavigate={onFindNavigate}
              currentIndex={currentMatchNumber}
              externalQuery={searchQuery}
            />
            <SearchResultsPanel
              fileId={activeFileId}
              query={searchQuery}
              matchCount={searchMatchCount}
              currentRank={currentMatchNumber - 1}
              searchConfig={searchConfig}
              pipelineRevision={pipelineRevision}
              onJumpToLine={async (rank) => {
                const physical = await onJumpToRank(rank);
                if (physical !== -1) {
                  onJumpToLine(physical);
                }
              }}
            />
          </>
        )}

        {/* 工作区搜索视图 */}
        {panelView === 'workspace' && (
          <WorkspaceSearchPanel workspaceRoot={workspaceRoot} onOpenResult={onWorkspaceResult} />
        )}

        {/* 插件固定槽位：sidebar（无插件时渲染 null） */}
        <PluginWidgetSlot slot="sidebar" className="mt-auto p-2 space-y-2 border-t border-subtle" />
      </div>
    </>
  );
};
