import type { FileNode } from "../project/types";
import type { PdfSearchMatch } from "./types";

export const MIN_ZOOM = 0.5;
export const MAX_ZOOM = 4.0;
const ZOOM_STEPS = [0.5, 0.75, 0.9, 1.0, 1.15, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0];

export function clampZoom(zoom: number): number {
  if (!Number.isFinite(zoom)) return 1.0;
  return Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, Math.round(zoom * 100) / 100));
}

export function stepZoom(current: number, direction: "in" | "out"): number {
  const rounded = clampZoom(current);
  if (direction === "in") {
    for (const step of ZOOM_STEPS) {
      if (step > rounded + 0.001) return step;
    }
    return MAX_ZOOM;
  }
  for (let i = ZOOM_STEPS.length - 1; i >= 0; i -= 1) {
    if (ZOOM_STEPS[i] < rounded - 0.001) return ZOOM_STEPS[i];
  }
  return MIN_ZOOM;
}

export function computeFitScale(
  containerWidth: number,
  pageWidthPoints: number,
  paddingPx = 48,
): number {
  if (containerWidth <= 0 || pageWidthPoints <= 0) return 1.0;
  const usable = Math.max(120, containerWidth - paddingPx);
  return clampZoom(usable / pageWidthPoints);
}

export function rotateQuarterTurn(rotationDeg: number): number {
  const normalized = ((rotationDeg % 360) + 360) % 360;
  return (normalized + 90) % 360;
}

export function clampPage(pageNumber: number, numPages: number): number {
  if (numPages <= 0) return 1;
  return Math.max(1, Math.min(numPages, Math.floor(pageNumber)));
}

export function collectTexFiles(nodes: FileNode[]): string[] {
  const results: string[] = [];
  const visit = (list: FileNode[]) => {
    for (const node of list) {
      if (node.kind === "dir" && node.children) {
        visit(node.children);
      } else if (node.kind === "file" && node.path.toLowerCase().endsWith(".tex")) {
        results.push(node.path);
      }
    }
  };
  visit(nodes);
  return results;
}

export function pickDefaultEntryTex(
  texFiles: string[],
  activePath: string | null,
): string | null {
  if (texFiles.length === 0) return null;
  const main = texFiles.find((p) => p.toLowerCase() === "main.tex");
  if (main) return main;
  if (activePath && texFiles.includes(activePath)) return activePath;
  const rootTex = texFiles.find((p) => !p.includes("/"));
  return rootTex ?? texFiles[0];
}

/**
 * Returns true if the TeX source declares a \documentclass or \begin{document}
 * outside of comments (including multi-line \documentclass[...]{...}), meaning
 * it is a standalone document rather than an \input{} chapter fragment.
 */
export function hasDocumentClass(source: string): boolean {
  const uncommented = source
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
          if (slashes % 2 === 0) return line.slice(0, i);
        }
      }
      return line;
    })
    .join("\n");

  if (/\\documentclass\s*(\[[\s\S]*?\])?\s*\{/.test(uncommented)) {
    return true;
  }
  return /\\begin\s*\{\s*document\s*\}/.test(uncommented);
}

/**
 * Decides which .tex entry file should be targeted when the user focuses a file.
 * Standalone files (with \documentclass) become the active target; partial chapter
 * files keep the current entry file (e.g. main.tex).
 */
export function resolveEntryOnFocus(
  relPath: string,
  content: string,
  currentEntry: string | null,
): string | null {
  if (!relPath.toLowerCase().endsWith(".tex")) return currentEntry;
  if (hasDocumentClass(content)) return relPath;
  return currentEntry ?? relPath;
}

/**
 * Picks the .tex file to compile for a manual Ctrl+S / Compile / Auto-compile action.
 * Always prioritizes an explicit target (e.g. dropdown), then the active tab when it is
 * a standalone \documentclass document, then the stored entryPath, then the project default.
 */
export function chooseCompileTarget(
  explicitEntry: string | undefined,
  activeTab: { path: string; content: string } | null,
  currentEntry: string | null,
  texFiles: string[],
): string | null {
  if (explicitEntry) return explicitEntry;
  if (
    activeTab &&
    activeTab.path.toLowerCase().endsWith(".tex") &&
    hasDocumentClass(activeTab.content)
  ) {
    return activeTab.path;
  }
  return currentEntry ?? pickDefaultEntryTex(texFiles, activeTab?.path ?? null);
}

export function suggestedPdfName(entryPath: string | null): string {
  if (!entryPath) return "document.pdf";
  const file = entryPath.split("/").pop() ?? entryPath;
  return file.replace(/\.tex$/i, "") + ".pdf";
}

export function findMatchesInStrings(
  pageNumber: number,
  items: string[],
  query: string,
): PdfSearchMatch[] {
  const needle = query.trim().toLowerCase();
  if (!needle) return [];
  const matches: PdfSearchMatch[] = [];
  for (let i = 0; i < items.length; i += 1) {
    const hay = items[i].toLowerCase();
    let offset = 0;
    while (offset <= hay.length - needle.length) {
      const idx = hay.indexOf(needle, offset);
      if (idx === -1) break;
      matches.push({
        pageNumber,
        itemIndex: i,
        start: idx,
        length: needle.length,
      });
      offset = idx + Math.max(1, needle.length);
    }
  }
  return matches;
}

export function formatDuration(ms: number): string {
  if (ms < 1000) return `${ms} ms`;
  return `${(ms / 1000).toFixed(1)} s`;
}

export function hasPdfTexUnicodeError(log: string): boolean {
  return /\\pdfglyphtounicode|\\pdfgentounicode|glyphtounicode/i.test(log);
}

/** Pulls the first actionable TeX/LaTeX error line out of a raw log. */
export function extractFirstLatexError(log: string): string | null {
  const lines = log.split(/\r?\n/);
  for (let i = 0; i < lines.length; i += 1) {
    const trimmed = lines[i].trim();
    if (trimmed.startsWith("! ")) {
      const cleaned = trimmed.replace(/^!\s*!\s*/, "").replace(/^!\s*/, "").trim();
      // Attach the line number clue if present nearby.
      let lineHint = "";
      for (let j = i + 1; j < Math.min(lines.length, i + 6); j += 1) {
        const next = lines[j].trim();
        const lm = /^l\.(\d+)\b/.exec(next);
        if (lm) {
          lineHint = ` (line ${lm[1]})`;
          break;
        }
      }
      return `${cleaned}${lineHint}`;
    }
    if (trimmed.startsWith("error:") && !trimmed.includes("something bad happened") && !trimmed.includes("unrecoverable error")) {
      return trimmed.replace(/^error:\s*/, "");
    }
  }
  return null;
}

/**
 * Wraps unguarded pdfTeX-only glyphtounicode / \pdfgentounicode lines in
 * \ifdefined\pdfgentounicode ... \fi so the file compiles on both Tectonic
 * (XeTeX) and Overleaf/pdfLaTeX without deleting ATS settings.
 */
export function guardPdfTexUnicodeLines(source: string): {
  changed: boolean;
  content: string;
} {
  const lines = source.split(/\r?\n/);
  const eol = source.includes("\r\n") ? "\r\n" : "\n";
  let ifDepth = 0;
  let changed = false;

  const out: string[] = [];
  for (const line of lines) {
    const trimmed = line.trim();
    if (/^\\ifdefined\\pdfgentounicode\b/.test(trimmed) || /^\\ifpdf\b/.test(trimmed)) {
      ifDepth += 1;
      out.push(line);
      continue;
    }
    if (trimmed === "\\fi" && ifDepth > 0) {
      ifDepth -= 1;
      out.push(line);
      continue;
    }

    const isUncommented = !trimmed.startsWith("%");
    const isPdfTexOnly =
      isUncommented &&
      (/^\\input\s*\{\s*glyphtounicode(\.tex)?\s*\}/.test(trimmed) ||
        /^\\pdfgentounicode\s*=\s*1\b/.test(trimmed));

    if (isPdfTexOnly && ifDepth === 0) {
      changed = true;
      out.push(`\\ifdefined\\pdfgentounicode ${trimmed} \\fi`);
    } else {
      out.push(line);
    }
  }

  return { changed, content: changed ? out.join(eol) : source };
}
