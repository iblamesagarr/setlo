export interface OutlineHeading {
  level: 0 | 1 | 2 | 3 | 4;
  kind: "part" | "chapter" | "section" | "subsection" | "subsubsection";
  title: string;
  line: number;
}

const HEADING_LEVEL: Record<OutlineHeading["kind"], OutlineHeading["level"]> = {
  part: 0,
  chapter: 1,
  section: 2,
  subsection: 3,
  subsubsection: 4,
};

function stripLineComment(line: string): string {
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
}

export function extractOutline(source: string): OutlineHeading[] {
  const headings: OutlineHeading[] = [];
  const headingRe =
    /\\(part|chapter|section|subsection|subsubsection)\*?(?:\[[^\]]*\])?\s*\{([^}]+)\}/;
  const lines = source.split(/\r?\n/);

  for (let i = 0; i < lines.length; i += 1) {
    const clean = stripLineComment(lines[i]);
    const match = headingRe.exec(clean);
    if (!match) continue;
    const kind = match[1] as OutlineHeading["kind"];
    const title = match[2].replace(/\s+/g, " ").trim();
    if (!title) continue;
    headings.push({
      level: HEADING_LEVEL[kind],
      kind,
      title,
      line: i + 1,
    });
  }

  return headings;
}
