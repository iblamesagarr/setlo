import { useEffect, useMemo, useState } from "react";
import { IconClose } from "../project/Icons";
import {
  EQUATION_PALETTE,
  wrapEquationEnvironment,
} from "./equationBuilder";
import { renderKatexHtml } from "./katexRender";
import { buildBooktabsTable, parseSpreadsheetInput, type ColumnAlign } from "./tableBuilder";
import { TEMPLATES, type TemplateId } from "./templates";

export type BuilderTab = "table" | "equation" | "templates";

interface BuildersModalProps {
  open: boolean;
  initialTab: BuilderTab;
  canInsert: boolean;
  onClose: () => void;
  onInsertSnippet: (latex: string) => void;
  onCreateFromTemplate: (
    templateId: TemplateId,
    meta: { title: string; author: string; institution: string },
  ) => void;
}

export function BuildersModal({
  open,
  initialTab,
  canInsert,
  onClose,
  onInsertSnippet,
  onCreateFromTemplate,
}: BuildersModalProps) {
  const [tab, setTab] = useState<BuilderTab>(initialTab);

  useEffect(() => {
    if (open) {
      setTab(initialTab);
    }
  }, [open, initialTab]);

  // Interactive spreadsheet grid state
  const [grid, setGrid] = useState<string[][]>([
    ["Metric", "Baseline", "Ours"],
    ["Accuracy", "89.1%", "94.3%"],
    ["Latency", "24ms", "11ms"],
  ]);
  const [colAligns, setColAligns] = useState<ColumnAlign[]>(["l", "r", "r"]);
  const [pasteText, setPasteText] = useState("");
  const [tableCaption, setTableCaption] = useState("");
  const [tableLabel, setTableLabel] = useState("tab:results");

  // Equation state
  const [eqLatex, setEqLatex] = useState("\\frac{1}{n} \\sum_{i=1}^{n} (y_i - \\hat{y}_i)^2");
  const [eqMode, setEqMode] = useState<"equation" | "inline">("equation");
  const [eqLabel, setEqLabel] = useState("eq:main");

  // Template state
  const [tplId, setTplId] = useState<TemplateId>("report");
  const [tplTitle, setTplTitle] = useState("");
  const [tplAuthor, setTplAuthor] = useState("");
  const [tplInst, setTplInst] = useState("");

  const rawFromGrid = useMemo(
    () => grid.map((row) => row.join("\t")).join("\n"),
    [grid],
  );

  const tablePreview = useMemo(() => {
    const base = buildBooktabsTable(rawFromGrid, {
      caption: tableCaption,
      label: tableLabel,
      align: colAligns[0] ?? "r",
    });
    if (!base) return "";
    const spec = colAligns.slice(0, grid[0]?.length ?? 1).join("");
    return base.replace(/\\begin\{tabular\}\{[^}]+\}/, `\\begin{tabular}{${spec}}`);
  }, [rawFromGrid, tableCaption, tableLabel, colAligns, grid]);

  const katexHtml = useMemo(
    () => renderKatexHtml(eqLatex, eqMode === "equation"),
    [eqLatex, eqMode],
  );
  const mathOutput = useMemo(
    () => wrapEquationEnvironment(eqLatex, eqMode, eqLabel),
    [eqLatex, eqMode, eqLabel],
  );

  function updateCell(r: number, c: number, value: string) {
    setGrid((prev) =>
      prev.map((row, ri) =>
        ri === r ? row.map((cell, ci) => (ci === c ? value : cell)) : row,
      ),
    );
  }

  function applyPastedCells() {
    const parsed = parseSpreadsheetInput(pasteText);
    if (parsed.length === 0) return;
    const cols = Math.max(...parsed.map((r) => r.length));
    const padded = parsed.map((r) => {
      const copy = [...r];
      while (copy.length < cols) copy.push("");
      return copy;
    });
    setGrid(padded);
    setColAligns((prev) => {
      const next: ColumnAlign[] = [];
      for (let i = 0; i < cols; i += 1) {
        next.push(prev[i] ?? (i === 0 ? "l" : "r"));
      }
      return next;
    });
    setPasteText("");
  }

  function addRow() {
    const cols = grid[0]?.length ?? 3;
    setGrid((prev) => [...prev, Array.from({ length: cols }, () => "")]);
  }

  function removeRow() {
    setGrid((prev) => (prev.length > 1 ? prev.slice(0, -1) : prev));
  }

  function addCol() {
    setGrid((prev) => prev.map((row) => [...row, ""]));
    setColAligns((prev) => [...prev, "r"]);
  }

  function removeCol() {
    if ((grid[0]?.length ?? 0) <= 1) return;
    setGrid((prev) => prev.map((row) => row.slice(0, -1)));
    setColAligns((prev) => prev.slice(0, -1));
  }

  function cycleAlign(colIdx: number) {
    const order: ColumnAlign[] = ["l", "c", "r"];
    setColAligns((prev) =>
      prev.map((a, i) =>
        i === colIdx ? order[(order.indexOf(a) + 1) % order.length] : a,
      ),
    );
  }

  if (!open) return null;

  return (
    <div
      className="palette-backdrop"
      role="presentation"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="builder-dialog" role="dialog" aria-modal="true" aria-label="Builders and templates">
        <header className="builder-header">
          <div className="builder-tabs" role="tablist">
            <button
              type="button"
              role="tab"
              aria-selected={tab === "table"}
              className={`coach-chip${tab === "table" ? " is-active" : ""}`}
              onClick={() => setTab("table")}
            >
              Table Builder
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === "equation"}
              className={`coach-chip${tab === "equation" ? " is-active" : ""}`}
              onClick={() => setTab("equation")}
            >
              Equation Builder
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === "templates"}
              className={`coach-chip${tab === "templates" ? " is-active" : ""}`}
              onClick={() => setTab("templates")}
            >
              Template Starter
            </button>
          </div>
          <button
            type="button"
            className="icon-btn"
            onClick={onClose}
            aria-label="Close builder"
          >
            <IconClose />
          </button>
        </header>

        <div className="builder-body">
          {tab === "table" && (
            <div className="builder-stack">
              <div className="table-grid-toolbar">
                <button type="button" className="btn-inline" onClick={addRow}>+ Row</button>
                <button type="button" className="btn-inline" onClick={removeRow}>- Row</button>
                <button type="button" className="btn-inline" onClick={addCol}>+ Col</button>
                <button type="button" className="btn-inline" onClick={removeCol}>- Col</button>
              </div>
              <div className="table-grid-scroll">
                <table className="table-grid-editor">
                  <thead>
                    <tr>
                      {(grid[0] ?? []).map((_, ci) => (
                        <th key={ci}>
                          <button
                            type="button"
                            className="align-toggle-btn"
                            title="Cycle column alignment (Left / Center / Right)"
                            onClick={() => cycleAlign(ci)}
                          >
                            Col {ci + 1}: {(colAligns[ci] ?? "r").toUpperCase()}
                          </button>
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {grid.map((row, ri) => (
                      <tr key={ri} className={ri === 0 ? "is-header-row" : ""}>
                        {row.map((cell, ci) => (
                          <td key={ci}>
                            <input
                              type="text"
                              className="grid-cell-input"
                              value={cell}
                              aria-label={`Row ${ri + 1} Column ${ci + 1}`}
                              onChange={(e) => updateCell(ri, ci, e.target.value)}
                            />
                          </td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              <div className="builder-row">
                <input
                  type="text"
                  className="new-file-input"
                  placeholder="Paste TSV/CSV row(s) here and click Import"
                  value={pasteText}
                  onChange={(e) => setPasteText(e.target.value)}
                />
                <button
                  type="button"
                  className="btn-inline"
                  disabled={!pasteText.trim()}
                  onClick={applyPastedCells}
                >
                  Import paste
                </button>
              </div>
              <div className="builder-row">
                <input
                  type="text"
                  className="new-file-input"
                  placeholder="Caption (optional)"
                  value={tableCaption}
                  onChange={(e) => setTableCaption(e.target.value)}
                />
                <input
                  type="text"
                  className="new-file-input"
                  placeholder="Label (tab:...)"
                  value={tableLabel}
                  onChange={(e) => setTableLabel(e.target.value)}
                />
              </div>
              <pre className="builder-preview">{tablePreview || "Add cells above to generate LaTeX."}</pre>
              <div className="builder-footer">
                <button
                  type="button"
                  className="btn-primary"
                  disabled={!canInsert || !tablePreview}
                  onClick={() => {
                    onInsertSnippet(`\n${tablePreview}\n`);
                    onClose();
                  }}
                >
                  Insert table into editor
                </button>
              </div>
            </div>
          )}

          {tab === "equation" && (
            <div className="builder-stack">
              <div className="eq-palette">
                {EQUATION_PALETTE.map((tok) => (
                  <button
                    key={tok.latex}
                    type="button"
                    className="eq-btn"
                    title={tok.latex}
                    onClick={() => setEqLatex((prev) => `${prev}${prev.endsWith(" ") || !prev ? "" : " "}${tok.latex}`)}
                  >
                    {tok.label}
                  </button>
                ))}
              </div>
              <textarea
                className="refs-textarea"
                rows={3}
                value={eqLatex}
                onChange={(e) => setEqLatex(e.target.value)}
                aria-label="Equation LaTeX"
              />
              <div
                className="eq-live-preview katex-preview-box"
                aria-label="Equation preview"
                dangerouslySetInnerHTML={{
                  __html: katexHtml || "<span>Preview appears here</span>",
                }}
              />
              <div className="builder-row">
                <select
                  className="check-select"
                  value={eqMode}
                  onChange={(e) => setEqMode(e.target.value as "equation" | "inline")}
                >
                  <option value="equation">Numbered equation</option>
                  <option value="inline">Inline $...$</option>
                </select>
                {eqMode === "equation" && (
                  <input
                    type="text"
                    className="new-file-input"
                    placeholder="Label (eq:...)"
                    value={eqLabel}
                    onChange={(e) => setEqLabel(e.target.value)}
                  />
                )}
              </div>
              <div className="builder-footer">
                <button
                  type="button"
                  className="btn-primary"
                  disabled={!canInsert || !mathOutput}
                  onClick={() => {
                    onInsertSnippet(eqMode === "inline" ? mathOutput : `\n${mathOutput}\n`);
                    onClose();
                  }}
                >
                  Insert equation into editor
                </button>
              </div>
            </div>
          )}

          {tab === "templates" && (
            <form
              className="builder-stack"
              onSubmit={(e) => {
                e.preventDefault();
                onCreateFromTemplate(tplId, {
                  title: tplTitle,
                  author: tplAuthor,
                  institution: tplInst,
                });
              }}
            >
              <div className="tpl-list" role="radiogroup" aria-label="Choose template">
                {TEMPLATES.map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    className={`tpl-item${tplId === t.id ? " is-active" : ""}`}
                    onClick={() => setTplId(t.id)}
                  >
                    <div className="tpl-item-head">
                      <strong>{t.name}</strong>
                      <span className="coach-badge">{t.paper}</span>
                    </div>
                    <span className="refs-item-meta">{t.description}</span>
                  </button>
                ))}
              </div>
              <div className="builder-stack">
                <input
                  type="text"
                  className="new-file-input"
                  placeholder="Title (or role for resume)"
                  value={tplTitle}
                  onChange={(e) => setTplTitle(e.target.value)}
                  required
                />
                <input
                  type="text"
                  className="new-file-input"
                  placeholder="Author name"
                  value={tplAuthor}
                  onChange={(e) => setTplAuthor(e.target.value)}
                  required
                />
                <input
                  type="text"
                  className="new-file-input"
                  placeholder="Institution / University"
                  value={tplInst}
                  onChange={(e) => setTplInst(e.target.value)}
                  required
                />
              </div>
              <div className="builder-footer">
                <button type="submit" className="btn-primary">
                  Choose folder &amp; create project
                </button>
              </div>
            </form>
          )}
        </div>
      </div>
    </div>
  );
}
