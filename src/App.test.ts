import { describe, expect, it } from "vitest";
import { formatAppLabel } from "./App";

describe("formatAppLabel", () => {
  it("combines app name and version", () => {
    expect(formatAppLabel("Setlo", "0.1.0")).toBe("Setlo 0.1.0");
  });
});
