import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AppSettings,
  FileContent,
  FileNode,
  FileStamp,
  ImagePreviewData,
  LastSession,
  ProjectInfo,
  ProjectSettings,
  RecoveryDraft,
  ReplaceSummary,
  SearchMatch,
} from "./types";

export async function pickProjectFolder(): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
    title: "Open LaTeX project folder",
  });
  if (typeof selected === "string" && selected.length > 0) {
    return selected;
  }
  return null;
}

export async function pickZipFile(): Promise<string | null> {
  const selected = await open({
    directory: false,
    multiple: false,
    title: "Select Overleaf or LaTeX .zip archive",
    filters: [{ name: "ZIP archive", extensions: ["zip"] }],
  });
  if (typeof selected === "string" && selected.length > 0) {
    return selected;
  }
  return null;
}

export async function pickExtractDestination(): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
    title: "Choose folder to extract the .zip project into",
  });
  if (typeof selected === "string" && selected.length > 0) {
    return selected;
  }
  return null;
}

export async function pickAssetFile(): Promise<string | null> {
  const selected = await open({
    directory: false,
    multiple: false,
    title: "Import image, .bib, or .tex file into project",
    filters: [
      {
        name: "Project assets",
        extensions: ["png", "jpg", "jpeg", "pdf", "eps", "svg", "bib", "tex", "sty", "cls", "txt"],
      },
      { name: "All files", extensions: ["*"] },
    ],
  });
  if (typeof selected === "string" && selected.length > 0) {
    return selected;
  }
  return null;
}

export async function pickSourceZipExportPath(
  defaultFileName: string,
): Promise<string | null> {
  const selected = await save({
    title: "Export project source (.zip)",
    defaultPath: defaultFileName,
    filters: [{ name: "ZIP archive", extensions: ["zip"] }],
  });
  return typeof selected === "string" && selected.length > 0 ? selected : null;
}

export async function pickBundleExportPath(
  defaultFileName: string,
): Promise<string | null> {
  const selected = await save({
    title: "Export Submission Bundle (.zip)",
    defaultPath: defaultFileName,
    filters: [{ name: "Submission bundle", extensions: ["zip"] }],
  });
  return typeof selected === "string" && selected.length > 0 ? selected : null;
}

export async function openProject(folderPath: string): Promise<ProjectInfo> {
  return invoke<ProjectInfo>("open_project", { folderPath });
}

export async function importZipProject(
  zipPath: string,
  destDir: string,
): Promise<ProjectInfo> {
  return invoke<ProjectInfo>("import_zip_project", { zipPath, destDir });
}

export async function listProjectTree(): Promise<FileNode[]> {
  return invoke<FileNode[]>("list_project_tree");
}

export async function readProjectFile(relPath: string): Promise<FileContent> {
  return invoke<FileContent>("read_project_file", { relPath });
}

export async function readProjectImage(
  relPath: string,
): Promise<ImagePreviewData> {
  return invoke<ImagePreviewData>("read_project_image", { relPath });
}

export async function writeProjectFile(
  relPath: string,
  content: string,
): Promise<void> {
  return invoke<void>("write_project_file", { relPath, content });
}

export async function createProjectFile(
  relPath: string,
  initialContent = "",
): Promise<FileContent> {
  return invoke<FileContent>("create_project_file", {
    relPath,
    initialContent,
  });
}

export async function createProjectFolder(relPath: string): Promise<string> {
  return invoke<string>("create_project_folder", { relPath });
}

export async function renameProjectFile(
  oldRel: string,
  newRel: string,
): Promise<string> {
  return invoke<string>("rename_project_file", { oldRel, newRel });
}

export async function renameProjectEntry(
  oldRel: string,
  newRel: string,
): Promise<string> {
  return invoke<string>("rename_project_entry", { oldRel, newRel });
}

export async function deleteProjectFile(relPath: string): Promise<void> {
  return invoke<void>("delete_project_file", { relPath });
}

export async function deleteProjectFolder(relPath: string): Promise<void> {
  return invoke<void>("delete_project_folder", { relPath });
}

export async function importProjectAsset(sourcePath: string): Promise<string> {
  return invoke<string>("import_project_asset", { sourcePath });
}

export async function importAssetBytes(
  targetRelPath: string,
  dataBase64: string,
): Promise<string> {
  return invoke<string>("import_asset_bytes", { targetRelPath, dataBase64 });
}

export async function searchProject(
  query: string,
  caseSensitive = false,
): Promise<SearchMatch[]> {
  return invoke<SearchMatch[]>("search_project", { query, caseSensitive });
}

export async function replaceInProject(
  query: string,
  replacement: string,
  caseSensitive = false,
): Promise<ReplaceSummary> {
  return invoke<ReplaceSummary>("replace_in_project", {
    query,
    replacement,
    caseSensitive,
  });
}

export async function detectRootTex(relPath: string): Promise<string | null> {
  return invoke<string | null>("detect_root_tex", { relPath });
}

export async function getFileMtimes(relPaths: string[]): Promise<FileStamp[]> {
  return invoke<FileStamp[]>("get_file_mtimes", { relPaths });
}

export async function exportProjectZip(destPath: string): Promise<number> {
  return invoke<number>("export_project_zip", { destPath });
}

export async function exportSubmissionBundle(
  destPath: string,
  checkSummaryText: string,
  includePdf: boolean,
  pdfFileName?: string | null,
): Promise<number> {
  return invoke<number>("export_submission_bundle", {
    destPath,
    checkSummaryText,
    includePdf,
    pdfFileName: pdfFileName ?? null,
  });
}

export async function loadAppSettings(): Promise<AppSettings> {
  return invoke<AppSettings>("load_app_settings");
}

export async function recordRecentProject(
  projectPath: string,
  projectName: string,
): Promise<AppSettings> {
  return invoke<AppSettings>("record_recent_project", {
    projectPath,
    projectName,
  });
}

export async function saveLastSession(session: LastSession): Promise<void> {
  return invoke<void>("save_last_session", { session });
}

export async function loadProjectSettings(): Promise<ProjectSettings> {
  return invoke<ProjectSettings>("load_project_settings");
}

export async function saveProjectSettings(
  settings: ProjectSettings,
): Promise<void> {
  return invoke<void>("save_project_settings", { settings });
}

export async function saveRecoveryDraft(
  relPath: string,
  content: string,
): Promise<void> {
  return invoke<void>("save_recovery_draft", { relPath, content });
}

export async function loadRecoveryDrafts(): Promise<RecoveryDraft[]> {
  return invoke<RecoveryDraft[]>("load_recovery_drafts");
}

export async function clearRecoveryDraft(relPath: string): Promise<void> {
  return invoke<void>("clear_recovery_draft", { relPath });
}
