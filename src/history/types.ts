export interface SnapshotSummary {
  id: string;
  timestampSecs: number;
  entryPath: string;
  pageCount: number;
  durationMs: number;
  fileCount: number;
  hasPdf?: boolean;
}

export interface DiffLine {
  kind: "context" | "added" | "removed";
  text: string;
}

export interface FileDiff {
  path: string;
  lines: DiffLine[];
  addedCount: number;
  removedCount: number;
}

export interface SnapshotComparison {
  olderId: string;
  newerId: string;
  olderPages: number;
  newerPages: number;
  pageDelta: number;
  files: FileDiff[];
}
