import { describe, expect, it } from "vitest";
import {
  filterPaletteCommands,
  type PaletteCommand,
} from "./CommandPalette";

describe("filterPaletteCommands", () => {
  const sample: PaletteCommand[] = [
    { id: "compile", label: "Compile document", group: "Build", run: () => {} },
    { id: "wrap", label: "Toggle word wrap", group: "Editor", run: () => {} },
    { id: "disabled", label: "Export PDF", group: "Build", disabled: true, run: () => {} },
  ];

  it("hides disabled commands and matches by label or group", () => {
    expect(filterPaletteCommands(sample, "")).toHaveLength(2);
    expect(filterPaletteCommands(sample, "wrap").map((c) => c.id)).toEqual(["wrap"]);
    expect(filterPaletteCommands(sample, "build").map((c) => c.id)).toEqual(["compile"]);
  });
});
