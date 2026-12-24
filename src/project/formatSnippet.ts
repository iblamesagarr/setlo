export type FormatKind =
  | "bold"
  | "italic"
  | "underline"
  | "code"
  | "inlineMath"
  | "section"
  | "subsection"
  | "itemize"
  | "enumerate"
  | "figure"
  | "cite"
  | "ref";

export interface FormatEditResult {
  from: number;
  to: number;
  insert: string;
  anchor: number;
  head: number;
}

export interface SpecialSymbol {
  label: string;
  latex: string;
  group: "Greek" | "Relations" | "Operators" | "Arrows";
}

export const SPECIAL_SYMBOLS: SpecialSymbol[] = [
  // Greek
  { group: "Greek", label: "α", latex: "\\alpha" },
  { group: "Greek", label: "β", latex: "\\beta" },
  { group: "Greek", label: "γ", latex: "\\gamma" },
  { group: "Greek", label: "δ", latex: "\\delta" },
  { group: "Greek", label: "ε", latex: "\\varepsilon" },
  { group: "Greek", label: "θ", latex: "\\theta" },
  { group: "Greek", label: "λ", latex: "\\lambda" },
  { group: "Greek", label: "μ", latex: "\\mu" },
  { group: "Greek", label: "π", latex: "\\pi" },
  { group: "Greek", label: "ρ", latex: "\\rho" },
  { group: "Greek", label: "σ", latex: "\\sigma" },
  { group: "Greek", label: "φ", latex: "\\varphi" },
  { group: "Greek", label: "ω", latex: "\\omega" },
  { group: "Greek", label: "Δ", latex: "\\Delta" },
  { group: "Greek", label: "Σ", latex: "\\Sigma" },
  { group: "Greek", label: "Ω", latex: "\\Omega" },
  // Relations
  { group: "Relations", label: "≤", latex: "\\leq" },
  { group: "Relations", label: "≥", latex: "\\geq" },
  { group: "Relations", label: "≠", latex: "\\neq" },
  { group: "Relations", label: "≈", latex: "\\approx" },
  { group: "Relations", label: "≡", latex: "\\equiv" },
  { group: "Relations", label: "∝", latex: "\\propto" },
  { group: "Relations", label: "∈", latex: "\\in" },
  { group: "Relations", label: "∉", latex: "\\notin" },
  { group: "Relations", label: "⊂", latex: "\\subset" },
  { group: "Relations", label: "⊆", latex: "\\subseteq" },
  // Operators
  { group: "Operators", label: "±", latex: "\\pm" },
  { group: "Operators", label: "×", latex: "\\times" },
  { group: "Operators", label: "÷", latex: "\\div" },
  { group: "Operators", label: "·", latex: "\\cdot" },
  { group: "Operators", label: "∂", latex: "\\partial" },
  { group: "Operators", label: "∇", latex: "\\nabla" },
  { group: "Operators", label: "∞", latex: "\\infty" },
  { group: "Operators", label: "∑", latex: "\\sum" },
  { group: "Operators", label: "∏", latex: "\\prod" },
  { group: "Operators", label: "∫", latex: "\\int" },
  // Arrows
  { group: "Arrows", label: "→", latex: "\\to" },
  { group: "Arrows", label: "←", latex: "\\leftarrow" },
  { group: "Arrows", label: "↔", latex: "\\leftrightarrow" },
  { group: "Arrows", label: "⇒", latex: "\\Rightarrow" },
  { group: "Arrows", label: "⇔", latex: "\\Leftrightarrow" },
  { group: "Arrows", label: "↦", latex: "\\mapsto" },
];

function wrapCommand(
  selected: string,
  from: number,
  to: number,
  prefix: string,
  suffix: string,
): FormatEditResult {
  const insert = `${prefix}${selected}${suffix}`;
  if (selected.length > 0) {
    return {
      from,
      to,
      insert,
      anchor: from + prefix.length,
      head: from + prefix.length + selected.length,
    };
  }
  const cursor = from + prefix.length;
  return { from, to, insert, anchor: cursor, head: cursor };
}

export function computeFormatEdit(
  doc: string,
  from: number,
  to: number,
  kind: FormatKind,
): FormatEditResult {
  const start = Math.max(0, Math.min(from, to));
  const end = Math.max(0, Math.max(from, to));
  const selected = doc.slice(start, end);

  switch (kind) {
    case "bold":
      return wrapCommand(selected, start, end, "\\textbf{", "}");
    case "italic":
      return wrapCommand(selected, start, end, "\\textit{", "}");
    case "underline":
      return wrapCommand(selected, start, end, "\\underline{", "}");
    case "code":
      return wrapCommand(selected, start, end, "\\texttt{", "}");
    case "inlineMath":
      return wrapCommand(selected, start, end, "$", "$");
    case "section":
      return wrapCommand(selected, start, end, "\\section{", "}");
    case "subsection":
      return wrapCommand(selected, start, end, "\\subsection{", "}");
    case "cite":
      return wrapCommand(selected, start, end, "\\cite{", "}");
    case "ref":
      return wrapCommand(selected, start, end, "\\ref{", "}");
    case "itemize":
    case "enumerate": {
      const env = kind;
      const body = selected.trim()
        ? selected
            .split(/\r?\n/)
            .filter((line) => line.trim().length > 0)
            .map((line) => `  \\item ${line.trim()}`)
            .join("\n")
        : "  \\item ";
      const prefix = `\\begin{${env}}\n`;
      const insert = `${prefix}${body}\n\\end{${env}}`;
      const cursor = selected.trim() ? start + insert.length : start + prefix.length + 8;
      return { from: start, to: end, insert, anchor: cursor, head: cursor };
    }
    case "figure": {
      const insert = [
        "\\begin{figure}[htbp]",
        "  \\centering",
        "  \\includegraphics[width=0.8\\linewidth]{figures/example.png}",
        "  \\caption{Caption text.}",
        "  \\label{fig:example}",
        "\\end{figure}",
      ].join("\n");
      const target = "figures/example.png";
      const offset = insert.indexOf(target);
      return {
        from: start,
        to: end,
        insert,
        anchor: start + offset,
        head: start + offset + target.length,
      };
    }
  }
}
