import { describe, expect, it } from "vitest";
import { generateTemplateFiles, TEMPLATES } from "./templates";

describe("templates", () => {
  it("generates all three original templates cleanly without pdfTeX-only primitives", () => {
    expect(TEMPLATES).toHaveLength(3);
    for (const tpl of TEMPLATES) {
      const files = generateTemplateFiles(tpl.id, {
        title: "AI & Systems",
        author: "Riya Verma",
        institution: "National Institute",
      });
      expect(files["main.tex"]).toContain("Riya Verma");
      expect(files["main.tex"]).toContain("AI \\& Systems");
      expect(files["main.tex"]).not.toContain("glyphtounicode");
      expect(files["main.tex"]).not.toContain("\\pdfgentounicode");
    }
  });
});
