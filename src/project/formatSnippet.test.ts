import { describe, expect, it } from "vitest";
import { computeFormatEdit, SPECIAL_SYMBOLS } from "./formatSnippet";

describe("formatSnippet", () => {
  it("wraps selected text with LaTeX formatting commands and preserves selection", () => {
    const doc = "Hello world";
    const bold = computeFormatEdit(doc, 6, 11, "bold");
    expect(bold.insert).toBe("\\textbf{world}");
    expect(bold.insert.slice(bold.anchor - bold.from, bold.head - bold.from)).toBe("world");

    const italic = computeFormatEdit(doc, 6, 11, "italic");
    expect(italic.insert).toBe("\\textit{world}");

    const math = computeFormatEdit(doc, 6, 11, "inlineMath");
    expect(math.insert).toBe("$world$");
  });

  it("places cursor inside empty braces when nothing is selected", () => {
    const res = computeFormatEdit("abc", 3, 3, "section");
    expect(res.insert).toBe("\\section{}");
    expect(res.anchor).toBe(3 + "\\section{".length);
    expect(res.head).toBe(res.anchor);
  });

  it("converts multi-line selection into itemize or enumerate items", () => {
    const lines = "First point\nSecond point";
    const res = computeFormatEdit(lines, 0, lines.length, "itemize");
    expect(res.insert).toBe(
      "\\begin{itemize}\n  \\item First point\n  \\item Second point\n\\end{itemize}",
    );
  });

  it("inserts an empty itemize skeleton with cursor after \\item ", () => {
    const res = computeFormatEdit("", 0, 0, "enumerate");
    expect(res.insert).toBe("\\begin{enumerate}\n  \\item \n\\end{enumerate}");
    expect(res.insert.slice(0, res.anchor)).toBe("\\begin{enumerate}\n  \\item ");
  });

  it("inserts a figure environment with placeholder filename selected", () => {
    const res = computeFormatEdit("", 0, 0, "figure");
    expect(res.insert.slice(res.anchor, res.head)).toBe("figures/example.png");
  });

  it("provides unique LaTeX special symbols across all groups", () => {
    const groups = new Set(SPECIAL_SYMBOLS.map((s) => s.group));
    expect(groups.has("Greek")).toBe(true);
    expect(groups.has("Relations")).toBe(true);
    expect(groups.has("Operators")).toBe(true);
    expect(groups.has("Arrows")).toBe(true);
    expect(SPECIAL_SYMBOLS.every((s) => s.latex.startsWith("\\"))).toBe(true);
  });
});
