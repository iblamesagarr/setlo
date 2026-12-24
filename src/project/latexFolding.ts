/**
 * Pure LaTeX fold-range detector for CodeMirror 6 foldService.
 * Supports nested \begin{env}...\end{env} blocks and heading sections.
 */

const HEADING_LEVELS: Record<string, number> = {
  part: 0,
  chapter: 1,
  section: 2,
  subsection: 3,
  subsubsection: 4,
  paragraph: 5,
};

function stripComment(line: string): string {
  for (let i = 0; i < line.length; i += 1) {
    if (line[i] === "%" && (i === 0 || line[i - 1] !== "\\")) {
      return line.slice(0, i);
    }
  }
  return line;
}

export interface FoldRangeLines {
  fromLine: number; // 0-indexed start line
  toLine: number; // 0-indexed inclusive end line
}

export function findLatexFoldRange(
  lines: string[],
  startLine: number,
): FoldRangeLines | null {
  if (startLine < 0 || startLine >= lines.length) return null;
  const cleaned = stripComment(lines[startLine]);

  // 1) \begin{env} ... matching \end{env}
  const beginMatch = /\\begin\{([A-Za-z*]+)\}/.exec(cleaned);
  if (beginMatch) {
    const env = beginMatch[1];
    // Skip single-line \begin{env}...\end{env}
    if (cleaned.includes(`\\end{${env}}`)) return null;
    let depth = 1;
    for (let i = startLine + 1; i < lines.length; i += 1) {
      const l = stripComment(lines[i]);
      const begins = l.match(new RegExp(`\\\\begin\\{${env.replace("*", "\\*")}\\}`, "g"));
      const ends = l.match(new RegExp(`\\\\end\\{${env.replace("*", "\\*")}\\}`, "g"));
      depth += (begins?.length ?? 0) - (ends?.length ?? 0);
      if (depth <= 0) {
        if (i > startLine) return { fromLine: startLine, toLine: i - 1 };
        return null;
      }
    }
    return null;
  }

  // 2) Section headings fold until next heading of same/higher rank or \end{document}.
  const headMatch = /\\(part|chapter|section|subsection|subsubsection|paragraph)\*?\{/.exec(
    cleaned,
  );
  if (headMatch) {
    const level = HEADING_LEVELS[headMatch[1]];
    let endLine = lines.length - 1;
    for (let i = startLine + 1; i < lines.length; i += 1) {
      const l = stripComment(lines[i]);
      if (l.includes("\\end{document}")) {
        endLine = i - 1;
        break;
      }
      const nextHead = /\\(part|chapter|section|subsection|subsubsection|paragraph)\*?\{/.exec(l);
      if (nextHead && HEADING_LEVELS[nextHead[1]] <= level) {
        endLine = i - 1;
        break;
      }
    }
    // Trim trailing blank lines.
    while (endLine > startLine && lines[endLine].trim() === "") {
      endLine -= 1;
    }
    if (endLine > startLine) {
      return { fromLine: startLine, toLine: endLine };
    }
  }

  return null;
}
