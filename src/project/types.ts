export type FileKind = "dir" | "file";

export interface FileNode {
  name: string;
  path: string;
  kind: FileKind;
  children?: FileNode[];
}

export interface ProjectInfo {
  name: string;
  path: string;
  entries: FileNode[];
}

export interface FileContent {
  path: string;
  content: string;
}

export type SaveStatus = "saved" | "unsaved" | "saving" | "error";

export interface EditorTab {
  path: string;
  name: string;
  content: string;
  savedContent: string;
  saveStatus: SaveStatus;
  saveError?: string;
}

export interface CursorPosition {
  line: number;
  column: number;
}

export interface SearchMatch {
  path: string;
  line: number;
  preview: string;
}

export interface ImagePreviewData {
  path: string;
  mimeType: string;
  dataBase64: string;
  widthPx: number | null;
  heightPx: number | null;
  fileBytes: number;
}

export interface ReplaceSummary {
  filesChanged: number;
  replacements: number;
}

export interface FileStamp {
  path: string;
  exists: boolean;
  modifiedMs: number;
  sizeBytes: number;
}

export interface RecentProject {
  path: string;
  name: string;
  lastOpenedSecs: number;
}

export interface LastSession {
  projectPath: string | null;
  openTabs: string[];
  activeTab: string | null;
  zoom: number;
  zoomMode: string;
  layout: string;
  theme: string;
}

export interface AppSettings {
  recentProjects: RecentProject[];
  lastSession: LastSession | null;
}

export interface ProjectSettings {
  entryPath: string | null;
  engine: string;
  draftMode: boolean;
  autoCompile: boolean;
  onlyCached: boolean;
  checkProfileId: string;
}

export interface RecoveryDraft {
  relPath: string;
  content: string;
  savedSecs: number;
}

export type RailSection = "files" | "check" | "refs" | "history";
