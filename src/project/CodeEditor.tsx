import { useEffect, useRef, useState } from "react";
import { Compartment, EditorState, StateEffect, StateField } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  GutterMarker,
  drawSelection,
  gutter,
  highlightActiveLine,
  highlightActiveLineGutter,
  hoverTooltip,
  keymap,
  lineNumbers,
} from "@codemirror/view";
import {
  bracketMatching,
  foldGutter,
  foldKeymap,
  foldService,
  HighlightStyle,
  syntaxHighlighting,
} from "@codemirror/language";
import {
  defaultKeymap,
  deleteGroupBackward,
  history,
  historyKeymap,
  indentWithTab,
} from "@codemirror/commands";
import {
  acceptCompletion,
  completionKeymap,
} from "@codemirror/autocomplete";
import { highlightSelectionMatches, searchKeymap } from "@codemirror/search";
import { tags } from "@lezer/highlight";
import type { LogCard } from "../logparse/types";
import { renderKatexHtml } from "../builders/katexRender";
import {
  computeFormatEdit,
  type FormatKind,
} from "./formatSnippet";
import {
  createLatexCompletionExtension,
  type ProjectCompletionIndex,
} from "./latexCompletion";
import { findLatexFoldRange } from "./latexFolding";
import {
  type CitationMeta,
  type LabelMeta,
  extractMathAtOffset,
  resolveLatexHover,
} from "./latexHover";
import { latexLanguage } from "./latexLanguage";
import { findLatexSpellingIssues } from "./latexSpellcheck";
import type { EditorPreferences } from "./SettingsModal";
import type { CursorPosition } from "./types";

export interface EditorHoverIndex {
  citations: Record<string, CitationMeta>;
  labels: Record<string, LabelMeta>;
}

const setDiagnosticsEffect = StateEffect.define<LogCard[]>();
const setSpellIssuesEffect = StateEffect.define<Array<{ from: number; to: number; word: string }>>();

class DiagGutterMarker extends GutterMarker {
  constructor(
    readonly severity: "error" | "warning" | "info",
    readonly message: string,
  ) {
    super();
  }
  toDOM() {
    const dot = document.createElement("span");
    dot.className = `cm-diag-dot is-${this.severity}`;
    dot.title = this.message;
    return dot;
  }
}

const diagDecorationsField = StateField.define<{
  decos: DecorationSet;
  items: LogCard[];
}>({
  create() {
    return { decos: Decoration.none, items: [] };
  },
  update(value, tr) {
    for (const eff of tr.effects) {
      if (eff.is(setDiagnosticsEffect)) {
        const items = eff.value;
        const ranges = [];
        for (const card of items) {
          if (!card.line || card.line < 1 || card.line > tr.state.doc.lines) continue;
          const line = tr.state.doc.line(card.line);
          const cls =
            card.severity === "error"
              ? "cm-diag-line is-error"
              : card.severity === "warning"
                ? "cm-diag-line is-warning"
                : "cm-diag-line is-info";
          ranges.push(Decoration.line({ class: cls }).range(line.from));
          if (line.to > line.from) {
            const squiggleCls =
              card.severity === "error"
                ? "cm-squiggle-error"
                : "cm-squiggle-warning";
            ranges.push(
              Decoration.mark({
                class: squiggleCls,
                attributes: { title: `${card.title}: ${card.explanation}` },
              }).range(line.from, line.to),
            );
          }
        }
        return { decos: Decoration.set(ranges, true), items };
      }
    }
    if (tr.docChanged) {
      return { decos: value.decos.map(tr.changes), items: value.items };
    }
    return value;
  },
  provide: (f) => EditorView.decorations.from(f, (v) => v.decos),
});

const diagGutter = gutter({
  class: "cm-diag-gutter",
  lineMarker(view, line) {
    const { items } = view.state.field(diagDecorationsField);
    if (items.length === 0) return null;
    const lineNo = view.state.doc.lineAt(line.from).number;
    const matching = items.filter((d) => d.line === lineNo);
    if (matching.length === 0) return null;
    const worst = matching.some((d) => d.severity === "error")
      ? "error"
      : matching.some((d) => d.severity === "warning")
        ? "warning"
        : "info";
    return new DiagGutterMarker(
      worst,
      matching.map((m) => m.title).join(" • "),
    );
  },
});

const spellField = StateField.define<DecorationSet>({
  create() {
    return Decoration.none;
  },
  update(decos, tr) {
    for (const eff of tr.effects) {
      if (eff.is(setSpellIssuesEffect)) {
        const len = tr.state.doc.length;
        const ranges = eff.value
          .filter((s) => s.from >= 0 && s.to <= len && s.to > s.from)
          .map((s) =>
            Decoration.mark({
              class: "cm-spell-issue",
              attributes: { title: `Possible spelling issue: "${s.word}"` },
            }).range(s.from, s.to),
          );
        return Decoration.set(ranges, true);
      }
    }
    return tr.docChanged ? decos.map(tr.changes) : decos;
  },
  provide: (f) => EditorView.decorations.from(f),
});

const latexFoldService = foldService.of((state, lineStart) => {
  const doc = state.doc;
  const lineIdx = doc.lineAt(lineStart).number - 1;
  const lines = doc.toString().split(/\r?\n/);
  const found = findLatexFoldRange(lines, lineIdx);
  if (!found) return null;
  const from = doc.line(found.fromLine + 1).to;
  const to = doc.line(found.toLine + 1).to;
  return to > from ? { from, to } : null;
});

const setloHighlight = HighlightStyle.define([
  { tag: tags.comment, color: "var(--syn-comment)", fontStyle: "italic" },
  { tag: tags.meta, color: "var(--syn-meta)", fontWeight: "600" },
  { tag: tags.keyword, color: "var(--syn-keyword)" },
  { tag: tags.atom, color: "var(--syn-atom)", fontWeight: "600" },
  { tag: tags.string, color: "var(--syn-math)" },
  { tag: tags.number, color: "var(--syn-number)" },
  { tag: tags.brace, color: "var(--syn-brace)", fontWeight: "600" },
  { tag: tags.squareBracket, color: "var(--syn-brace)" },
  { tag: tags.bracket, color: "var(--syn-brace)" },
  { tag: tags.escape, color: "var(--syn-escape)" },
]);

const proofingDeskTheme = EditorView.theme({
  "&": {
    height: "100%",
    backgroundColor: "transparent",
    color: "var(--ink)",
    fontSize: "14px",
  },
  ".cm-content": {
    fontFamily: '"Cascadia Mono", "Consolas", ui-monospace, monospace',
    lineHeight: "1.68",
    padding: "18px 20px 36px 8px",
    caretColor: "var(--accent)",
  },
  ".cm-scroller": {
    overflow: "auto",
  },
  ".cm-gutters": {
    backgroundColor: "var(--editor-gutter)",
    color: "var(--ink-faint)",
    borderRight: "1px solid var(--rule)",
    fontFamily: '"Cascadia Mono", "Consolas", ui-monospace, monospace',
    fontSize: "11.5px",
    paddingRight: "6px",
  },
  ".cm-lineNumbers .cm-gutterElement": {
    padding: "0 8px 0 6px",
    minWidth: "40px",
  },
  ".cm-foldGutter .cm-gutterElement": {
    padding: "0 3px",
    cursor: "pointer",
    opacity: "0.7",
  },
  ".cm-diag-gutter": {
    width: "14px",
    paddingLeft: "4px",
  },
  ".cm-activeLine": {
    backgroundColor: "var(--editor-active-line)",
  },
  ".cm-activeLineGutter": {
    backgroundColor: "var(--editor-active-line)",
    color: "var(--ink)",
    fontWeight: "600",
  },
  "&.cm-focused .cm-cursor": {
    borderLeftColor: "var(--accent)",
    borderLeftWidth: "2px",
  },
  "&.cm-focused .cm-selectionBackground, ::selection": {
    backgroundColor: "var(--accent-soft)",
  },
  ".cm-selectionMatch": {
    backgroundColor: "var(--hover)",
    borderRadius: "2px",
  },
  ".cm-matchingBracket": {
    backgroundColor: "var(--hover)",
    outline: "1px solid var(--rule-strong)",
    borderRadius: "2px",
    color: "var(--ink)",
  },
  ".cm-nonmatchingBracket": {
    backgroundColor: "var(--accent-soft)",
    color: "var(--accent)",
    borderRadius: "2px",
  },
  ".cm-panels": {
    backgroundColor: "var(--linen)",
    color: "var(--ink)",
    borderTop: "1px solid var(--rule)",
    borderBottom: "1px solid var(--rule)",
    padding: "4px 8px",
  },
  ".cm-searchMatch": {
    backgroundColor: "rgba(214, 158, 46, 0.3)",
    borderRadius: "2px",
  },
  ".cm-textfield": {
    backgroundColor: "var(--paper)",
    color: "var(--ink)",
    border: "1px solid var(--rule-strong)",
    borderRadius: "5px",
    padding: "3px 7px",
  },
  ".cm-button": {
    backgroundImage: "none",
    backgroundColor: "var(--hover)",
    color: "var(--ink)",
    border: "1px solid var(--rule-strong)",
    borderRadius: "5px",
    padding: "3px 8px",
  },
  ".cm-tooltip": {
    backgroundColor: "var(--paper-pure)",
    color: "var(--ink)",
    border: "1px solid var(--rule-strong)",
    borderRadius: "10px",
    boxShadow: "0 10px 28px rgba(0, 0, 0, 0.22)",
    overflow: "hidden",
  },
  ".cm-tooltip.cm-tooltip-autocomplete > ul": {
    fontFamily: '"Cascadia Mono", "Consolas", ui-monospace, monospace',
    fontSize: "12.5px",
    maxHeight: "220px",
  },
  ".cm-tooltip.cm-tooltip-autocomplete > ul > li": {
    padding: "4px 10px",
    display: "flex",
    justifyContent: "space-between",
    gap: "14px",
  },
  ".cm-tooltip.cm-tooltip-autocomplete > ul > li[aria-selected]": {
    backgroundColor: "var(--accent-soft)",
    color: "var(--ink)",
  },
  ".cm-completionDetail": {
    color: "var(--ink-faint)",
    fontStyle: "normal",
    fontSize: "11px",
  },
});

export interface CodeEditorProps {
  filePath: string;
  value: string;
  wordWrap: boolean;
  spellcheckEnabled?: boolean;
  editorPrefs?: EditorPreferences;
  diagnostics?: LogCard[];
  jumpTarget?: { line: number; nonce: number } | null;
  insertRequest?: { text: string; nonce: number } | null;
  formatRequest?: { kind: FormatKind; nonce: number } | null;
  getCompletionIndex: () => ProjectCompletionIndex;
  getHoverIndex?: () => EditorHoverIndex;
  onChange: (nextValue: string) => void;
  onSaveShortcut: () => void;
  onForwardSync?: () => void;
  onToggleWordWrap: () => void;
  onCursorChange: (pos: CursorPosition) => void;
  onDropAssetFile?: (file: File) => void;
}

function runFormatCommand(view: EditorView, kind: FormatKind): boolean {
  const { from, to } = view.state.selection.main;
  const edit = computeFormatEdit(view.state.doc.toString(), from, to, kind);
  view.dispatch({
    changes: { from: edit.from, to: edit.to, insert: edit.insert },
    selection: { anchor: edit.anchor, head: edit.head },
    effects: EditorView.scrollIntoView(edit.head, { y: "nearest" }),
  });
  view.focus();
  return true;
}

export function CodeEditor({
  filePath,
  value,
  wordWrap,
  spellcheckEnabled = false,
  editorPrefs,
  diagnostics = [],
  jumpTarget,
  insertRequest,
  formatRequest,
  getCompletionIndex,
  getHoverIndex,
  onChange,
  onSaveShortcut,
  onForwardSync,
  onToggleWordWrap,
  onCursorChange,
  onDropAssetFile,
}: CodeEditorProps) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const viewRef = useRef<EditorView | null>(null);
  const wrapCompartmentRef = useRef(new Compartment());
  const prefsCompartmentRef = useRef(new Compartment());
  const spellTimerRef = useRef<number | null>(null);
  const [isDragOver, setIsDragOver] = useState(false);

  const callbacksRef = useRef({
    getCompletionIndex,
    getHoverIndex,
    onChange,
    onSaveShortcut,
    onForwardSync,
    onToggleWordWrap,
    onCursorChange,
    spellcheckEnabled,
    customIgnoreWords: editorPrefs?.customIgnoreWords ?? [],
  });
  callbacksRef.current = {
    getCompletionIndex,
    getHoverIndex,
    onChange,
    onSaveShortcut,
    onForwardSync,
    onToggleWordWrap,
    onCursorChange,
    spellcheckEnabled,
    customIgnoreWords: editorPrefs?.customIgnoreWords ?? [],
  };

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;

    const wrapCompartment = wrapCompartmentRef.current;
    const isLatex = /\.(tex|sty|cls|bib)$/i.test(filePath);
    const isTex = /\.(tex|sty|cls)$/i.test(filePath);

    const latexHoverExt = hoverTooltip((view, pos) => {
      const hoverIdx = callbacksRef.current.getHoverIndex?.();
      const line = view.state.doc.lineAt(pos);
      const col = pos - line.from;
      if (hoverIdx) {
        const hit = resolveLatexHover(
          line.text,
          col,
          hoverIdx.citations,
          hoverIdx.labels,
        );
        if (hit) {
          return {
            pos: line.from + hit.fromCol,
            end: line.from + hit.toCol,
            above: true,
            create() {
              const dom = document.createElement("div");
              dom.className = "cm-hover-card";
              const head = document.createElement("div");
              head.className = "cm-hover-head";
              head.textContent = hit.heading;
              const body = document.createElement("div");
              body.className = "cm-hover-body";
              body.textContent = hit.body;
              dom.appendChild(head);
              dom.appendChild(body);
              if (hit.meta) {
                const meta = document.createElement("div");
                meta.className = "cm-hover-meta";
                meta.textContent = hit.meta;
                dom.appendChild(meta);
              }
              return { dom };
            },
          };
        }
      }

      // Live KaTeX math hover preview for $...$, $$...$$, and \begin{equation}
      const mathHit = extractMathAtOffset(view.state.doc.toString(), pos);
      if (mathHit) {
        const html = renderKatexHtml(mathHit.latex, mathHit.displayMode);
        if (html) {
          return {
            pos: mathHit.from,
            end: mathHit.to,
            above: true,
            create() {
              const dom = document.createElement("div");
              dom.className = "cm-hover-card cm-hover-math";
              dom.innerHTML = html;
              return { dom };
            },
          };
        }
      }
      return null;
    });

    const prefsThemeExt = EditorView.theme({
      "&": { fontSize: `${editorPrefs?.fontSize ?? 14}px` },
      ".cm-content": {
        fontFamily: editorPrefs?.fontFamily ?? '"Cascadia Mono", "Consolas", ui-monospace, monospace',
      },
    });

    const state = EditorState.create({
      doc: value,
      extensions: [
        diagDecorationsField,
        spellField,
        diagGutter,
        lineNumbers(),
        ...(isTex ? [foldGutter(), latexFoldService] : []),
        highlightActiveLineGutter(),
        highlightActiveLine(),
        drawSelection(),
        history(),
        bracketMatching(),
        highlightSelectionMatches(),
        wrapCompartment.of(wordWrap ? EditorView.lineWrapping : []),
        prefsCompartmentRef.current.of([
          EditorState.tabSize.of(editorPrefs?.tabSize ?? 2),
          prefsThemeExt,
        ]),
        ...(isLatex
          ? [
              latexLanguage,
              createLatexCompletionExtension(() =>
                callbacksRef.current.getCompletionIndex(),
              ),
              latexHoverExt,
            ]
          : []),
        syntaxHighlighting(setloHighlight),
        proofingDeskTheme,
        keymap.of([
          {
            key: "Mod-s",
            preventDefault: true,
            run: () => {
              callbacksRef.current.onSaveShortcut();
              return true;
            },
          },
          {
            key: "Mod-j",
            preventDefault: true,
            run: () => {
              callbacksRef.current.onForwardSync?.();
              return true;
            },
          },
          {
            key: "Alt-z",
            preventDefault: true,
            run: () => {
              callbacksRef.current.onToggleWordWrap();
              return true;
            },
          },
          ...(isLatex
            ? [
                {
                  key: "Mod-b",
                  preventDefault: true,
                  run: (v: EditorView) => runFormatCommand(v, "bold"),
                },
                {
                  key: "Mod-i",
                  preventDefault: true,
                  run: (v: EditorView) => runFormatCommand(v, "italic"),
                },
                {
                  key: "Mod-u",
                  preventDefault: true,
                  run: (v: EditorView) => runFormatCommand(v, "underline"),
                },
              ]
            : []),
          {
            key: "Tab",
            run: acceptCompletion,
          },
          {
            key: "Ctrl-Backspace",
            run: deleteGroupBackward,
          },
          {
            key: "Alt-Backspace",
            run: deleteGroupBackward,
          },
          ...foldKeymap,
          ...completionKeymap,
          indentWithTab,
          ...searchKeymap,
          ...historyKeymap,
          ...defaultKeymap,
        ]),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) {
            const text = update.state.doc.toString();
            callbacksRef.current.onChange(text);
            if (isTex && callbacksRef.current.spellcheckEnabled) {
              if (spellTimerRef.current !== null) {
                window.clearTimeout(spellTimerRef.current);
              }
              spellTimerRef.current = window.setTimeout(() => {
                const issues = findLatexSpellingIssues(
                  text,
                  callbacksRef.current.customIgnoreWords,
                );
                view.dispatch({ effects: setSpellIssuesEffect.of(issues) });
              }, 450);
            }
          }
          if (update.selectionSet || update.docChanged) {
            const head = update.state.selection.main.head;
            const line = update.state.doc.lineAt(head);
            callbacksRef.current.onCursorChange({
              line: line.number,
              column: head - line.from + 1,
            });
          }
        }),
        EditorView.contentAttributes.of({
          "aria-label": `Editor for ${filePath}`,
          spellcheck: "false",
        }),
      ],
    });

    const view = new EditorView({ state, parent: host });
    viewRef.current = view;
    callbacksRef.current.onCursorChange({ line: 1, column: 1 });

    return () => {
      if (spellTimerRef.current !== null) {
        window.clearTimeout(spellTimerRef.current);
        spellTimerRef.current = null;
      }
      view.destroy();
      viewRef.current = null;
    };
    // Rebuild editor state cleanly when switching files so each file owns its undo history.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [filePath]);

  // Apply external edits (e.g., quick fixes / external reload) without remounting or losing undo history.
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    const current = view.state.doc.toString();
    if (value !== current) {
      view.dispatch({
        changes: { from: 0, to: current.length, insert: value },
      });
    }
  }, [value, filePath]);

  // Push Error Coach diagnostics into inline squiggles + gutter markers.
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    view.dispatch({ effects: setDiagnosticsEffect.of(diagnostics) });
  }, [diagnostics, filePath]);

  // Toggle local LaTeX spellcheck highlights cleanly.
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    const isTex = /\.(tex|sty|cls)$/i.test(filePath);
    if (!isTex || !spellcheckEnabled) {
      view.dispatch({ effects: setSpellIssuesEffect.of([]) });
      return;
    }
    const issues = findLatexSpellingIssues(
      view.state.doc.toString(),
      editorPrefs?.customIgnoreWords ?? [],
    );
    view.dispatch({ effects: setSpellIssuesEffect.of(issues) });
  }, [spellcheckEnabled, filePath, editorPrefs?.customIgnoreWords]);

  useEffect(() => {
    const view = viewRef.current;
    if (!view || !editorPrefs) return;
    view.dispatch({
      effects: prefsCompartmentRef.current.reconfigure([
        EditorState.tabSize.of(editorPrefs.tabSize),
        EditorView.theme({
          "&": { fontSize: `${editorPrefs.fontSize}px` },
          ".cm-content": { fontFamily: editorPrefs.fontFamily },
        }),
      ]),
    });
  }, [editorPrefs?.fontFamily, editorPrefs?.fontSize, editorPrefs?.tabSize]);

  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    view.dispatch({
      effects: wrapCompartmentRef.current.reconfigure(
        wordWrap ? EditorView.lineWrapping : [],
      ),
    });
  }, [wordWrap]);

  useEffect(() => {
    const view = viewRef.current;
    if (!view || !jumpTarget) return;
    const clampedLine = Math.max(
      1,
      Math.min(jumpTarget.line, view.state.doc.lines),
    );
    const info = view.state.doc.line(clampedLine);
    view.dispatch({
      selection: { anchor: info.from },
      effects: EditorView.scrollIntoView(info.from, { y: "center" }),
    });
    view.focus();
  }, [jumpTarget]);

  useEffect(() => {
    const view = viewRef.current;
    if (!view || !insertRequest) return;
    const { from, to } = view.state.selection.main;
    view.dispatch({
      changes: { from, to, insert: insertRequest.text },
      selection: { anchor: from + insertRequest.text.length },
      effects: EditorView.scrollIntoView(from + insertRequest.text.length, { y: "center" }),
    });
    view.focus();
  }, [insertRequest]);

  useEffect(() => {
    const view = viewRef.current;
    if (!view || !formatRequest) return;
    runFormatCommand(view, formatRequest.kind);
  }, [formatRequest]);

  return (
    <div
      ref={hostRef}
      className={`editor-host${isDragOver ? " is-drag-over" : ""}`}
      onDragOver={(e) => {
        if (!onDropAssetFile) return;
        if (e.dataTransfer.types.includes("Files")) {
          e.preventDefault();
          setIsDragOver(true);
        }
      }}
      onDragLeave={() => setIsDragOver(false)}
      onDrop={(e) => {
        if (!onDropAssetFile) return;
        setIsDragOver(false);
        const file = e.dataTransfer.files?.[0];
        if (!file) return;
        e.preventDefault();
        onDropAssetFile(file);
      }}
    />
  );
}
