import { describe, expect, it } from "vitest";
import { renderMathPreviewText, wrapEquationEnvironment } from "./equationBuilder";

describe("equationBuilder", () => {
  it("renders readable live math preview text", () => {
    expect(renderMathPreviewText("\\frac{1}{\\sigma} \\sum_{i=1}^{n} \\alpha_i")).toBe(
      "(1) / (σ) ∑[i=1 → n] α_i",
    );
  });

  it("wraps equations in inline or numbered equation environments", () => {
    expect(wrapEquationEnvironment("E = mc^2", "inline")).toBe("$E = mc^2$");
    expect(wrapEquationEnvironment("E = mc^2", "equation", "eq:energy")).toContain(
      "\\label{eq:energy}",
    );
  });
});
