import { describe, expect, it } from "vitest";
import { findLatexSpellingIssues } from "./latexSpellcheck";

describe("latexSpellcheck", () => {
  it("flags misspelled prose words while ignoring LaTeX commands, math, and comments", () => {
    const tex = [
      "\\documentclass{article}",
      "\\usepackage{amsmath}",
      "% commment ignored here",
      "\\begin{document}",
      "This is a teh simple tset with $x_{foo} + \\alpha$ and \\cite{smith2024}.",
      "\\end{document}",
    ].join("\n");
    const issues = findLatexSpellingIssues(tex);
    const words = issues.map((i) => i.word);
    expect(words).toContain("teh");
    expect(words).toContain("tset");
    expect(words).not.toContain("documentclass");
    expect(words).not.toContain("amsmath");
    expect(words).not.toContain("commment");
    expect(words).not.toContain("foo");
    expect(words).not.toContain("smith");
  });

  it("respects custom ignore list and simple inflections", () => {
    const issues = findLatexSpellingIssues("Running systems using setlo.", ["setlo"]);
    expect(issues).toEqual([]);
  });
});
