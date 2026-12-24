import { describe, expect, it } from "vitest";
import type { FileNode } from "../project/types";
import {
  chooseCompileTarget,
  clampPage,
  clampZoom,
  collectTexFiles,
  computeFitScale,
  extractFirstLatexError,
  findMatchesInStrings,
  formatDuration,
  guardPdfTexUnicodeLines,
  hasDocumentClass,
  hasPdfTexUnicodeError,
  pickDefaultEntryTex,
  resolveEntryOnFocus,
  rotateQuarterTurn,
  stepZoom,
  suggestedPdfName,
} from "./viewState";

describe("compile viewState", () => {
  it("clamps and steps zoom within 50%..400%", () => {
    expect(clampZoom(0.1)).toBe(0.5);
    expect(clampZoom(9)).toBe(4.0);
    expect(clampZoom(Number.NaN)).toBe(1.0);
    expect(stepZoom(1.0, "in")).toBe(1.15);
    expect(stepZoom(1.0, "out")).toBe(0.9);
    expect(stepZoom(4.0, "in")).toBe(4.0);
    expect(stepZoom(0.5, "out")).toBe(0.5);
  });

  it("computes fit scale and 90-degree rotations", () => {
    expect(computeFitScale(660, 612, 48)).toBe(1.0);
    expect(rotateQuarterTurn(0)).toBe(90);
    expect(rotateQuarterTurn(270)).toBe(0);
    expect(clampPage(0, 5)).toBe(1);
    expect(clampPage(9, 5)).toBe(5);
  });

  it("collects .tex files and selects default entry cleanly", () => {
    const tree: FileNode[] = [
      {
        name: "sections",
        path: "sections",
        kind: "dir",
        children: [
          { name: "intro.tex", path: "sections/intro.tex", kind: "file" },
          { name: "refs.bib", path: "sections/refs.bib", kind: "file" },
        ],
      },
      { name: "main.tex", path: "main.tex", kind: "file" },
    ];
    const tex = collectTexFiles(tree);
    expect(tex).toEqual(["sections/intro.tex", "main.tex"]);
    expect(pickDefaultEntryTex(tex, "sections/intro.tex")).toBe("main.tex");
    expect(pickDefaultEntryTex(["sections/intro.tex", "paper.tex"], "sections/intro.tex")).toBe(
      "sections/intro.tex",
    );
    expect(suggestedPdfName("chapters/thesis.tex")).toBe("thesis.pdf");
  });

  it("finds case-insensitive search matches and formats durations", () => {
    const matches = findMatchesInStrings(2, ["Proof of Theorem", "theorem and Theorem"], "theorem");
    expect(matches).toEqual([
      { pageNumber: 2, itemIndex: 0, start: 9, length: 7 },
      { pageNumber: 2, itemIndex: 1, start: 0, length: 7 },
      { pageNumber: 2, itemIndex: 1, start: 12, length: 7 },
    ]);
    expect(findMatchesInStrings(1, ["Hello"], "   ")).toEqual([]);
    expect(formatDuration(420)).toBe("420 ms");
    expect(formatDuration(2340)).toBe("2.3 s");
  });

  it("detects and safely guards pdfTeX-only glyphtounicode lines", () => {
    expect(hasPdfTexUnicodeError("! Undefined control sequence.\nl.7 \\pdfglyphtounicode")).toBe(
      true,
    );
    expect(hasPdfTexUnicodeError("No errors")).toBe(false);

    const src = [
      "\\documentclass{article}",
      "\\input{glyphtounicode}",
      "\\pdfgentounicode=1",
      "\\begin{document}Hi\\end{document}",
    ].join("\n");

    const fixed = guardPdfTexUnicodeLines(src);
    expect(fixed.changed).toBe(true);
    expect(fixed.content).toContain("\\ifdefined\\pdfgentounicode \\input{glyphtounicode} \\fi");
    expect(fixed.content).toContain("\\ifdefined\\pdfgentounicode \\pdfgentounicode=1 \\fi");

    // Idempotent on second run.
    const second = guardPdfTexUnicodeLines(fixed.content);
    expect(second.changed).toBe(false);
  });

  it("extracts the first actionable TeX error line and line number", () => {
    const log = [
      "note: Running TeX ...",
      "! ! LaTeX Error: File `titleseC.sty' not found..",
      "\\@missingfileerror ...",
      "l.6 \\usepackage",
    ].join("\n");
    expect(extractFirstLatexError(log)).toBe(
      "LaTeX Error: File `titleseC.sty' not found.. (line 6)",
    );
    expect(extractFirstLatexError("All good")).toBeNull();
  });

  it("detects standalone \\documentclass files and resolves entry on focus", () => {
    expect(hasDocumentClass("\\documentclass[11pt]{article}\n\\begin{document}")).toBe(true);
    expect(hasDocumentClass("\\documentclass[\n  12pt,\n  a4paper\n]{report}")).toBe(true);
    expect(hasDocumentClass("% \\documentclass{article}\n\\begin{document}\nHello\\end{document}")).toBe(true);
    expect(hasDocumentClass("% \\documentclass{article}\n\\section{Intro}")).toBe(false);
    expect(hasDocumentClass("\\section{Chapter 1}")).toBe(false);

    expect(
      resolveEntryOnFocus("resume2.tex", "\\documentclass{article}", "main.tex"),
    ).toBe("resume2.tex");
    expect(
      resolveEntryOnFocus("sections/intro.tex", "\\section{Intro}", "main.tex"),
    ).toBe("main.tex");
    expect(
      resolveEntryOnFocus("notes.txt", "\\documentclass{article}", "main.tex"),
    ).toBe("main.tex");
    expect(
      resolveEntryOnFocus("orphan.tex", "\\section{Only}", null),
    ).toBe("orphan.tex");

    // chooseCompileTarget must compile the active standalone tab over a stale main.tex entry.
    expect(
      chooseCompileTarget(
        undefined,
        { path: "Thesis.tex", content: "\\documentclass{report}\n\\begin{document}" },
        "main.tex",
        ["main.tex", "Thesis.tex"],
      ),
    ).toBe("Thesis.tex");
    expect(
      chooseCompileTarget(
        undefined,
        { path: "chapters/intro.tex", content: "\\section{Intro}" },
        "Thesis.tex",
        ["main.tex", "Thesis.tex", "chapters/intro.tex"],
      ),
    ).toBe("Thesis.tex");
    expect(
      chooseCompileTarget(
        "forced.tex",
        { path: "Thesis.tex", content: "\\documentclass{report}" },
        "main.tex",
        ["main.tex", "Thesis.tex", "forced.tex"],
      ),
    ).toBe("forced.tex");
  });
});
