import { describe, expect, it } from "vitest";
import { fuzzyFilterFiles } from "./QuickOpenModal";

describe("QuickOpenModal fuzzy filter", () => {
  it("matches exact prefixes first and supports subsequence queries", () => {
    const files = ["main.tex", "chapters/results.tex", "refs.bib", "figures/arch.png"];
    expect(fuzzyFilterFiles(files, "main")).toEqual(["main.tex"]);
    expect(fuzzyFilterFiles(files, "chrs")).toEqual(["chapters/results.tex"]);
    expect(fuzzyFilterFiles(files, "missing")).toEqual([]);
  });
});
