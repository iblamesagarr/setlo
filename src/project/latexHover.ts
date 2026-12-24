export interface CitationMeta {
  key: string;
  title?: string;
  author?: string;
  year?: string;
}

export interface LabelMeta {
  label: string;
  file: string;
  line: number;
  context?: string;
}

export interface HoverCardInfo {
  kind: "citation" | "reference";
  heading: string;
  body: string;
  meta?: string;
  fromCol: number;
  toCol: number;
}

export function extractBibCitationDetails(
  bibSources: string[],
): Record<string, CitationMeta> {
  const map: Record<string, CitationMeta> = {};
  for (const raw of bibSources) {
    const entryRe = /@\w+\s*\{\s*([^,\s]+)\s*,([\s\S]*?)(?=\n@|\s*$)/g;
    let match: RegExpExecArray | null;
    while ((match = entryRe.exec(raw)) !== null) {
      const key = match[1].trim();
      const body = match[2];
      const title = extractBibField(body, "title");
      const author = extractBibField(body, "author");
      const year = extractBibField(body, "year");
      if (key) {
        map[key] = { key, title, author, year };
      }
    }
  }
  return map;
}

function extractBibField(body: string, field: string): string | undefined {
  const re = new RegExp(`\\b${field}\\s*=\\s*(?:\\{([^}]*)\\}|"([^"]*)"|(\\d+))`, "i");
  const m = re.exec(body);
  if (!m) return undefined;
  return (m[1] ?? m[2] ?? m[3] ?? "").replace(/\s+/g, " ").trim() || undefined;
}

export function extractLabelDetails(
  texEntries: Array<{ path: string; content: string }>,
): Record<string, LabelMeta> {
  const map: Record<string, LabelMeta> = {};
  for (const entry of texEntries) {
    const lines = entry.content.split(/\r?\n/);
    let lastContext = "";
    for (let i = 0; i < lines.length; i += 1) {
      const line = lines[i];
      const cap = /\\caption(?:\[[^\]]*\])?\{([^}]*)\}/.exec(line);
      if (cap) lastContext = cap[1].trim();
      const sec = /\\(?:chapter|section|subsection|subsubsection)\*?\{([^}]*)\}/.exec(line);
      if (sec) lastContext = sec[1].trim();

      const lblRe = /\\label\{([^}]+)\}/g;
      let m: RegExpExecArray | null;
      while ((m = lblRe.exec(line)) !== null) {
        const label = m[1].trim();
        if (label) {
          map[label] = {
            label,
            file: entry.path,
            line: i + 1,
            context: lastContext || line.trim().slice(0, 90),
          };
        }
      }
    }
  }
  return map;
}

export function resolveLatexHover(
  lineText: string,
  col: number,
  citationDetails: Record<string, CitationMeta>,
  labelDetails: Record<string, LabelMeta>,
): HoverCardInfo | null {
  const citeRe = /\\(?:cite|citep|citet|autocite|textcite|parencite)\*?\{([^}]+)\}/g;
  let m: RegExpExecArray | null;
  while ((m = citeRe.exec(lineText)) !== null) {
    const start = m.index;
    const end = m.index + m[0].length;
    if (col >= start && col <= end) {
      const keys = m[1].split(",").map((k) => k.trim()).filter(Boolean);
      const first = keys[0];
      const found = keys.map((k) => citationDetails[k]).filter(Boolean);
      if (found.length > 0) {
        const lines = found.map((c) => {
          const bits = [c.title, c.author, c.year].filter(Boolean);
          return bits.length > 0 ? bits.join(" — ") : c.key;
        });
        return {
          kind: "citation",
          heading: found.map((c) => c.key).join(", "),
          body: lines.join("\n"),
          meta: "BibTeX citation",
          fromCol: start,
          toCol: end,
        };
      }
      return {
        kind: "citation",
        heading: first ?? "Citation",
        body: "Not found in project .bib files.",
        meta: "Missing citation",
        fromCol: start,
        toCol: end,
      };
    }
  }

  const refRe = /\\(?:ref|eqref|pageref|autoref|cref|Cref)\{([^}]+)\}/g;
  while ((m = refRe.exec(lineText)) !== null) {
    const start = m.index;
    const end = m.index + m[0].length;
    if (col >= start && col <= end) {
      const key = m[1].split(",")[0]?.trim() ?? "";
      const info = labelDetails[key];
      if (info) {
        return {
          kind: "reference",
          heading: key,
          body: info.context ?? `Defined in ${info.file}`,
          meta: `${info.file}:${info.line}`,
          fromCol: start,
          toCol: end,
        };
      }
      return {
        kind: "reference",
        heading: key || "Reference",
        body: "No matching \\label found in project .tex files.",
        meta: "Undefined label",
        fromCol: start,
        toCol: end,
      };
    }
  }
  return null;
}

export interface MathSpanMatch {
  latex: string;
  displayMode: boolean;
  from: number;
  to: number;
}

/**
 * Detects an inline `$...$`, display `$$...$$`, or `\begin{equation}...\end{equation}`
 * math span covering the character offset `pos`.
 */
export function extractMathAtOffset(
  docText: string,
  pos: number,
): MathSpanMatch | null {
  const displayRe = /\$\$([\s\S]+?)\$\$|\\begin\{equation\*?\}([\s\S]+?)\\end\{equation\*?\}/g;
  let m: RegExpExecArray | null;
  while ((m = displayRe.exec(docText)) !== null) {
    const start = m.index;
    const end = m.index + m[0].length;
    if (pos >= start && pos <= end) {
      const inner = (m[1] ?? m[2] ?? "").replace(/\\label\{[^}]*\}/g, "").trim();
      if (inner) {
        return { latex: inner, displayMode: true, from: start, to: end };
      }
    }
  }

  const inlineRe = /(?<!\\)\$([^$\n]+?)(?<!\\)\$/g;
  while ((m = inlineRe.exec(docText)) !== null) {
    const start = m.index;
    const end = m.index + m[0].length;
    if (pos >= start && pos <= end) {
      const inner = m[1].trim();
      if (inner) {
        return { latex: inner, displayMode: false, from: start, to: end };
      }
    }
  }
  return null;
}
