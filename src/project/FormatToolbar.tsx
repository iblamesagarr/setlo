import { useEffect, useMemo, useRef, useState } from "react";
import {
  SPECIAL_SYMBOLS,
  type FormatKind,
  type SpecialSymbol,
} from "./formatSnippet";
import {
  IconBolt,
  IconDatabase,
  IconImage,
  IconList,
  IconListOrdered,
  IconSpell,
  IconTable,
} from "./Icons";

type SymbolGroup = SpecialSymbol["group"];
const SYMBOL_GROUPS: SymbolGroup[] = ["Greek", "Relations", "Operators", "Arrows"];

interface FormatToolbarProps {
  isLatex: boolean;
  autoCompile: boolean;
  draftMode: boolean;
  onlyCached?: boolean;
  spellcheckEnabled?: boolean;
  cacheLabel?: string | null;
  onFormat: (kind: FormatKind) => void;
  onInsertSymbol: (latex: string) => void;
  onOpenBuilder: (tab: "table" | "equation") => void;
  onToggleAutoCompile: () => void;
  onToggleDraftMode: () => void;
  onToggleOnlyCached?: () => void;
  onToggleSpellcheck?: () => void;
}

export function FormatToolbar({
  isLatex,
  autoCompile,
  draftMode,
  onlyCached = false,
  spellcheckEnabled = false,
  cacheLabel = null,
  onFormat,
  onInsertSymbol,
  onOpenBuilder,
  onToggleAutoCompile,
  onToggleDraftMode,
  onToggleOnlyCached,
  onToggleSpellcheck,
}: FormatToolbarProps) {
  const [symbolsOpen, setSymbolsOpen] = useState(false);
  const [symbolGroup, setSymbolGroup] = useState<SymbolGroup>("Greek");
  const popoverRef = useRef<HTMLDivElement | null>(null);

  const visibleSymbols = useMemo(
    () => SPECIAL_SYMBOLS.filter((s) => s.group === symbolGroup),
    [symbolGroup],
  );

  useEffect(() => {
    if (!symbolsOpen) return;
    function onDocDown(e: MouseEvent) {
      if (popoverRef.current && !popoverRef.current.contains(e.target as Node)) {
        setSymbolsOpen(false);
      }
    }
    function onKey(e: KeyboardEvent) {
      if (e.key === "Escape") setSymbolsOpen(false);
    }
    document.addEventListener("mousedown", onDocDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDocDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [symbolsOpen]);

  return (
    <div className="format-bar" role="toolbar" aria-label="LaTeX formatting tools">
      {isLatex && (
        <div className="format-group">
          <button
            type="button"
            className="fmt-btn fmt-strong"
            title="Bold (Ctrl+B)"
            aria-label="Bold"
            onClick={() => onFormat("bold")}
          >
            B
          </button>
          <button
            type="button"
            className="fmt-btn fmt-italic"
            title="Italic (Ctrl+I)"
            aria-label="Italic"
            onClick={() => onFormat("italic")}
          >
            I
          </button>
          <button
            type="button"
            className="fmt-btn fmt-underline"
            title="Underline (Ctrl+U)"
            aria-label="Underline"
            onClick={() => onFormat("underline")}
          >
            U
          </button>
          <button
            type="button"
            className="fmt-btn fmt-mono"
            title="Monospace (\\texttt)"
            aria-label="Monospace"
            onClick={() => onFormat("code")}
          >
            {"<>"}
          </button>

          <span className="fmt-sep" aria-hidden="true" />

          <button
            type="button"
            className="fmt-btn fmt-label"
            title="Insert \\section{...}"
            onClick={() => onFormat("section")}
          >
            Sec
          </button>
          <button
            type="button"
            className="fmt-btn fmt-label"
            title="Insert \\subsection{...}"
            onClick={() => onFormat("subsection")}
          >
            Sub
          </button>

          <span className="fmt-sep" aria-hidden="true" />

          <button
            type="button"
            className="fmt-btn"
            title="Bulleted list (itemize)"
            aria-label="Bulleted list"
            onClick={() => onFormat("itemize")}
          >
            <IconList />
          </button>
          <button
            type="button"
            className="fmt-btn"
            title="Numbered list (enumerate)"
            aria-label="Numbered list"
            onClick={() => onFormat("enumerate")}
          >
            <IconListOrdered />
          </button>
          <button
            type="button"
            className="fmt-btn"
            title="Insert figure environment"
            aria-label="Insert figure"
            onClick={() => onFormat("figure")}
          >
            <IconImage />
          </button>
          <button
            type="button"
            className="fmt-btn"
            title="Table Builder"
            aria-label="Open Table Builder"
            onClick={() => onOpenBuilder("table")}
          >
            <IconTable size={13} />
          </button>

          <span className="fmt-sep" aria-hidden="true" />

          <button
            type="button"
            className="fmt-btn fmt-label"
            title="Inline math ($...$)"
            onClick={() => onFormat("inlineMath")}
          >
            $x$
          </button>
          <button
            type="button"
            className="fmt-btn fmt-label"
            title="Equation Builder"
            onClick={() => onOpenBuilder("equation")}
          >
            Eq
          </button>

          <div className="fmt-symbol-wrap" ref={popoverRef}>
            <button
              type="button"
              className={`fmt-btn fmt-label${symbolsOpen ? " is-active" : ""}`}
              title="Insert special LaTeX symbol"
              aria-expanded={symbolsOpen}
              onClick={() => setSymbolsOpen((v) => !v)}
            >
              Ω
            </button>
            {symbolsOpen && (
              <div className="symbols-popover" role="dialog" aria-label="Special symbols">
                <div className="symbols-tabs">
                  {SYMBOL_GROUPS.map((g) => (
                    <button
                      key={g}
                      type="button"
                      className={`symbols-tab${symbolGroup === g ? " is-active" : ""}`}
                      onClick={() => setSymbolGroup(g)}
                    >
                      {g}
                    </button>
                  ))}
                </div>
                <div className="symbols-grid">
                  {visibleSymbols.map((sym) => (
                    <button
                      key={sym.latex}
                      type="button"
                      className="symbol-cell"
                      title={sym.latex}
                      onClick={() => {
                        onInsertSymbol(sym.latex);
                        setSymbolsOpen(false);
                      }}
                    >
                      {sym.label}
                    </button>
                  ))}
                </div>
              </div>
            )}
          </div>

          <span className="fmt-sep" aria-hidden="true" />

          <button
            type="button"
            className="fmt-btn fmt-label"
            title="Insert \\cite{...}"
            onClick={() => onFormat("cite")}
          >
            Cite
          </button>
          <button
            type="button"
            className="fmt-btn fmt-label"
            title="Insert \\ref{...}"
            onClick={() => onFormat("ref")}
          >
            Ref
          </button>
        </div>
      )}

      <div className="format-spacer" />

      <div className="format-group format-modes">
        {isLatex && onToggleSpellcheck && (
          <button
            type="button"
            className={`fmt-toggle${spellcheckEnabled ? " is-active" : ""}`}
            aria-pressed={spellcheckEnabled}
            title="Toggle local LaTeX-aware spellcheck"
            onClick={onToggleSpellcheck}
          >
            <IconSpell />
            Spell
          </button>
        )}
        <button
          type="button"
          className={`fmt-toggle${autoCompile ? " is-active" : ""}`}
          aria-pressed={autoCompile}
          title="Automatically recompile shortly after you pause typing"
          onClick={onToggleAutoCompile}
        >
          <span className="fmt-toggle-dot" aria-hidden="true" />
          Auto
        </button>
        <button
          type="button"
          className={`fmt-toggle${draftMode ? " is-active" : ""}`}
          aria-pressed={draftMode}
          title="Fast single-pass draft compile (-r 0) while writing"
          onClick={onToggleDraftMode}
        >
          <IconBolt />
          Draft
        </button>
        {onToggleOnlyCached && (
          <button
            type="button"
            className={`fmt-toggle${onlyCached ? " is-active" : ""}`}
            aria-pressed={onlyCached}
            title={`Compile offline using cached Tectonic packages only (-C)${cacheLabel ? ` · ${cacheLabel}` : ""}`}
            onClick={onToggleOnlyCached}
          >
            <IconDatabase />
            Offline
          </button>
        )}
      </div>
    </div>
  );
}
