import { describe, expect, it } from "vitest";
import { applyDiagnosticFix } from "./fixes";
import type { LogCard } from "./types";

function makeCard(overrides: Partial<LogCard>): LogCard {
  return {
    ruleId: "test",
    severity: "error",
    title: "Test",
    detail: "",
    explanation: "",
    suggestion: "",
    file: "main.tex",
    line: 1,
    fix: null,
    ...overrides,
  };
}

describe("applyDiagnosticFix", () => {
  it("lowercases a mistyped package name in \\usepackage", () => {
    const src = "\\documentclass{article}\n\\usepackage{titleseC}\n";
    const card = makeCard({
      ruleId: "missing_sty_package",
      line: 2,
      fix: {
        kind: "lowercase_package",
        label: "Change to titlesec",
        target: "titleseC",
        replacement: "titlesec",
      },
    });
    const res = applyDiagnosticFix(src, card);
    expect(res.changed).toBe(true);
    expect(res.content).toContain("\\usepackage{titlesec}");
  });

  it("fixes a mismatched \\end{...} environment", () => {
    const src = "\\begin{itemize}\n  \\item One\n\\end{enumerate}\n";
    const card = makeCard({
      ruleId: "mismatched_end_env",
      line: 3,
      fix: {
        kind: "fix_end_env",
        label: "Change to \\end{itemize}",
        target: "enumerate",
        replacement: "itemize",
      },
    });
    const res = applyDiagnosticFix(src, card);
    expect(res.changed).toBe(true);
    expect(res.content).toBe("\\begin{itemize}\n  \\item One\n\\end{itemize}\n");
  });

  it("escapes an unescaped ampersand without touching comments", () => {
    const src = "Research & Development % keep & comment\n";
    const card = makeCard({
      ruleId: "misplaced_alignment_tab",
      line: 1,
      fix: {
        kind: "escape_ampersand",
        label: "Escape as \\&",
        target: "&",
        replacement: "\\&",
      },
    });
    const res = applyDiagnosticFix(src, card);
    expect(res.changed).toBe(true);
    expect(res.content).toBe("Research \\& Development % keep & comment\n");
  });

  it("guards pdfTeX-only unicode commands cleanly", () => {
    const src = "\\input{glyphtounicode}\n\\pdfgentounicode=1\n";
    const card = makeCard({
      ruleId: "pdftex_unicode_primitive",
      fix: {
        kind: "guard_pdftex_unicode",
        label: "Guard for Tectonic",
        target: null,
        replacement: null,
      },
    });
    const res = applyDiagnosticFix(src, card);
    expect(res.changed).toBe(true);
    expect(res.content).toContain("\\ifdefined\\pdfgentounicode \\input{glyphtounicode} \\fi");
  });
});
