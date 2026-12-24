import katex from "katex";

export function renderKatexHtml(latex: string, displayMode = false): string {
  const trimmed = latex.trim();
  if (!trimmed) return "";
  try {
    return katex.renderToString(trimmed, {
      displayMode,
      throwOnError: false,
      strict: "ignore",
    });
  } catch {
    return "";
  }
}
