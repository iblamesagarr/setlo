import { describe, expect, it } from "vitest";
import { findLatexFoldRange } from "./latexFolding";

describe("latexFolding", () => {
  it("folds nested \\begin...\\end environments accurately", () => {
    const lines = [
      "\\begin{itemize}",
      "  \\item outer",
      "  \\begin{itemize}",
      "    \\item inner",
      "  \\end{itemize}",
      "\\end{itemize}",
    ];
    expect(findLatexFoldRange(lines, 0)).toEqual({ fromLine: 0, toLine: 4 });
    expect(findLatexFoldRange(lines, 2)).toEqual({ fromLine: 2, toLine: 3 });
  });

  it("folds sections until next heading of equal or higher level", () => {
    const lines = [
      "\\section{Intro}",
      "Paragraph one.",
      "\\subsection{Bg}",
      "Details.",
      "",
      "\\section{Method}",
      "More text.",
    ];
    expect(findLatexFoldRange(lines, 0)).toEqual({ fromLine: 0, toLine: 3 });
    expect(findLatexFoldRange(lines, 2)).toEqual({ fromLine: 2, toLine: 3 });
  });

  it("ignores single-line environments", () => {
    const lines = ["\\begin{center}Title\\end{center}"];
    expect(findLatexFoldRange(lines, 0)).toBeNull();
  });
});
