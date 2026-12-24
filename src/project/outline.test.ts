import { describe, expect, it } from "vitest";
import { extractOutline } from "./outline";

describe("extractOutline", () => {
  it("extracts headings in order and skips commented headings", () => {
    const src = [
      "\\documentclass{report}",
      "\\begin{document}",
      "\\chapter{Introduction}",
      "% \\section{Commented out}",
      "\\section*{Motivation}",
      "\\subsection[Short]{Detailed Background}",
      "\\subsubsection{Scope}",
      "\\end{document}",
    ].join("\n");

    expect(extractOutline(src)).toEqual([
      { level: 1, kind: "chapter", title: "Introduction", line: 3 },
      { level: 2, kind: "section", title: "Motivation", line: 5 },
      { level: 3, kind: "subsection", title: "Detailed Background", line: 6 },
      { level: 4, kind: "subsubsection", title: "Scope", line: 7 },
    ]);
  });
});
