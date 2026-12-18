import React, { useState, useEffect, useRef } from 'react';
import * as ContextMenuPrimitive from '@radix-ui/react-context-menu';
import { Copy, FolderOpen, RefreshCw, X } from 'lucide-react';
import { listDirectory } from '../bridge_client';
import { copyTextWithFeedback } from '../utils/clipboard';

interface FileTreeItem {
  name: string;
  path: string;
  isDir: boolean;
  size?: number;
  children?: FileTreeItem[];
}

interface FileTreeProps {
  rootPath: string;
  rootName: string;
  onFileClick: (path: string, name: string) => void;
  activeFilePath?: string | null;
  openedFiles: Array<{ id: string; path?: string | null; wasOpen?: boolean }>; // Used for indicator
  onFileRemove?: (fileId: string) => void;
  onFileRemoveFromHistory?: (fileId: string) => void;
}

export const FileTree: React.FC<FileTreeProps> = ({
  rootPath,
  rootName,
  onFileClick,
  activeFilePath,
  openedFiles,
  onFileRemove,
  onFileRemoveFromHistory,
}) => {
  const [tree, setTree] = useState<FileTreeItem | null>(null);

  useEffect(() => {
    setTree({
      name: rootName,
      path: rootPath,
      isDir: true,
      children: [],
    });
  }, [rootPath, rootName]);

  return (
    <div className="flex-1 overflow-y-auto custom-scrollbar select-none py-1 bg-theme-surface">
      {tree && (
        <TreeNode
          key={tree.path}
          item={tree}
          level={0}
          onFileClick={onFileClick}
          activeFilePath={activeFilePath}
          openedFiles={openedFiles}
          onFileRemove={onFileRemove}
          onFileRemoveFromHistory={onFileRemoveFromHistory}
          isRoot
        />
      )}
    </div>
  );
};

interface TreeNodeProps {
  item: FileTreeItem;
  level: number;
  onFileClick: (path: string, name: string) => void;
  activeFilePath?: string | null;
  openedFiles: FileTreeProps['openedFiles'];
  isRoot?: boolean;
  onFileRemove?: (fileId: string) => void;
  onFileRemoveFromHistory?: (fileId: string) => void;
}

const TreeNode: React.FC<TreeNodeProps> = ({
  item,
  level,
  onFileClick,
  activeFilePath,
  openedFiles,
  isRoot,
  onFileRemove,
  onFileRemoveFromHistory,
}) => {
  // Helper to normalize paths for Windows comparison (casing and slashes)
  const normalizePath = (p: string | null | undefined) => {
    if (!p) return '';
    return p.replace(/\\/g, '/').toLowerCase();
  };

  const targetItemPath = normalizePath(item.path);
  const isActive = activeFilePath ? normalizePath(activeFilePath) === targetItemPath : false;
  const openedFile = openedFiles.find((f) => !!f.path && normalizePath(f.path) === targetItemPath);

  const isExpandable = item.isDir;

  // We only want to auto-expand isRoot, but for files we want it collapsed by default unless active or newly opened
  const [isExpanded, setIsExpanded] = useState(Boolean(isRoot));
  const [children, setChildren] = useState<FileTreeItem[] | null>(null);
  const [isLoading, setIsLoading] = useState(false);

  // 目录请求序号：刷新/路径切换/卸载后忽略旧请求的迟到响应
  const requestSeqRef = useRef(0);

  // Reset state if item path changes (though key should handle this, secondary safety)
  useEffect(() => {
    requestSeqRef.current += 1;
    setChildren(null);
    setIsLoading(false);
    setIsExpanded(Boolean(isRoot));
  }, [item.path, isRoot]);

  useEffect(
    () => () => {
      requestSeqRef.current += 1;
    },
    [],
  );

  // Auto-load content when expanded
  useEffect(() => {
    if (isExpanded && isExpandable && children === null && !isLoading) {
      const seq = ++requestSeqRef.current;
      setIsLoading(true);
      listDirectory(item.path)
        .then((contents) => {
          if (requestSeqRef.current !== seq) return;
          setChildren(contents);
          setIsLoading(false);
        })
        .catch(() => {
          if (requestSeqRef.current !== seq) return;
          setChildren([]);
          setIsLoading(false);
        });
    }
  }, [isExpanded, isExpandable, children, isLoading, item.path]);

  const toggle = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (isExpandable) {
      setIsExpanded(!isExpanded);
    } else {
      onFileClick(item.path, item.name);
    }
  };

  // Context-aware drop handler that ensures we operate on the correct file
  // This function is removed as per instruction to remove layer management logic
  // const onLayerDropWithFileId = (draggedId: string, targetId: string | null, position: 'inside' | 'before' | 'after') => {
  //     if (isActive && !!openedFile) {
  //         layerProps.onLayerDrop(draggedId, targetId, position);
  //     }
  // };

  const canClose = !item.isDir && openedFile && openedFile.wasOpen !== false && !!onFileRemove;
  const canRemoveHistory =
    !item.isDir && openedFile && openedFile.wasOpen === false && !!onFileRemoveFromHistory;

  const rowInner = (
    <>
      <div className="w-4 h-4 flex items-center justify-center mr-1 text-theme-muted">
        {isExpandable && (
          <svg
            className={`w-3.5 h-3.5 transition-transform ${isExpanded ? 'rotate-90' : ''}`}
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
        )}
      </div>

      <span className="mr-2 flex shrink-0">
        <FileIcon name={item.name} isDir={item.isDir} isExpanded={isExpanded} />
      </span>

      <span className={`text-[13px] truncate ${isActive ? 'font-medium' : ''}`}>{item.name}</span>

      {openedFile && (
        <div
          className="ml-2 w-1.5 h-1.5 rounded-full bg-theme-success/50 shadow-[0_0_5px_rgba(34,197,94,0.3)] shrink-0"
          title="已打开"
        />
      )}
    </>
  );

  return (
    <div className="flex flex-col">
      <ContextMenuPrimitive.Root>
        <div
          role="treeitem"
          aria-level={level + 1}
          aria-selected={isActive}
          aria-expanded={isExpandable ? isExpanded : undefined}
          tabIndex={0}
          data-testid={`file-tree-item-${item.path}`}
          className={`flex items-center hover:bg-theme-hover group transition-colors relative focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-theme-accent focus-visible:ring-inset ${
            isActive ? 'bg-theme-active text-theme-primary' : 'text-theme-primary'
          }`}
          style={{
            paddingLeft: `${level * 12 + 12}px`,
            contentVisibility: 'auto',
            containIntrinsicSize: 'auto 24px',
          }}
          onClick={toggle}
          onKeyDown={(e) => {
            if ((e.target as HTMLElement).closest('button')) return;
            if (e.key === 'Enter' || e.key === ' ') {
              e.preventDefault();
              if (isExpandable) setIsExpanded((value) => !value);
              else onFileClick(item.path, item.name);
            } else if (e.key === 'ArrowRight' && isExpandable && !isExpanded) {
              e.preventDefault();
              setIsExpanded(true);
            } else if (e.key === 'ArrowLeft' && isExpandable && isExpanded) {
              e.preventDefault();
              setIsExpanded(false);
            }
          }}
        >
          {isActive && <div className="absolute left-0 top-0 bottom-0 w-[2px] bg-theme-accent" />}
          <ContextMenuPrimitive.Trigger asChild>
            <div className="flex items-center flex-1 min-w-0 py-[3px] pr-2 cursor-pointer">
              {rowInner}
            </div>
          </ContextMenuPrimitive.Trigger>
        </div>
        <ContextMenuPrimitive.Portal>
          <ContextMenuPrimitive.Content
            className="z-[1000] min-w-[180px] bg-theme-surface border border-theme-default rounded-md p-1 shadow-2xl text-[12px] text-theme-primary"
            onClick={(e) => e.stopPropagation()}
          >
            {item.isDir ? (
              <>
                <ContextMenuPrimitive.Item
                  className="flex items-center gap-2 px-2 py-1.5 rounded outline-none cursor-pointer data-[highlighted]:bg-theme-accent-strong data-[highlighted]:text-white"
                  onSelect={() => setIsExpanded((value) => !value)}
                >
                  <FolderOpen size={12} />
                  {isExpanded ? '折叠' : '展开'}
                </ContextMenuPrimitive.Item>
                <ContextMenuPrimitive.Item
                  className="flex items-center gap-2 px-2 py-1.5 rounded outline-none cursor-pointer data-[highlighted]:bg-theme-accent-strong data-[highlighted]:text-white"
                  onSelect={() => {
                    setChildren(null);
                    setIsLoading(false);
                  }}
                >
                  <RefreshCw size={12} />
                  刷新
                </ContextMenuPrimitive.Item>
              </>
            ) : (
              <ContextMenuPrimitive.Item
                className="flex items-center gap-2 px-2 py-1.5 rounded outline-none cursor-pointer data-[highlighted]:bg-theme-accent-strong data-[highlighted]:text-white"
                onSelect={() => onFileClick(item.path, item.name)}
              >
                <FolderOpen size={12} />
                打开
              </ContextMenuPrimitive.Item>
            )}

            <ContextMenuPrimitive.Item
              className="flex items-center gap-2 px-2 py-1.5 rounded outline-none cursor-pointer data-[highlighted]:bg-theme-accent-strong data-[highlighted]:text-white"
              onSelect={() => {
                void copyTextWithFeedback(item.path, '已复制文件路径', item.path);
              }}
            >
              <Copy size={12} />
              复制路径
            </ContextMenuPrimitive.Item>

            <ContextMenuPrimitive.Separator className="h-px bg-theme-subtle my-1" />

            {!item.isDir && (
              <ContextMenuPrimitive.Item
                disabled={!canClose}
                className="flex items-center gap-2 px-2 py-1.5 rounded outline-none cursor-pointer data-[disabled]:opacity-40 data-[disabled]:cursor-not-allowed data-[highlighted]:bg-theme-accent-strong data-[highlighted]:text-white"
                onSelect={() => {
                  if (canClose) onFileRemove?.(openedFile.id);
                }}
              >
                <X size={12} />
                关闭文件
              </ContextMenuPrimitive.Item>
            )}
            {canRemoveHistory && (
              <ContextMenuPrimitive.Item
                className="flex items-center gap-2 px-2 py-1.5 rounded outline-none cursor-pointer data-[highlighted]:bg-theme-accent-strong data-[highlighted]:text-white"
                onSelect={() => onFileRemoveFromHistory?.(openedFile.id)}
              >
                <X size={12} />
                从历史中移除
              </ContextMenuPrimitive.Item>
            )}
          </ContextMenuPrimitive.Content>
        </ContextMenuPrimitive.Portal>
      </ContextMenuPrimitive.Root>

      {isExpanded && item.isDir && (
        <div className="flex flex-col">
          {isLoading && (
            <div className="py-1 opacity-60 italic text-[11px] pl-10 text-theme-muted">加载中…</div>
          )}
          {children &&
            children.map((child, i) => (
              <TreeNode
                key={child.path + i}
                item={child}
                level={level + 1}
                onFileClick={onFileClick}
                activeFilePath={activeFilePath}
                openedFiles={openedFiles}
                onFileRemove={onFileRemove}
                onFileRemoveFromHistory={onFileRemoveFromHistory}
              />
            ))}
          {children && children.length === 0 && !isLoading && (
            <div className="py-1 opacity-60 italic text-[11px] pl-10 text-theme-muted">
              空文件夹
            </div>
          )}
        </div>
      )}
    </div>
  );
};

const FileIcon: React.FC<{ name: string; isDir: boolean; isExpanded: boolean }> = ({
  name,
  isDir,
  isExpanded,
}) => {
  if (isDir) {
    const folderColor = 'text-theme-muted';
    let dot: React.ReactNode = null;

    if (name === '.agent') {
      dot = (
        <div className="absolute -right-0.5 -top-0.5 w-1.5 h-1.5 rounded-full bg-theme-violet border border-theme-surface" />
      );
    } else if (name === 'docs') {
      dot = (
        <div className="absolute -right-0.5 -top-0.5 w-1.5 h-1.5 rounded-full bg-theme-accent border border-theme-surface" />
      );
    } else if (name === 'node_modules') {
      dot = (
        <div className="absolute -right-0.5 -top-0.5 w-1.5 h-1.5 rounded-full bg-theme-success border border-theme-surface" />
      );
    } else if (name === 'tests') {
      dot = (
        <div className="absolute -right-0.5 -top-0.5 w-1.5 h-1.5 rounded-full bg-theme-error border border-theme-surface" />
      );
    }

    return (
      <div className="relative">
        <svg className={`w-4 h-4 ${folderColor}`} fill="currentColor" viewBox="0 0 24 24">
          <path d="M10 4H4c-1.1 0-1.99.9-1.99 2L2 18c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V8c0-1.1-.9-2-2-2h-8l-2-2z" />
        </svg>
        {dot}
      </div>
    );
  }

  const ext = name.split('.').pop()?.toLowerCase();

  const iconMap: Record<string, React.ReactNode> = {
    gitignore: <span className="text-[#f1502f] text-[11px] font-black">G</span>,
    log: (
      <svg
        className="w-3.5 h-3.5 text-theme-muted"
        fill="none"
        stroke="currentColor"
        viewBox="0 0 24 24"
        strokeWidth="2.5"
      >
        <path d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z" />
      </svg>
    ),
    json: <span className="text-[#facc15] font-black text-[11px]">{'{}'}</span>,
    js: <span className="text-[#f7df1e] font-black text-[11px]">JS</span>,
    sh: <span className="text-[#4caf50] font-black text-[11px]">&gt;_</span>,
    py: <span className="text-[#3776ab] font-black text-[11px]">PY</span>,
    md: <span className="text-[#007acc] font-black text-[11px]">M↓</span>,
    ts: <span className="text-[#3178c6] font-black text-[11px]">TS</span>,
  };

  if (name === 'tsconfig.json')
    return <span className="text-[#3178c6] font-black text-[11px]">TS</span>;
  if (name === 'vite.config.ts')
    return <span className="text-[#bd34fe] font-black text-[11px]">V</span>;

  return (
    <div className="w-4 h-4 flex items-center justify-center">
      {iconMap[ext || ''] || iconMap['log']}
    </div>
  );
};
