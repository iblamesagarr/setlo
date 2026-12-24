import { describe, expect, it } from "vitest";
import {
  closeTab,
  markTabSaved,
  markTabSaveError,
  openOrFocusTab,
  updateTabContent,
  type TabWorkspaceState,
} from "./tabState";

const EMPTY: TabWorkspaceState = { tabs: [], activePath: null };

describe("tabState", () => {
  it("opens a new tab and focuses existing tabs without duplicating", () => {
    const s1 = openOrFocusTab(EMPTY, "main.tex", "hello");
    const s2 = openOrFocusTab(s1, "chapters/intro.tex", "intro");
    const s3 = openOrFocusTab(s2, "main.tex", "ignored");

    expect(s3.tabs).toHaveLength(2);
    expect(s3.activePath).toBe("main.tex");
    expect(s3.tabs[1].name).toBe("intro.tex");
  });

  it("tracks dirty and saved transitions accurately even if edited during save", () => {
    let s = openOrFocusTab(EMPTY, "main.tex", "v1");
    s = updateTabContent(s, "main.tex", "v2");
    expect(s.tabs[0].saveStatus).toBe("unsaved");

    // User types v3 while v2 is writing to disk.
    s = updateTabContent(s, "main.tex", "v3");
    s = markTabSaved(s, "main.tex", "v2");
    expect(s.tabs[0].savedContent).toBe("v2");
    expect(s.tabs[0].saveStatus).toBe("unsaved");

    s = markTabSaved(s, "main.tex", "v3");
    expect(s.tabs[0].saveStatus).toBe("saved");
  });

  it("records save errors without discarding content", () => {
    let s = openOrFocusTab(EMPTY, "main.tex", "v1");
    s = updateTabContent(s, "main.tex", "v2");
    s = markTabSaveError(s, "main.tex", "disk full");
    expect(s.tabs[0].saveStatus).toBe("error");
    expect(s.tabs[0].saveError).toBe("disk full");
    expect(s.tabs[0].content).toBe("v2");
  });

  it("selects neighbor tab when closing the active tab", () => {
    let s = openOrFocusTab(EMPTY, "a.tex", "");
    s = openOrFocusTab(s, "b.tex", "");
    s = openOrFocusTab(s, "c.tex", "");
    s = closeTab(s, "c.tex");
    expect(s.activePath).toBe("b.tex");
    s = closeTab(s, "a.tex");
    expect(s.activePath).toBe("b.tex");
    s = closeTab(s, "b.tex");
    expect(s.activePath).toBeNull();
    expect(s.tabs).toHaveLength(0);
  });
});
