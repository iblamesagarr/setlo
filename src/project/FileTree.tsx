import { useRef, useState } from "react";
import {
  IconChevronDown,
  IconChevronRight,
  IconEdit,
  IconFile,
  IconFolder,
  IconTrash,
} from "./Icons";
import type { FileNode } from "./types";

interface FileTreeProps {
  entries: FileNode[];
  activePath: string | null;
  onOpenFile: (relPath: string) => void;
  onRenameFile?: (oldRel: string, newRel: string) => void;
  onDeleteFile?: (relPath: string) => void;
  onDeleteFolder?: (relPath: string) => void;
}

export function FileTree({
  entries,
  activePath,
  onOpenFile,
  onRenameFile,
  onDeleteFile,
  onDeleteFolder,
}: FileTreeProps) {
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
  const [renamingPath, setRenamingPath] = useState<string | null>(null);
  const [renameDraft, setRenameDraft] = useState("");
  const renameSettledRef = useRef(false);

  function toggleDir(path: string) {
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(path)) {
        next.delete(path);
      } else {
        next.add(path);
      }
      return next;
    });
  }

  function startRename(relPath: string) {
    renameSettledRef.current = false;
    setRenamingPath(relPath);
    setRenameDraft(relPath);
  }

  function commitRename(oldRel: string) {
    if (renameSettledRef.current) return;
    renameSettledRef.current = true;
    const trimmed = renameDraft.trim().replace(/\\/g, "/");
    setRenamingPath(null);
    if (!trimmed || trimmed === oldRel) return;
    onRenameFile?.(oldRel, trimmed);
  }

  function cancelRename() {
    renameSettledRef.current = true;
    setRenamingPath(null);
  }

  function renderNodes(nodes: FileNode[], depth: number) {
    return nodes.map((node) => {
      const indent = 10 + depth * 14;
      if (node.kind === "dir") {
        const isOpen = expanded.has(node.path);
        const isRenamingDir = renamingPath === node.path;
        if (isRenamingDir) {
          return (
            <li key={node.path} role="treeitem" aria-expanded={isOpen}>
              <form
                className="tree-rename-row"
                style={{ paddingLeft: `${indent + 8}px` }}
                onSubmit={(e) => {
                  e.preventDefault();
                  commitRename(node.path);
                }}
              >
                <input
                  type="text"
                  className="tree-rename-input"
                  value={renameDraft}
                  autoFocus
                  aria-label={`Rename folder ${node.name}`}
                  onChange={(e) => setRenameDraft(e.target.value)}
                  onBlur={() => commitRename(node.path)}
                  onKeyDown={(e) => {
                    if (e.key === "Escape") cancelRename();
                  }}
                />
              </form>
            </li>
          );
        }
        return (
          <li key={node.path} role="treeitem" aria-expanded={isOpen}>
            <div className="tree-item-wrap">
              <button
                type="button"
                className="tree-row tree-dir"
                style={{ paddingLeft: `${indent}px` }}
                onClick={() => toggleDir(node.path)}
              >
                <span className="tree-chevron">
                  {isOpen ? <IconChevronDown /> : <IconChevronRight />}
                </span>
                <span className="tree-icon">
                  <IconFolder />
                </span>
                <span className="tree-label">{node.name}</span>
              </button>
              {(onRenameFile || onDeleteFolder) && (
                <div className="tree-row-actions">
                  {onRenameFile && (
                    <button
                      type="button"
                      className="tree-action-btn"
                      title={`Rename folder ${node.name}`}
                      aria-label={`Rename folder ${node.name}`}
                      onClick={(e) => {
                        e.stopPropagation();
                        startRename(node.path);
                      }}
                    >
                      <IconEdit />
                    </button>
                  )}
                  {onDeleteFolder && (
                    <button
                      type="button"
                      className="tree-action-btn is-danger"
                      title={`Delete folder ${node.name}`}
                      aria-label={`Delete folder ${node.name}`}
                      onClick={(e) => {
                        e.stopPropagation();
                        onDeleteFolder(node.path);
                      }}
                    >
                      <IconTrash />
                    </button>
                  )}
                </div>
              )}
            </div>
            {isOpen && node.children && node.children.length > 0 && (
              <ul className="tree-group" role="group">
                {renderNodes(node.children, depth + 1)}
              </ul>
            )}
          </li>
        );
      }

      const isActive = node.path === activePath;
      const isTex = /\.(tex|sty|cls)$/i.test(node.name);
      const isRenaming = renamingPath === node.path;

      if (isRenaming) {
        return (
          <li key={node.path} role="treeitem" aria-selected={isActive}>
            <form
              className="tree-rename-row"
              style={{ paddingLeft: `${indent + 12}px` }}
              onSubmit={(e) => {
                e.preventDefault();
                commitRename(node.path);
              }}
            >
              <input
                type="text"
                className="tree-rename-input"
                value={renameDraft}
                autoFocus
                aria-label={`Rename ${node.name}`}
                onChange={(e) => setRenameDraft(e.target.value)}
                onBlur={() => commitRename(node.path)}
                onKeyDown={(e) => {
                  if (e.key === "Escape") {
                    cancelRename();
                  }
                }}
              />
            </form>
          </li>
        );
      }

      return (
        <li
          key={node.path}
          role="treeitem"
          aria-selected={isActive}
          className="tree-item-wrap"
        >
          <button
            type="button"
            className={`tree-row tree-file${isActive ? " is-active" : ""}`}
            style={{ paddingLeft: `${indent + 16}px` }}
            onClick={() => onOpenFile(node.path)}
            title={node.path}
          >
            <span className="tree-icon">
              <IconFile />
            </span>
            <span className="tree-label">{node.name}</span>
            {isTex && <span className="tree-ext-dot" aria-hidden="true" />}
          </button>
          {(onRenameFile || onDeleteFile) && (
            <div className="tree-row-actions">
              {onRenameFile && (
                <button
                  type="button"
                  className="tree-action-btn"
                  title={`Rename ${node.name}`}
                  aria-label={`Rename ${node.name}`}
                  onClick={(e) => {
                    e.stopPropagation();
                    startRename(node.path);
                  }}
                >
                  <IconEdit />
                </button>
              )}
              {onDeleteFile && (
                <button
                  type="button"
                  className="tree-action-btn is-danger"
                  title={`Delete ${node.name}`}
                  aria-label={`Delete ${node.name}`}
                  onClick={(e) => {
                    e.stopPropagation();
                    onDeleteFile(node.path);
                  }}
                >
                  <IconTrash />
                </button>
              )}
            </div>
          )}
        </li>
      );
    });
  }

  if (entries.length === 0) {
    return <p className="panel-empty">This folder is empty.</p>;
  }

  return (
    <ul className="tree-root" role="tree" aria-label="Project files">
      {renderNodes(entries, 0)}
    </ul>
  );
}
