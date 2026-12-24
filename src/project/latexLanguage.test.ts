import { describe, expect, it } from "vitest";
import { tokenizeLatexLine } from "./latexLanguage";

describe("tokenizeLatexLine", () => {
  it("highlights structure commands, braces, and comments", () => {
    const spans = tokenizeLatexLine("\\section{Results} % draft note");
    expect(spans).toEqual([
      { text: "\\section", token: "meta" },
      { text: "{", token: "brace" },
      { text: "Results", token: null },
      { text: "}", token: "brace" },
      { text: " ", token: null },
      { text: "% draft note", token: "comment" },
    ]);
  });

  it("recognizes environment names inside \\begin{...}", () => {
    const spans = tokenizeLatexLine("\\begin{equation*}");
    expect(spans).toEqual([
      { text: "\\begin", token: "meta" },
      { text: "{", token: "brace" },
      { text: "equation*", token: "atom" },
      { text: "}", token: "brace" },
    ]);
  });

  it("tracks inline math mode without confusing escaped percent or dollar", () => {
    const spans = tokenizeLatexLine("Rate is 50\\% when $x + 1$ holds.");
    const tokens = spans.map((s) => `${s.text}:${s.token ?? "text"}`);
    expect(tokens).toContain("\\%:escape");
    expect(tokens).toContain("$:string");
    expect(tokens).toContain("x:string");
    expect(tokens).toContain("1:string");
    expect(tokens).toContain("holds.:text");
  });

  it("highlights optional brackets and regular commands", () => {
    const spans = tokenizeLatexLine("\\includegraphics[width=0.8\\linewidth]{fig.png}");
    expect(spans[0]).toEqual({ text: "\\includegraphics", token: "keyword" });
    expect(spans[1]).toEqual({ text: "[", token: "squareBracket" });
    expect(spans.some((s) => s.text === "\\linewidth" && s.token === "keyword")).toBe(true);
    expect(spans.some((s) => s.text === "]" && s.token === "squareBracket")).toBe(true);
  });
});
