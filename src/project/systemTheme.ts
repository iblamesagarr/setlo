import { invoke } from "@tauri-apps/api/core";

export interface SystemAccent {
  hex: string;
  r: number;
  g: number;
  b: number;
  source: string;
}

export function relativeLuminance(r: number, g: number, b: number): number {
  const toLinear = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * toLinear(r) + 0.7152 * toLinear(g) + 0.0722 * toLinear(b);
}

export function contrastInkForRgb(r: number, g: number, b: number): string {
  return relativeLuminance(r, g, b) > 0.42 ? "#0d1117" : "#ffffff";
}

export function adjustRgb(
  r: number,
  g: number,
  b: number,
  factor: number,
): string {
  const clamp = (v: number) => Math.max(0, Math.min(255, Math.round(v)));
  const nr = clamp(r * factor);
  const ng = clamp(g * factor);
  const nb = clamp(b * factor);
  return `#${nr.toString(16).padStart(2, "0")}${ng.toString(16).padStart(2, "0")}${nb.toString(16).padStart(2, "0")}`;
}

export function lightenRgbForDark(r: number, g: number, b: number): [number, number, number] {
  // Ensure very dark OS accents (like deep plum) remain readable on dark glass.
  if (relativeLuminance(r, g, b) >= 0.16) return [r, g, b];
  const mix = (c: number) => Math.round(c + (255 - c) * 0.34);
  return [mix(r), mix(g), mix(b)];
}

export function applySystemAccentToRoot(
  accent: SystemAccent,
  theme: "light" | "dark",
): void {
  const root = document.documentElement;
  const [dr, dg, db] =
    theme === "dark"
      ? lightenRgbForDark(accent.r, accent.g, accent.b)
      : [accent.r, accent.g, accent.b];

  const activeHex = `#${dr.toString(16).padStart(2, "0")}${dg.toString(16).padStart(2, "0")}${db.toString(16).padStart(2, "0")}`;
  const hoverHex = theme === "dark" ? adjustRgb(dr, dg, db, 1.14) : adjustRgb(dr, dg, db, 0.86);
  const inkOnAccent = contrastInkForRgb(dr, dg, db);

  root.style.setProperty("--accent", activeHex);
  root.style.setProperty("--accent-rgb", `${dr}, ${dg}, ${db}`);
  root.style.setProperty("--accent-hover", hoverHex);
  root.style.setProperty("--accent-ink", inkOnAccent);
  root.style.setProperty(
    "--accent-soft",
    theme === "dark"
      ? `rgba(${dr}, ${dg}, ${db}, 0.24)`
      : `rgba(${dr}, ${dg}, ${db}, 0.13)`,
  );
  root.style.setProperty(
    "--accent-border",
    theme === "dark"
      ? `rgba(${dr}, ${dg}, ${db}, 0.52)`
      : `rgba(${dr}, ${dg}, ${db}, 0.34)`,
  );
}

export async function fetchSystemAccent(): Promise<SystemAccent> {
  return invoke<SystemAccent>("get_system_accent_color");
}
