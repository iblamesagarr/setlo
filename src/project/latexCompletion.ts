import {
  autocompletion,
  snippet,
  type Completion,
  type CompletionContext,
  type CompletionResult,
} from "@codemirror/autocomplete";
import type { Extension } from "@codemirror/state";

export interface BibKeyInfo {
  key: string;
  entryType: string;
  title?: string;
}

export interface ProjectCompletionIndex {
  labels: string[];
  citations: BibKeyInfo[];
}

function stripLatexComments(source: string): string {
  return source
    .split(/\r?\n/)
    .map((line) => {
      for (let i = 0; i < line.length; i += 1) {
        if (line[i] === "%") {
          let slashes = 0;
          let j = i - 1;
          while (j >= 0 && line[j] === "\\") {
            slashes += 1;
            j -= 1;
          }
          if (slashes % 2 === 0) {
            return line.slice(0, i);
          }
        }
      }
      return line;
    })
    .join("\n");
}

export function scanLabels(texSources: string[]): string[] {
  const seen = new Set<string>();
  const labelRe = /\\label\s*\{\s*([^}\s]+)\s*\}/g;
  for (const raw of texSources) {
    const clean = stripLatexComments(raw);
    let m: RegExpExecArray | null;
    while ((m = labelRe.exec(clean)) !== null) {
      seen.add(m[1]);
    }
  }
  return Array.from(seen).sort((a, b) => a.localeCompare(b));
}

export function scanBibKeys(bibSources: string[]): BibKeyInfo[] {
  const byKey = new Map<string, BibKeyInfo>();
  const entryRe = /@([a-zA-Z]+)\s*\{\s*([^,\s]+)\s*,/g;

  for (const raw of bibSources) {
    let m: RegExpExecArray | null;
    while ((m = entryRe.exec(raw)) !== null) {
      const entryType = m[1].toLowerCase();
      if (entryType === "comment" || entryType === "preamble" || entryType === "string") {
        continue;
      }
      const key = m[2];
      const windowSlice = raw.slice(m.index, m.index + 600);
      const titleMatch = /\btitle\s*=\s*(?:\{([^}]+)\}|"([^"]+)")/i.exec(windowSlice);
      const title = (titleMatch?.[1] ?? titleMatch?.[2])?.replace(/\s+/g, " ").trim();
      if (!byKey.has(key)) {
        byKey.set(key, { key, entryType, title });
      }
    }
  }

  return Array.from(byKey.values()).sort((a, b) => a.key.localeCompare(b.key));
}

const ENVIRONMENTS = [
  "document",
  "figure",
  "table",
  "tabular",
  "tabularx",
  "equation",
  "equation*",
  "align",
  "align*",
  "itemize",
  "enumerate",
  "description",
  "abstract",
  "theorem",
  "lemma",
  "proof",
  "quote",
  "center",
  "minipage",
  "verbatim",
  "frame",
];

const COMMAND_COMPLETIONS: Completion[] = [
  { label: "\\documentclass", type: "keyword", detail: "Document class" },
  { label: "\\usepackage", type: "keyword", detail: "Load package" },
  { label: "\\section", type: "keyword", detail: "Section heading" },
  { label: "\\subsection", type: "keyword", detail: "Subsection heading" },
  { label: "\\subsubsection", type: "keyword", detail: "Subsubsection heading" },
  { label: "\\chapter", type: "keyword", detail: "Chapter heading" },
  { label: "\\textbf", type: "function", detail: "Bold text" },
  { label: "\\textit", type: "function", detail: "Italic text" },
  { label: "\\emph", type: "function", detail: "Emphasis" },
  { label: "\\texttt", type: "function", detail: "Monospace text" },
  { label: "\\underline", type: "function", detail: "Underline text" },
  { label: "\\label", type: "function", detail: "Anchor for \\ref" },
  { label: "\\ref", type: "function", detail: "Cross-reference" },
  { label: "\\eqref", type: "function", detail: "Equation reference" },
  { label: "\\autoref", type: "function", detail: "Named reference" },
  { label: "\\pageref", type: "function", detail: "Page reference" },
  { label: "\\cite", type: "function", detail: "Citation" },
  { label: "\\citep", type: "function", detail: "Parenthetical citation" },
  { label: "\\citet", type: "function", detail: "Textual citation" },
  { label: "\\includegraphics", type: "function", detail: "Insert figure image" },
  { label: "\\caption", type: "function", detail: "Figure or table caption" },
  { label: "\\centering", type: "keyword", detail: "Center current float" },
  { label: "\\footnote", type: "function", detail: "Footnote text" },
  { label: "\\url", type: "function", detail: "Formatted URL" },
  { label: "\\href", type: "function", detail: "Hyperlink" },
  { label: "\\input", type: "keyword", detail: "Include .tex file" },
  { label: "\\include", type: "keyword", detail: "Include chapter file" },
  { label: "\\bibliography", type: "keyword", detail: "BibTeX file" },
  { label: "\\bibliographystyle", type: "keyword", detail: "Bibliography style" },
  { label: "\\toprule", type: "keyword", detail: "booktabs top rule" },
  { label: "\\midrule", type: "keyword", detail: "booktabs mid rule" },
  { label: "\\bottomrule", type: "keyword", detail: "booktabs bottom rule" },
  { label: "\\item", type: "keyword", detail: "List item" },
  { label: "\\frac", type: "function", detail: "Fraction" },
  { label: "\\sqrt", type: "function", detail: "Square root" },
  { label: "\\sum", type: "variable", detail: "Summation" },
  { label: "\\int", type: "variable", detail: "Integral" },
  { label: "\\lim", type: "variable", detail: "Limit" },
  { label: "\\infty", type: "constant", detail: "Infinity" },
  { label: "\\alpha", type: "constant", detail: "Greek alpha" },
  { label: "\\beta", type: "constant", detail: "Greek beta" },
  { label: "\\gamma", type: "constant", detail: "Greek gamma" },
  { label: "\\delta", type: "constant", detail: "Greek delta" },
  { label: "\\theta", type: "constant", detail: "Greek theta" },
  { label: "\\lambda", type: "constant", detail: "Greek lambda" },
  { label: "\\sigma", type: "constant", detail: "Greek sigma" },
  { label: "\\begin", type: "keyword", detail: "Begin environment" },
  { label: "\\end", type: "keyword", detail: "End environment" },
];

const SNIPPET_COMPLETIONS: Completion[] = [
  {
    label: "fig",
    type: "snippet",
    detail: "Figure float",
    apply: snippet(
      "\\begin{figure}[htbp]\n  \\centering\n  \\includegraphics[width=${1:0.8}\\linewidth]{${2:figure.png}}\n  \\caption{${3:Caption text}}\n  \\label{fig:${4:label}}\n\\end{figure}",
    ),
  },
  {
    label: "tab",
    type: "snippet",
    detail: "booktabs table",
    apply: snippet(
      "\\begin{table}[htbp]\n  \\centering\n  \\caption{${1:Table caption}}\n  \\label{tab:${2:label}}\n  \\begin{tabular}{${3:lcc}}\n    \\toprule\n    ${4:Header A} & ${5:Header B} & ${6:Header C} \\\\\n    \\midrule\n    ${7:1} & ${8:2} & ${9:3} \\\\\n    \\bottomrule\n  \\end{tabular}\n\\end{table}",
    ),
  },
  {
    label: "eq",
    type: "snippet",
    detail: "Numbered equation",
    apply: snippet(
      "\\begin{equation}\n  ${1:E = mc^2}\n  \\label{eq:${2:label}}\n\\end{equation}",
    ),
  },
  {
    label: "ali",
    type: "snippet",
    detail: "Aligned equations",
    apply: snippet("\\begin{align}\n  ${1:a} &= ${2:b} \\\\\n  ${3:c} &= ${4:d}\n\\end{align}"),
  },
  {
    label: "item",
    type: "snippet",
    detail: "Bullet list",
    apply: snippet("\\begin{itemize}\n  \\item ${1:First item}\n  \\item ${2:Second item}\n\\end{itemize}"),
  },
  {
    label: "enum",
    type: "snippet",
    detail: "Numbered list",
    apply: snippet("\\begin{enumerate}\n  \\item ${1:First step}\n  \\item ${2:Second step}\n\\end{enumerate}"),
  },
  {
    label: "sec",
    type: "snippet",
    detail: "Section + label",
    apply: snippet("\\section{${1:Title}}\n\\label{sec:${2:label}}\n${3}"),
  },
];

export function matchCompletionContext(
  lineBeforeCursor: string,
): { kind: "ref" | "cite" | "env" | "command"; prefix: string } | null {
  const refMatch = /\\(?:eq|page|auto|c|C)?ref\s*\{([^}]*)$/.exec(lineBeforeCursor);
  if (refMatch) {
    return { kind: "ref", prefix: refMatch[1] };
  }

  const citeMatch =
    /\\(?:cite|citep|citet|parencite|textcite|autocite)(?:\[[^\]]*\])*\s*\{([^}]*)$/.exec(
      lineBeforeCursor,
    );
  if (citeMatch) {
    const lastPart = citeMatch[1].split(",").pop() ?? "";
    return { kind: "cite", prefix: lastPart.trimStart() };
  }

  const envMatch = /\\begin\s*\{([^}]*)$/.exec(lineBeforeCursor);
  if (envMatch) {
    return { kind: "env", prefix: envMatch[1] };
  }

  const cmdMatch = /(\\[a-zA-Z@]*)$/.exec(lineBeforeCursor);
  if (cmdMatch) {
    return { kind: "command", prefix: cmdMatch[1] };
  }

  return null;
}

export function createLatexCompletionExtension(
  getIndex: () => ProjectCompletionIndex,
): Extension {
  const source = (context: CompletionContext): CompletionResult | null => {
    const line = context.state.doc.lineAt(context.pos);
    const before = line.text.slice(0, context.pos - line.from);
    const matched = matchCompletionContext(before);

    if (matched) {
      const from = context.pos - matched.prefix.length;
      const index = getIndex();

      if (matched.kind === "ref") {
        if (index.labels.length === 0) return null;
        return {
          from,
          options: index.labels.map((label) => ({
            label,
            type: "constant",
            detail: "label",
          })),
        };
      }

      if (matched.kind === "cite") {
        if (index.citations.length === 0) return null;
        return {
          from,
          options: index.citations.map((entry) => ({
            label: entry.key,
            type: "variable",
            detail: entry.entryType,
            info: entry.title,
          })),
        };
      }

      if (matched.kind === "env") {
        return {
          from,
          options: ENVIRONMENTS.map((env) => ({
            label: env,
            type: "type",
            apply: snippet(`${env}}\n  \${1}\n\\end{${env}`),
          })),
        };
      }

      return {
        from,
        options: COMMAND_COMPLETIONS,
      };
    }

    const snippetWord = context.matchBefore(/\b(?:fig|tab|eq|ali|item|enum|sec)$/);
    if (snippetWord && context.explicit) {
      return {
        from: snippetWord.from,
        options: SNIPPET_COMPLETIONS,
      };
    }
    if (snippetWord && snippetWord.to - snippetWord.from >= 2) {
      return {
        from: snippetWord.from,
        options: SNIPPET_COMPLETIONS,
      };
    }

    return null;
  };

  return autocompletion({
    override: [source],
    activateOnTyping: true,
    icons: false,
  });
}
