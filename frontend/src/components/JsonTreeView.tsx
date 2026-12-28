import React, { useState } from 'react';
import { ChevronDown, ChevronRight, Copy } from 'lucide-react';
import { JsonTreeNode, parseJsonToTree } from '../utils/jsonTree';
import { copyTextWithFeedback } from '../utils/clipboard';
import { isSelfTargetedEvent } from '../utils/keyboard';

interface JsonTreeViewProps {
  jsonString: string;
}

const TYPE_CLASS: Record<string, string> = {
  string: 'text-[var(--color-success)]',
  number: 'text-[var(--color-info)]',
  boolean: 'text-theme-violet',
  null: 'text-theme-muted',
  object: 'text-[var(--color-warning)]',
  array: 'text-[var(--color-warning)]',
};

const TreeNode: React.FC<{ node: JsonTreeNode; depth: number }> = ({ node, depth }) => {
  const [expanded, setExpanded] = useState(depth < 2);
  const hasChildren = Boolean(node.children && node.children.length > 0);

  const toggle = () => {
    if (hasChildren) setExpanded((value) => !value);
  };

  const renderValue = () => {
    if (node.type === 'object') {
      return <span className="text-theme-secondary">{`{${node.value}}`}</span>;
    }
    if (node.type === 'array') {
      return <span className="text-theme-secondary">{`[${node.value}]`}</span>;
    }
    if (node.type === 'string') {
      return <span className={TYPE_CLASS.string}>"{node.value}"</span>;
    }
    if (node.type === 'null') {
      return <span className={TYPE_CLASS.null}>null</span>;
    }
    return <span className={TYPE_CLASS[node.type]}>{String(node.value)}</span>;
  };

  const copyValue = () => {
    const value =
      node.type === 'string'
        ? String(node.value)
        : node.type === 'null'
          ? 'null'
          : String(node.value);
    void copyTextWithFeedback(value, '已复制值');
  };

  return (
    <div
      role="treeitem"
      aria-expanded={hasChildren ? expanded : undefined}
      aria-level={depth + 1}
      tabIndex={0}
      className="ml-3 text-[12px] font-mono rounded focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-theme-accent"
      onKeyDown={(event) => {
        // 嵌套节点的树项 DOM 互为祖先：只处理当前聚焦节点自身的按键，
        // 避免 Enter/方向键冒泡折叠或展开祖先节点。
        if (!isSelfTargetedEvent(event)) return;
        if (event.key === 'Enter' || event.key === ' ') {
          event.preventDefault();
          toggle();
        } else if (event.key === 'ArrowRight') {
          event.preventDefault();
          if (hasChildren) setExpanded(true);
        } else if (event.key === 'ArrowLeft') {
          event.preventDefault();
          if (hasChildren) setExpanded(false);
        }
      }}
    >
      <div
        className="group flex items-start gap-1 hover:bg-theme-elevated rounded cursor-pointer px-1 -ml-1"
        onClick={toggle}
      >
        {hasChildren ? (
          <span className="w-3 text-theme-muted shrink-0 mt-0.5">
            {expanded ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
          </span>
        ) : (
          <span className="w-3 shrink-0" />
        )}
        <span className="text-[var(--color-info)] shrink-0">{node.key}:</span>
        {renderValue()}
        {!hasChildren && (
          <button
            type="button"
            onClick={(event) => {
              event.stopPropagation();
              copyValue();
            }}
            className="ml-1 p-0.5 rounded text-theme-muted opacity-0 group-hover:opacity-100 hover:text-theme-primary hover:bg-theme-hover transition-opacity focus-visible:opacity-100 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-theme-accent"
            title="复制值"
            aria-label={`复制 ${node.key} 的值`}
          >
            <Copy size={10} />
          </button>
        )}
      </div>
      {hasChildren && expanded && (
        <div role="group">
          {node.children!.map((child, idx) => (
            <TreeNode key={idx} node={child} depth={depth + 1} />
          ))}
        </div>
      )}
    </div>
  );
};

export const JsonTreeView: React.FC<JsonTreeViewProps> = ({ jsonString }) => {
  const { valid, data } = (() => {
    try {
      return { valid: true, data: JSON.parse(jsonString) };
    } catch {
      return { valid: false, data: null };
    }
  })();

  if (!valid) {
    return <span className="text-theme-danger">JSON 格式无效</span>;
  }

  const tree = parseJsonToTree(data);

  return (
    <div
      role="tree"
      aria-label="JSON 树"
      className="bg-theme-surface border border-theme-subtle rounded p-2 max-h-60 overflow-auto"
    >
      {tree.children?.map((child, idx) => (
        <TreeNode key={idx} node={child} depth={0} />
      ))}
    </div>
  );
};
