import type { EditorTab, SaveStatus } from "./types";

export interface TabWorkspaceState {
  tabs: EditorTab[];
  activePath: string | null;
}

export function basename(relPath: string): string {
  const parts = relPath.split("/");
  return parts[parts.length - 1] || relPath;
}

export function openOrFocusTab(
  state: TabWorkspaceState,
  path: string,
  content: string,
): TabWorkspaceState {
  const existing = state.tabs.find((t) => t.path === path);
  if (existing) {
    return { ...state, activePath: path };
  }
  const newTab: EditorTab = {
    path,
    name: basename(path),
    content,
    savedContent: content,
    saveStatus: "saved",
  };
  return {
    tabs: [...state.tabs, newTab],
    activePath: path,
  };
}

export function updateTabContent(
  state: TabWorkspaceState,
  path: string,
  content: string,
): TabWorkspaceState {
  return {
    ...state,
    tabs: state.tabs.map((tab) => {
      if (tab.path !== path) return tab;
      const saveStatus: SaveStatus =
        content === tab.savedContent ? "saved" : "unsaved";
      return {
        ...tab,
        content,
        saveStatus,
        saveError: saveStatus === "saved" ? undefined : tab.saveError,
      };
    }),
  };
}

export function markTabSaving(
  state: TabWorkspaceState,
  path: string,
): TabWorkspaceState {
  return {
    ...state,
    tabs: state.tabs.map((tab) =>
      tab.path === path
        ? { ...tab, saveStatus: "saving", saveError: undefined }
        : tab,
    ),
  };
}

export function markTabSaved(
  state: TabWorkspaceState,
  path: string,
  savedContent: string,
): TabWorkspaceState {
  return {
    ...state,
    tabs: state.tabs.map((tab) => {
      if (tab.path !== path) return tab;
      const stillDirty = tab.content !== savedContent;
      return {
        ...tab,
        savedContent,
        saveStatus: stillDirty ? "unsaved" : "saved",
        saveError: undefined,
      };
    }),
  };
}

export function markTabSaveError(
  state: TabWorkspaceState,
  path: string,
  errorMessage: string,
): TabWorkspaceState {
  return {
    ...state,
    tabs: state.tabs.map((tab) =>
      tab.path === path
        ? { ...tab, saveStatus: "error", saveError: errorMessage }
        : tab,
    ),
  };
}

export function closeTab(
  state: TabWorkspaceState,
  path: string,
): TabWorkspaceState {
  const index = state.tabs.findIndex((t) => t.path === path);
  if (index === -1) return state;

  const nextTabs = state.tabs.filter((t) => t.path !== path);
  if (state.activePath !== path) {
    return { ...state, tabs: nextTabs };
  }

  if (nextTabs.length === 0) {
    return { tabs: [], activePath: null };
  }

  const nextIndex = Math.min(index, nextTabs.length - 1);
  return {
    tabs: nextTabs,
    activePath: nextTabs[nextIndex].path,
  };
}

export function getActiveTab(state: TabWorkspaceState): EditorTab | null {
  if (!state.activePath) return null;
  return state.tabs.find((t) => t.path === state.activePath) ?? null;
}
