import { describe, expect, it } from "vitest";
import { applyInlineSourcePatch, isBraceBalanced } from "./pdfInlineEdit";

describe("pdfInlineEdit", () => {
  it("checks brace balance while ignoring escaped braces", () => {
    expect(isBraceBalanced("hello {world}")).toBe(true);
    expect(isBraceBalanced("price \\{10")).toBe(true);
    expect(isBraceBalanced("broken {text")).toBe(false);
    expect(isBraceBalanced("}reversed{")).toBe(false);
  });

  it("replaces an exact match and preserves leading, trailing, and consecutive spaces", () => {
    const src = "\\section{Intro}\r\nHello  world.\r\nSecond line.\r\n";
    const res = applyInlineSourcePatch(src, 2, "Hello  world", "Hi   there");
    expect(res).toEqual({
      ok: true,
      matchedLine: 2,
      nextSource: "\\section{Intro}\r\nHi   there.\r\nSecond line.\r\n",
    });
  });

  it("finds a unique match within the nearby SyncTeX window", () => {
    const src = "line 1\nline 2\nTarget phrase here.\nline 4\n";
    const res = applyInlineSourcePatch(src, 2, "Target phrase", "Updated phrase");
    expect(res).toEqual({
      ok: true,
      matchedLine: 3,
      nextSource: "line 1\nline 2\nUpdated phrase here.\nline 4\n",
    });
  });

  it("refuses unbalanced braces and ambiguous matches", () => {
    const src = "foo bar foo bar\n";
    const amb = applyInlineSourcePatch(src, 1, "foo", "baz");
    expect(amb.ok).toBe(false);

    const unbalanced = applyInlineSourcePatch("Hello world\n", 1, "Hello", "\\textbf{Hi");
    expect(unbalanced.ok).toBe(false);
    if (!unbalanced.ok) {
      expect(unbalanced.reason).toContain("braces");
    }
  });
});
