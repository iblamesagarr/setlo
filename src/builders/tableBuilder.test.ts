import { describe, expect, it } from "vitest";
import { buildBooktabsTable, escapeLatexCell } from "./tableBuilder";

describe("tableBuilder", () => {
  it("escapes special LaTeX characters cleanly", () => {
    expect(escapeLatexCell("50% & $10_a")).toBe("50\\% \\& \\$10\\_a");
  });

  it("converts pasted TSV spreadsheet rows into a booktabs table", () => {
    const tsv = "Metric\tScore\tGain\nAccuracy\t94.2%\t+3.1%\nLatency\t12ms\t-4ms";
    const tex = buildBooktabsTable(tsv, {
      caption: "Benchmark Results",
      label: "tab:bench",
      align: "r",
    });
    expect(tex).toContain("\\begin{tabular}{lrr}");
    expect(tex).toContain("\\toprule");
    expect(tex).toContain("\\midrule");
    expect(tex).toContain("\\bottomrule");
    expect(tex).toContain("94.2\\%");
    expect(tex).toContain("\\label{tab:bench}");
  });
});
