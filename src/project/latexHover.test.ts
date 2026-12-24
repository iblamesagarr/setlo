import { describe, expect, it } from "vitest";
import {
  extractBibCitationDetails,
  extractLabelDetails,
  extractMathAtOffset,
  resolveLatexHover,
} from "./latexHover";

describe("latexHover", () => {
  it("resolves \\cite hover metadata from BibTeX entries", () => {
    const bib = `@article{smith2024,\n  title = {Proofing Desktop Apps},\n  author = {Smith, Alex},\n  year = {2024}\n}`;
    const cites = extractBibCitationDetails([bib]);
    const hover = resolveLatexHover("See \\cite{smith2024} for details.", 10, cites, {});
    expect(hover?.kind).toBe("citation");
    expect(hover?.heading).toBe("smith2024");
    expect(hover?.body).toContain("Proofing Desktop Apps");
    expect(hover?.body).toContain("2024");
  });

  it("resolves \\ref hover metadata with caption/section context", () => {
    const labels = extractLabelDetails([
      {
        path: "main.tex",
        content: "\\section{Architecture}\n\\caption{System overview}\n\\label{fig:arch}\n",
      },
    ]);
    const hover = resolveLatexHover("As shown in \\ref{fig:arch}.", 18, {}, labels);
    expect(hover?.kind).toBe("reference");
    expect(hover?.meta).toBe("main.tex:3");
    expect(hover?.body).toContain("System overview");
  });

  it("flags undefined references and missing citations gracefully", () => {
    const missing = resolveLatexHover("Look at \\ref{nope}.", 13, {}, {});
    expect(missing?.meta).toBe("Undefined label");
    const missCite = resolveLatexHover("Per \\cite{missing}.", 10, {}, {});
    expect(missCite?.meta).toBe("Missing citation");
  });

  it("extracts inline and display math spans for KaTeX hover previews", () => {
    const doc = "Energy is $E=mc^2$ and\n\\begin{equation}\n\\frac{a}{b}\n\\label{eq:f}\n\\end{equation}";
    const inlineHit = extractMathAtOffset(doc, 13);
    expect(inlineHit?.latex).toBe("E=mc^2");
    expect(inlineHit?.displayMode).toBe(false);

    const eqHit = extractMathAtOffset(doc, 42);
    expect(eqHit?.latex).toBe("\\frac{a}{b}");
    expect(eqHit?.displayMode).toBe(true);
  });
});
