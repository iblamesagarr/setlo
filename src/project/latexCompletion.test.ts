import { describe, expect, it } from "vitest";
import {
  matchCompletionContext,
  scanBibKeys,
  scanLabels,
} from "./latexCompletion";

describe("latexCompletion", () => {
  it("scans unique labels while ignoring commented-out labels", () => {
    const labels = scanLabels([
      "\\label{sec:intro}\n% \\label{sec:fake}\n\\label{fig:arch}",
      "\\label{sec:intro} \\% \\label{eq:energy}",
    ]);
    expect(labels).toEqual(["eq:energy", "fig:arch", "sec:intro"]);
  });

  it("scans BibTeX citation keys and titles", () => {
    const bib = `
      @comment{ignored, title={nope}}
      @article{knuth1984,
        title = {Literate Programming},
        author = {Knuth, Donald}
      }
      @book{lamport1994,
        title="LaTeX: A Document Preparation System"
      }
    `;
    const entries = scanBibKeys([bib]);
    expect(entries).toEqual([
      { key: "knuth1984", entryType: "article", title: "Literate Programming" },
      {
        key: "lamport1994",
        entryType: "book",
        title: "LaTeX: A Document Preparation System",
      },
    ]);
  });

  it("identifies ref, cite, env, and command completion contexts", () => {
    expect(matchCompletionContext("See \\ref{fig:")).toEqual({
      kind: "ref",
      prefix: "fig:",
    });
    expect(matchCompletionContext("As shown in \\citep{knuth1984, lam")).toEqual({
      kind: "cite",
      prefix: "lam",
    });
    expect(matchCompletionContext("\\begin{eq")).toEqual({
      kind: "env",
      prefix: "eq",
    });
    expect(matchCompletionContext("Write \\subsec")).toEqual({
      kind: "command",
      prefix: "\\subsec",
    });
    expect(matchCompletionContext("Plain prose here")).toBeNull();
  });
});
