import type { LogCard } from "../logparse/types";

export type CompilerEngine = "tectonic" | "latexmk";

export interface CompilerAvailability {
  tectonicAvailable: boolean;
  tectonicPath: string | null;
  latexmkAvailable: boolean;
  latexmkPath: string | null;
}

export interface CacheStatus {
  path: string;
  exists: boolean;
  fileCount: number;
  totalBytes: number;
}

export interface CompilePass {
  label: string;
  durationMs: number;
}

export interface CompileOutcome {
  ok: boolean;
  cancelled: boolean;
  timedOut: boolean;
  engine: CompilerEngine;
  entryPath: string;
  durationMs: number;
  hasPdf: boolean;
  pdfBytesLen: number;
  synctexPath: string | null;
  log: string;
  error: string | null;
  diagnostics: LogCard[];
  passes?: CompilePass[];
  compatNotes?: string[];
}

export type PdfLayoutMode = "continuous" | "single" | "spread";
export type PdfZoomMode = "fit" | "manual";

export interface PdfSearchMatch {
  pageNumber: number;
  itemIndex: number;
  start: number;
  length: number;
}
