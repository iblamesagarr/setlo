import { describe, expect, it } from "vitest";
import { contrastInkForRgb, lightenRgbForDark } from "./systemTheme";

describe("systemTheme", () => {
  it("picks crisp readable foreground ink based on luminance", () => {
    expect(contrastInkForRgb(104, 0, 129)).toBe("#ffffff"); // deep plum
    expect(contrastInkForRgb(10, 132, 255)).toBe("#ffffff"); // Apple blue
    expect(contrastInkForRgb(245, 224, 90)).toBe("#0d1117"); // bright yellow
  });

  it("lifts very dark OS accent colors on dark glass for readability", () => {
    const [r, g, b] = lightenRgbForDark(104, 0, 129);
    expect(r).toBeGreaterThan(104);
    expect(g).toBeGreaterThan(0);
    expect(b).toBeGreaterThan(129);
  });
});
