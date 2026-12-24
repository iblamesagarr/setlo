export interface EquationToken {
  label: string;
  latex: string;
  group: string;
}

export const EQUATION_PALETTE: EquationToken[] = [
  { group: "Structure", label: "a/b", latex: "\\frac{a}{b}" },
  { group: "Structure", label: "√x", latex: "\\sqrt{x}" },
  { group: "Structure", label: "xⁿ", latex: "x^{n}" },
  { group: "Structure", label: "xᵢ", latex: "x_{i}" },
  { group: "Calculus", label: "∑", latex: "\\sum_{i=1}^{n}" },
  { group: "Calculus", label: "∫", latex: "\\int_{a}^{b}" },
  { group: "Calculus", label: "lim", latex: "\\lim_{x \\to \\infty}" },
  { group: "Calculus", label: "∂", latex: "\\partial" },
  { group: "Greek", label: "α", latex: "\\alpha" },
  { group: "Greek", label: "β", latex: "\\beta" },
  { group: "Greek", label: "γ", latex: "\\gamma" },
  { group: "Greek", label: "θ", latex: "\\theta" },
  { group: "Greek", label: "λ", latex: "\\lambda" },
  { group: "Greek", label: "σ", latex: "\\sigma" },
  { group: "Relations", label: "≤", latex: "\\leq" },
  { group: "Relations", label: "≥", latex: "\\geq" },
  { group: "Relations", label: "≈", latex: "\\approx" },
  { group: "Relations", label: "≠", latex: "\\neq" },
  { group: "Relations", label: "∞", latex: "\\infty" },
  { group: "Relations", label: "→", latex: "\\to" },
];

export function renderMathPreviewText(latex: string): string {
  return latex
    .replace(/\\frac\{([^}]*)\}\{([^}]*)\}/g, "($1) / ($2)")
    .replace(/\\sqrt\{([^}]*)\}/g, "√($1)")
    .replace(/\\sum_\{([^}]*)\}\^\{([^}]*)\}/g, "∑[$1 → $2]")
    .replace(/\\int_\{([^}]*)\}\^\{([^}]*)\}/g, "∫[$1..$2]")
    .replace(/\\lim_\{([^}]*)\}/g, "lim[$1]")
    .replace(/\\alpha/g, "α")
    .replace(/\\beta/g, "β")
    .replace(/\\gamma/g, "γ")
    .replace(/\\delta/g, "δ")
    .replace(/\\theta/g, "θ")
    .replace(/\\lambda/g, "λ")
    .replace(/\\sigma/g, "σ")
    .replace(/\\partial/g, "∂")
    .replace(/\\infty/g, "∞")
    .replace(/\\leq/g, "≤")
    .replace(/\\geq/g, "≥")
    .replace(/\\approx/g, "≈")
    .replace(/\\neq/g, "≠")
    .replace(/\\to/g, "→")
    .replace(/\\cdot/g, "·")
    .replace(/\\times/g, "×")
    .replace(/\s+/g, " ")
    .trim();
}

export function wrapEquationEnvironment(
  latex: string,
  mode: "equation" | "inline",
  label?: string,
): string {
  const body = latex.trim();
  if (!body) return "";
  if (mode === "inline") return `$${body}$`;
  const lines = ["\\begin{equation}", `  ${body}`];
  if (label?.trim()) lines.push(`  \\label{${label.trim()}}`);
  lines.push("\\end{equation}");
  return lines.join("\n");
}
