export type ColumnAlign = "l" | "c" | "r";

export function escapeLatexCell(raw: string): string {
  return raw
    .replace(/\\/g, "\\textbackslash{}")
    .replace(/([&%$#_{}])/g, "\\$1")
    .replace(/~/g, "\\textasciitilde{}")
    .replace(/\^/g, "\\textasciicircum{}");
}

export function parseSpreadsheetInput(raw: string): string[][] {
  const lines = raw
    .split(/\r?\n/)
    .filter((l) => l.trim().length > 0);
  if (lines.length === 0) return [];
  const delim = lines[0].includes("\t") ? "\t" : ",";
  return lines.map((line) => line.split(delim).map((cell) => cell.trim()));
}

export function buildBooktabsTable(
  raw: string,
  options: { caption?: string; label?: string; align?: ColumnAlign; headerRow?: boolean } = {},
): string {
  const rows = parseSpreadsheetInput(raw);
  if (rows.length === 0) return "";

  const cols = Math.max(...rows.map((r) => r.length));
  const align = options.align ?? "l";
  const spec = Array.from({ length: cols }, (_, i) => (i === 0 ? "l" : align)).join("");
  const headerRow = options.headerRow ?? true;

  const formatRow = (row: string[]) => {
    const padded = Array.from({ length: cols }, (_, i) => escapeLatexCell(row[i] ?? ""));
    return `    ${padded.join(" & ")} \\\\`;
  };

  const lines: string[] = [
    "\\begin{table}[htbp]",
    "  \\centering",
  ];
  if (options.caption?.trim()) {
    lines.push(`  \\caption{${escapeLatexCell(options.caption.trim())}}`);
  }
  if (options.label?.trim()) {
    lines.push(`  \\label{${options.label.trim()}}`);
  }
  lines.push(`  \\begin{tabular}{${spec}}`);
  lines.push("    \\toprule");
  if (headerRow) {
    lines.push(formatRow(rows[0]));
    lines.push("    \\midrule");
    for (const row of rows.slice(1)) {
      lines.push(formatRow(row));
    }
  } else {
    for (const row of rows) {
      lines.push(formatRow(row));
    }
  }
  lines.push("    \\bottomrule");
  lines.push("  \\end{tabular}");
  lines.push("\\end{table}");
  return lines.join("\n");
}
