export interface PatchResult {
  ok: true;
  nextSource: string;
  matchedLine: number;
}

export interface PatchError {
  ok: false;
  reason: string;
}

export function isBraceBalanced(text: string): boolean {
  let depth = 0;
  for (let i = 0; i < text.length; i += 1) {
    const ch = text[i];
    if (ch === "\\") {
      i += 1;
      continue;
    }
    if (ch === "{") {
      depth += 1;
    } else if (ch === "}") {
      depth -= 1;
      if (depth < 0) return false;
    }
  }
  return depth === 0;
}

function findLineOccurrences(line: string, needle: string): number[] {
  const positions: number[] = [];
  if (!needle) return positions;
  let offset = 0;
  while (offset <= line.length - needle.length) {
    const idx = line.indexOf(needle, offset);
    if (idx === -1) break;
    positions.push(idx);
    offset = idx + 1;
  }
  return positions;
}

function searchWindowOrder(targetLine1: number, maxLines: number, radius: number): number[] {
  const order: number[] = [];
  const base = Math.max(0, Math.min(maxLines - 1, targetLine1 - 1));
  order.push(base);
  for (let d = 1; d <= radius; d += 1) {
    if (base - d >= 0) order.push(base - d);
    if (base + d < maxLines) order.push(base + d);
  }
  return order;
}

/**
 * Applies a safe, single-match inline text replacement near the SyncTeX line,
 * preserving spaces, line endings, and brace balance.
 */
export function applyInlineSourcePatch(
  source: string,
  targetLine1: number,
  selectedText: string,
  replacement: string,
): PatchResult | PatchError {
  if (selectedText.length === 0) {
    return { ok: false, reason: "Select a non-empty phrase on the PDF." };
  }
  if (selectedText === replacement) {
    return { ok: true, nextSource: source, matchedLine: targetLine1 };
  }

  // Refuse replacements that introduce unbalanced braces.
  if (isBraceBalanced(selectedText) && !isBraceBalanced(replacement)) {
    return {
      ok: false,
      reason: "Edit contains unbalanced braces { } and was not applied.",
    };
  }

  const eol = source.includes("\r\n") ? "\r\n" : "\n";
  const lines = source.split(/\r?\n/);
  if (lines.length === 0) {
    return { ok: false, reason: "Source file is empty." };
  }

  const order = searchWindowOrder(targetLine1, lines.length, 6);
  const candidates: Array<{ lineIdx: number; colIdx: number }> = [];

  for (const idx of order) {
    const hits = findLineOccurrences(lines[idx], selectedText);
    if (hits.length === 1 && idx === order[0]) {
      const line = lines[idx];
      lines[idx] =
        line.slice(0, hits[0]) +
        replacement +
        line.slice(hits[0] + selectedText.length);
      return {
        ok: true,
        nextSource: lines.join(eol),
        matchedLine: idx + 1,
      };
    }
    if (hits.length > 1 && idx === order[0]) {
      return {
        ok: false,
        reason: `Multiple matches found on line ${idx + 1}. Select a few more words to pinpoint it.`,
      };
    }
    for (const h of hits) {
      candidates.push({ lineIdx: idx, colIdx: h });
    }
  }

  if (candidates.length === 1) {
    const hit = candidates[0];
    const line = lines[hit.lineIdx];
    lines[hit.lineIdx] =
      line.slice(0, hit.colIdx) +
      replacement +
      line.slice(hit.colIdx + selectedText.length);
    return {
      ok: true,
      nextSource: lines.join(eol),
      matchedLine: hit.lineIdx + 1,
    };
  }

  if (candidates.length > 1) {
    return {
      ok: false,
      reason: `Ambiguous match near line ${targetLine1}. Select a longer phrase or edit in source.`,
    };
  }

  return {
    ok: false,
    reason: `Could not locate "${selectedText.trim()}" near line ${targetLine1}. It may come from a LaTeX macro.`,
  };
}
