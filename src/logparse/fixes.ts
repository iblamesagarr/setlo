import { guardPdfTexUnicodeLines } from "../compile/viewState";
import type { LogCard } from "./types";

export interface AppliedFixResult {
  changed: boolean;
  content: string;
  reason?: string;
}

function replaceFirstUnescapedAmpersand(line: string): {
  changed: boolean;
  line: string;
} {
  for (let i = 0; i < line.length; i += 1) {
    if (line[i] === "%") {
      break;
    }
    if (line[i] === "&") {
      let slashes = 0;
      let j = i - 1;
      while (j >= 0 && line[j] === "\\") {
        slashes += 1;
        j -= 1;
      }
      if (slashes % 2 === 0) {
        return {
          changed: true,
          line: `${line.slice(0, i)}\\&${line.slice(i + 1)}`,
        };
      }
    }
  }
  return { changed: false, line };
}

/** Deterministic, reversible one-click source fixes for safe Error Coach cards. */
export function applyDiagnosticFix(
  source: string,
  card: LogCard,
): AppliedFixResult {
  const fix = card.fix;
  if (!fix) {
    return { changed: false, content: source, reason: "No automatic fix is available." };
  }

  if (fix.kind === "guard_pdftex_unicode") {
    const res = guardPdfTexUnicodeLines(source);
    return res.changed
      ? { changed: true, content: res.content }
      : {
          changed: false,
          content: source,
          reason: "No unguarded glyphtounicode or \\pdfgentounicode lines found.",
        };
  }

  const eol = source.includes("\r\n") ? "\r\n" : "\n";
  const lines = source.split(/\r?\n/);

  if (fix.kind === "lowercase_package" && fix.target && fix.replacement) {
    const needle = fix.target;
    const lower = fix.replacement;
    let changed = false;
    const next = lines.map((line) => {
      if (changed || !line.includes("\\usepackage")) return line;
      const idx = line.indexOf(needle);
      if (idx === -1) return line;
      changed = true;
      return `${line.slice(0, idx)}${lower}${line.slice(idx + needle.length)}`;
    });
    return changed
      ? { changed: true, content: next.join(eol) }
      : { changed: false, content: source, reason: `Could not find \\usepackage{${needle}}.` };
  }

  if (fix.kind === "fix_end_env" && fix.target && fix.replacement) {
    const targetToken = `\\end{${fix.target}}`;
    const replacementToken = `\\end{${fix.replacement}}`;
    const preferredIdx = card.line ? Math.max(0, Math.min(lines.length - 1, card.line - 1)) : -1;

    if (preferredIdx >= 0 && lines[preferredIdx].includes(targetToken)) {
      lines[preferredIdx] = lines[preferredIdx].replace(targetToken, replacementToken);
      return { changed: true, content: lines.join(eol) };
    }

    for (let i = 0; i < lines.length; i += 1) {
      if (lines[i].includes(targetToken)) {
        lines[i] = lines[i].replace(targetToken, replacementToken);
        return { changed: true, content: lines.join(eol) };
      }
    }
    return { changed: false, content: source, reason: `Could not locate ${targetToken}.` };
  }

  if (fix.kind === "escape_ampersand") {
    if (!card.line || card.line < 1 || card.line > lines.length) {
      return { changed: false, content: source, reason: "Line number unknown; edit manually." };
    }
    const idx = card.line - 1;
    const replaced = replaceFirstUnescapedAmpersand(lines[idx]);
    if (!replaced.changed) {
      return {
        changed: false,
        content: source,
        reason: "No unescaped & found on that line.",
      };
    }
    lines[idx] = replaced.line;
    return { changed: true, content: lines.join(eol) };
  }

  return { changed: false, content: source, reason: "Unsupported fix action." };
}
