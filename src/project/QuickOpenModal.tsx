import { useEffect, useMemo, useRef, useState } from "react";
import { IconFile, IconSearch } from "./Icons";
import type { FileNode } from "./types";

export function flattenProjectFiles(nodes: FileNode[]): string[] {
  const out: string[] = [];
  const walk = (list: FileNode[]) => {
    for (const n of list) {
      if (n.kind === "dir" && n.children) walk(n.children);
      else if (n.kind === "file") out.push(n.path);
    }
  };
  walk(nodes);
  return out;
}

export function fuzzyFilterFiles(files: string[], query: string): string[] {
  const needle = query.trim().toLowerCase();
  if (!needle) return files.slice(0, 60);
  const scored: Array<{ path: string; score: number }> = [];
  for (const path of files) {
    const hay = path.toLowerCase();
    const direct = hay.indexOf(needle);
    if (direct !== -1) {
      scored.push({ path, score: direct === 0 ? 0 : direct });
      continue;
    }
    let qi = 0;
    for (let i = 0; i < hay.length && qi < needle.length; i += 1) {
      if (hay[i] === needle[qi]) qi += 1;
    }
    if (qi === needle.length) {
      scored.push({ path, score: 100 + hay.length });
    }
  }
  scored.sort((a, b) => a.score - b.score || a.path.localeCompare(b.path));
  return scored.slice(0, 40).map((s) => s.path);
}

interface QuickOpenModalProps {
  open: boolean;
  entries: FileNode[];
  onClose: () => void;
  onSelectFile: (relPath: string) => void;
}

export function QuickOpenModal({
  open,
  entries,
  onClose,
  onSelectFile,
}: QuickOpenModalProps) {
  const [query, setQuery] = useState("");
  const [cursor, setCursor] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const allFiles = useMemo(() => flattenProjectFiles(entries), [entries]);
  const filtered = useMemo(
    () => fuzzyFilterFiles(allFiles, query),
    [allFiles, query],
  );

  useEffect(() => {
    if (open) {
      setQuery("");
      setCursor(0);
      window.requestAnimationFrame(() => inputRef.current?.focus());
    }
  }, [open]);

  if (!open) return null;

  return (
    <div
      className="palette-backdrop"
      role="presentation"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="palette-dialog" role="dialog" aria-modal="true" aria-label="Quick open file">
        <div className="palette-input-row">
          <IconSearch size={14} />
          <input
            ref={inputRef}
            type="text"
            className="palette-input"
            placeholder="Jump to file in project…"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setCursor(0);
            }}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") {
                e.preventDefault();
                setCursor((c) => Math.min(filtered.length - 1, c + 1));
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setCursor((c) => Math.max(0, c - 1));
              } else if (e.key === "Enter" && filtered[cursor]) {
                e.preventDefault();
                onSelectFile(filtered[cursor]);
                onClose();
              } else if (e.key === "Escape") {
                e.preventDefault();
                onClose();
              }
            }}
          />
          <kbd className="kbd">Ctrl+P</kbd>
        </div>
        <ul className="palette-list">
          {filtered.length === 0 ? (
            <li className="palette-empty">No matching files.</li>
          ) : (
            filtered.map((path, idx) => (
              <li key={path}>
                <button
                  type="button"
                  className={`palette-item${idx === cursor ? " is-active" : ""}`}
                  onMouseEnter={() => setCursor(idx)}
                  onClick={() => {
                    onSelectFile(path);
                    onClose();
                  }}
                >
                  <span className="palette-item-main">
                    <IconFile size={13} />
                    <span className="palette-item-label">{path}</span>
                  </span>
                </button>
              </li>
            ))
          )}
        </ul>
      </div>
    </div>
  );
}
