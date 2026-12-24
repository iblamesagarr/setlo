import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import type {
  CacheStatus,
  CompileOutcome,
  CompilerAvailability,
  CompilerEngine,
} from "./types";

export async function detectCompilers(): Promise<CompilerAvailability> {
  return invoke<CompilerAvailability>("detect_compilers");
}

export async function inspectTectonicCache(): Promise<CacheStatus> {
  return invoke<CacheStatus>("inspect_tectonic_cache");
}

export async function compileProject(
  entryPath: string,
  engine: CompilerEngine,
  draftMode = false,
  onlyCached = false,
): Promise<CompileOutcome> {
  return invoke<CompileOutcome>("compile_project", {
    entryPath,
    engine,
    draftMode,
    onlyCached,
  });
}

export async function cancelCompile(): Promise<boolean> {
  return invoke<boolean>("cancel_compile");
}

export async function readLastPdf(): Promise<Uint8Array> {
  const bytes = await invoke<ArrayBuffer>("read_last_pdf");
  return new Uint8Array(bytes);
}

export async function pickPdfExportPath(
  defaultFileName: string,
): Promise<string | null> {
  const selected = await save({
    title: "Export compiled PDF",
    defaultPath: defaultFileName,
    filters: [{ name: "PDF document", extensions: ["pdf"] }],
  });
  return typeof selected === "string" && selected.length > 0 ? selected : null;
}

export async function exportPdf(destPath: string): Promise<void> {
  return invoke<void>("export_pdf", { destPath });
}
