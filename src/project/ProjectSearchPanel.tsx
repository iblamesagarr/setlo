import { useMemo, useState } from "react";
import { IconSearch } from "./Icons";
import type { SearchMatch } from "./types";

interface ProjectSearchPanelProps {
  query: string;
  replaceText: string;
  caseSensitive: boolean;
  matches: SearchMatch[];
  isSearching: boolean;
  hasSearched: boolean;
  onQueryChange: (q: string) => void;
  onReplaceTextChange: (r: string) => void;
  onToggleCaseSensitive: () => void;
  onRunSearch: () => void;
  onReplaceAll: () => void;
  onOpenMatch: (path: string, line: number) => void;
}

export function ProjectSearchPanel({
  query,
  replaceText,
  caseSensitive,
  matches,
  isSearching,
  hasSearched,
  onQueryChange,
  onReplaceTextChange,
  onToggleCaseSensitive,
  onRunSearch,
  onReplaceAll,
  onOpenMatch,
}: ProjectSearchPanelProps) {
  const [collapsed, setCollapsed] = useState<Set<string>>(() => new Set());
  const [showReplace, setShowReplace] = useState(false);

  const grouped = useMemo(() => {
    const map = new Map<string, SearchMatch[]>();
    for (const m of matches) {
      const list = map.get(m.path) ?? [];
      list.push(m);
      map.set(m.path, list);
    }
    return Array.from(map.entries());
  }, [matches]);

  function toggleGroup(path: string) {
    setCollapsed((prev) => {
      const next = new Set(prev);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  }

  return (
    <div className="search-panel">
      <form
        className="search-bar"
        onSubmit={(e) => {
          e.preventDefault();
          onRunSearch();
        }}
      >
        <input
          type="search"
          className="new-file-input"
          placeholder="Find across project…"
          value={query}
          aria-label="Search across project files"
          onChange={(e) => onQueryChange(e.target.value)}
          autoFocus
        />
        <button
          type="button"
          className={`search-case-btn${caseSensitive ? " is-active" : ""}`}
          title="Match case"
          aria-label="Match case"
          aria-pressed={caseSensitive}
          onClick={onToggleCaseSensitive}
        >
          Aa
        </button>
        <button
          type="submit"
          className="icon-btn"
          title="Run search"
          aria-label="Search"
          disabled={isSearching || !query.trim()}
        >
          <IconSearch />
        </button>
      </form>

      <div className="search-replace-toggle-row">
        <button
          type="button"
          className="search-replace-toggle"
          onClick={() => setShowReplace((v) => !v)}
        >
          {showReplace ? "Hide replace" : "Replace across project…"}
        </button>
      </div>

      {showReplace && (
        <form
          className="search-bar"
          onSubmit={(e) => {
            e.preventDefault();
            onReplaceAll();
          }}
        >
          <input
            type="text"
            className="new-file-input"
            placeholder="Replace with…"
            value={replaceText}
            aria-label="Replacement text"
            onChange={(e) => onReplaceTextChange(e.target.value)}
          />
          <button
            type="submit"
            className="btn-inline btn-inline-accent"
            disabled={isSearching || !query}
            title="Replace every occurrence in project text files"
          >
            All
          </button>
        </form>
      )}

      <div className="search-meta status-nums">
        {isSearching
          ? "Searching…"
          : hasSearched
            ? matches.length >= 150
              ? `150+ matches in ${grouped.length} file(s)`
              : `${matches.length} match(es) in ${grouped.length} file(s)`
            : "Searches .tex, .bib, .sty, .cls, .md, and .txt files."}
      </div>

      <div className="search-results">
        {grouped.map(([path, items]) => {
          const isClosed = collapsed.has(path);
          return (
            <section key={path} className="search-group">
              <button
                type="button"
                className="search-group-head"
                onClick={() => toggleGroup(path)}
              >
                <span className="search-group-path" title={path}>
                  {path}
                </span>
                <span className="coach-badge status-nums">{items.length}</span>
              </button>
              {!isClosed && (
                <ul className="search-hit-list">
                  {items.map((item, idx) => (
                    <li key={`${item.line}-${idx}`}>
                      <button
                        type="button"
                        className="search-hit"
                        onClick={() => onOpenMatch(item.path, item.line)}
                        title={`${item.path}:${item.line}`}
                      >
                        <span className="search-hit-line status-nums">
                          {item.line}
                        </span>
                        <span className="search-hit-text">{item.preview}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </section>
          );
        })}
      </div>
    </div>
  );
}
