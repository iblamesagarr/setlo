import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  BuildersModal,
  type BuilderTab,
} from "./builders/BuildersModal";
import {
  generateTemplateFiles,
  type TemplateId,
} from "./builders/templates";
import {
  loadCheckProfiles,
  runSubmissionCheck,
  saveCustomCheckProfile,
} from "./check/api";
import { SubmissionCheck } from "./check/SubmissionCheck";
import type { CheckProfile, CheckReport } from "./check/types";
import { compareSnapshots, listSnapshots, restoreSnapshot } from "./history/api";
import { BuildTimeline } from "./history/BuildTimeline";
import { PdfVisualDiff } from "./history/PdfVisualDiff";
import type { SnapshotComparison, SnapshotSummary } from "./history/types";
import { useAppSettings } from "./hooks/useAppSettings";
import { useProjectSearch } from "./hooks/useProjectSearch";
import { auditReferences } from "./refs/api";
import { ReferenceDesk } from "./refs/ReferenceDesk";
import type { ReferenceAudit } from "./refs/types";
import {
  cancelCompile,
  compileProject,
  detectCompilers,
  exportPdf,
  inspectTectonicCache,
  pickPdfExportPath,
  readLastPdf,
} from "./compile/api";
import { applyInlineSourcePatch } from "./compile/pdfInlineEdit";
import { PdfPreview, type InlineEditRequest } from "./compile/PdfPreview";
import {
  synctexBackward,
  synctexForward,
  type ForwardJumpResult,
} from "./compile/synctexApi";
import type {
  CacheStatus,
  CompileOutcome,
  CompilerAvailability,
  CompilerEngine,
  PdfLayoutMode,
  PdfZoomMode,
} from "./compile/types";
import {
  chooseCompileTarget,
  collectTexFiles,
  formatDuration,
  guardPdfTexUnicodeLines,
  hasDocumentClass,
  pickDefaultEntryTex,
  resolveEntryOnFocus,
  rotateQuarterTurn,
  stepZoom,
  suggestedPdfName,
} from "./compile/viewState";
import {
  type AiConfigStatus,
  getAiConfig,
  suggestAiFix,
} from "./logparse/aiApi";
import { ErrorCoach } from "./logparse/ErrorCoach";
import { applyDiagnosticFix } from "./logparse/fixes";
import type { LogCard } from "./logparse/types";
import {
  clearRecoveryDraft,
  createProjectFile,
  createProjectFolder,
  deleteProjectFile,
  deleteProjectFolder,
  detectRootTex,
  exportProjectZip,
  exportSubmissionBundle,
  getFileMtimes,
  importAssetBytes,
  importProjectAsset,
  importZipProject,
  listProjectTree,
  loadRecoveryDrafts,
  openProject,
  pickAssetFile,
  pickBundleExportPath,
  pickExtractDestination,
  pickProjectFolder,
  pickSourceZipExportPath,
  pickZipFile,
  readProjectFile,
  readProjectImage,
  renameProjectEntry,
  saveRecoveryDraft,
  writeProjectFile,
} from "./project/api";
import { CodeEditor, type EditorHoverIndex } from "./project/CodeEditor";
import {
  CommandPalette,
  type PaletteCommand,
} from "./project/CommandPalette";
import { FileTree } from "./project/FileTree";
import type { FormatKind } from "./project/formatSnippet";
import { FormatToolbar } from "./project/FormatToolbar";
import {
  IconArchive,
  IconBrandMark,
  IconCheck,
  IconClose,
  IconFilePlus,
  IconFiles,
  IconFolderOpen,
  IconFolderPlus,
  IconHistory,
  IconJump,
  IconMoon,
  IconPanelLeft,
  IconPanelRight,
  IconPlay,
  IconRefresh,
  IconRefs,
  IconSliders,
  IconStop,
  IconSun,
  IconTable,
  IconUpload,
} from "./project/Icons";
import { ImageViewer } from "./project/ImageViewer";
import {
  DEFAULT_EDITOR_PREFS,
  type EditorPreferences,
  SettingsModal,
} from "./project/SettingsModal";
import { QuickOpenModal } from "./project/QuickOpenModal";
import { TitlebarControls } from "./project/TitlebarControls";
import { ToastStack, type ToastItem } from "./project/ToastStack";
import {
  scanBibKeys,
  scanLabels,
  type ProjectCompletionIndex,
} from "./project/latexCompletion";
import {
  extractBibCitationDetails,
  extractLabelDetails,
} from "./project/latexHover";
import { extractOutline } from "./project/outline";
import { ProjectSearchPanel } from "./project/ProjectSearchPanel";
import {
  applySystemAccentToRoot,
  fetchSystemAccent,
  type SystemAccent,
} from "./project/systemTheme";
import type { FileNode, ImagePreviewData } from "./project/types";
import {
  closeTab,
  getActiveTab,
  markTabSaved,
  markTabSaveError,
  markTabSaving,
  openOrFocusTab,
  updateTabContent,
  type TabWorkspaceState,
} from "./project/tabState";
import type { CursorPosition, ProjectInfo, RailSection } from "./project/types";

const IMAGE_EXT_RE = /\.(png|jpe?g|gif|webp|bmp|svg)$/i;

function isImagePath(relPath: string): boolean {
  return IMAGE_EXT_RE.test(relPath);
}

function arrayBufferToBase64(buf: ArrayBuffer): string {
  const bytes = new Uint8Array(buf);
  let binary = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

const AUTO_COMPILE_DELAY_MS = 1400;
const MIN_SIDE_WIDTH = 180;
const MAX_SIDE_WIDTH = 440;
const MIN_PDF_WIDTH = 280;
const MAX_PDF_WIDTH = 860;

export function formatAppLabel(name: string, version: string): string {
  return `${name} ${version}`;
}

export function App() {
  const [project, setProject] = useState<ProjectInfo | null>(null);
  const [workspace, setWorkspace] = useState<TabWorkspaceState>({
    tabs: [],
    activePath: null,
  });
  const [railSection, setRailSection] = useState<RailSection>("files");
  const [leftOpen, setLeftOpen] = useState(true);
  const [rightOpen, setRightOpen] = useState(true);
  const [leftWidth, setLeftWidth] = useState(236);
  const [rightWidth, setRightWidth] = useState(490);
  const [wordWrap, setWordWrap] = useState(true);
  const [cursor, setCursor] = useState<CursorPosition>({ line: 1, column: 1 });
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const toastIdRef = useRef(1);
  const setNotice = useCallback((msg: string | null) => {
    if (!msg) return;
    const lower = msg.toLowerCase();
    const tone: ToastItem["tone"] =
      lower.includes("fail") || lower.includes("error") || lower.includes("could not")
        ? "error"
        : lower.includes("saved") || lower.includes("exported") || lower.includes("restored") || lower.includes("imported") || lower.includes("replaced") || lower.includes("backed up")
          ? "ok"
          : "info";
    const id = toastIdRef.current++;
    setToasts((prev) => [...prev.slice(-3), { id, message: msg, tone }]);
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 5000);
  }, []);
  const [quickOpen, setQuickOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [zenMode, setZenMode] = useState(false);
  const [splitPath, setSplitPath] = useState<string | null>(null);
  const [editorPrefs, setEditorPrefs] = useState<EditorPreferences>(() => {
    try {
      const raw = window.localStorage.getItem("setlo-editor-prefs");
      if (raw) return { ...DEFAULT_EDITOR_PREFS, ...JSON.parse(raw) };
    } catch {
      // Ignore corrupt prefs.
    }
    return DEFAULT_EDITOR_PREFS;
  });
  const editorPrefsRef = useRef(editorPrefs);
  editorPrefsRef.current = editorPrefs;
  useEffect(() => {
    try {
      window.localStorage.setItem("setlo-editor-prefs", JSON.stringify(editorPrefs));
    } catch {
      // Ignore storage errors.
    }
  }, [editorPrefs]);

  const [compilers, setCompilers] = useState<CompilerAvailability | null>(null);
  const [engine, setEngine] = useState<CompilerEngine>("tectonic");
  const [entryPath, setEntryPath] = useState<string | null>(null);
  const [compiledEntryPath, setCompiledEntryPath] = useState<string | null>(null);
  const [isCompiling, setIsCompiling] = useState(false);
  const [compileProgress, setCompileProgress] = useState<string | null>(null);
  const [lastOutcome, setLastOutcome] = useState<CompileOutcome | null>(null);
  const [pdfBytes, setPdfBytes] = useState<Uint8Array | null>(null);

  const [zoom, setZoom] = useState(1.0);
  const [zoomMode, setZoomMode] = useState<PdfZoomMode>("fit");
  const [rotation, setRotation] = useState(0);
  const [layout, setLayout] = useState<PdfLayoutMode>("continuous");
  const [pdfFullscreen, setPdfFullscreen] = useState(false);
  const [pdfSearchOpen, setPdfSearchOpen] = useState(false);
  const [coachOpen, setCoachOpen] = useState(false);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [newFileOpen, setNewFileOpen] = useState(false);
  const [newFileName, setNewFileName] = useState("");
  const [newEntryKind, setNewEntryKind] = useState<"file" | "folder">("file");
  const [filesTab, setFilesTab] = useState<"tree" | "search">("tree");
  const [autoCompile, setAutoCompile] = useState<boolean>(false);
  const [draftMode, setDraftMode] = useState<boolean>(false);
  const [onlyCached, setOnlyCached] = useState<boolean>(false);
  const [spellcheckEnabled, setSpellcheckEnabled] = useState<boolean>(false);
  const [cacheStatus, setCacheStatus] = useState<CacheStatus | null>(null);
  const [activeImage, setActiveImage] = useState<ImagePreviewData | null>(null);
  const [externalChangedPaths, setExternalChangedPaths] = useState<string[]>([]);
  const [visualDiffPair, setVisualDiffPair] = useState<{
    olderId: string;
    newerId: string;
  } | null>(null);
  const [formatRequest, setFormatRequest] = useState<{
    kind: FormatKind;
    nonce: number;
  } | null>(null);
  const [checkProfiles, setCheckProfiles] = useState<CheckProfile[]>([]);
  const [selectedProfileId, setSelectedProfileId] = useState("college_report");
  const [checkReport, setCheckReport] = useState<CheckReport | null>(null);
  const [checkRunning, setCheckRunning] = useState(false);
  const [refAudit, setRefAudit] = useState<ReferenceAudit | null>(null);
  const [snapshots, setSnapshots] = useState<SnapshotSummary[]>([]);
  const [snapshotCmp, setSnapshotCmp] = useState<SnapshotComparison | null>(null);
  const [builderOpen, setBuilderOpen] = useState(false);
  const [builderTab, setBuilderTab] = useState<BuilderTab>("table");
  const [theme, setTheme] = useState<"light" | "dark">(() => {
    try {
      return window.localStorage.getItem("setlo-theme") === "dark" ? "dark" : "light";
    } catch {
      return "light";
    }
  });
  const [systemAccent, setSystemAccent] = useState<SystemAccent>({
    hex: "#0a84ff",
    r: 10,
    g: 132,
    b: 255,
    source: "default",
  });
  const [insertRequest, setInsertRequest] = useState<{ text: string; nonce: number } | null>(null);
  const [jumpTarget, setJumpTarget] = useState<{ line: number; nonce: number } | null>(null);
  const [forwardHighlight, setForwardHighlight] = useState<
    (ForwardJumpResult & { nonce: number }) | null
  >(null);
  const [inlineEdit, setInlineEdit] = useState<InlineEditRequest | null>(null);
  const [inlineEditError, setInlineEditError] = useState<string | null>(null);
  const [aiConfig, setAiConfig] = useState<AiConfigStatus | null>(null);
  const [aiBusy, setAiBusy] = useState(false);
  const [aiError, setAiError] = useState<string | null>(null);
  const [aiSummary, setAiSummary] = useState<string | null>(null);
  const [lastAiUndo, setLastAiUndo] = useState<{
    file: string;
    previousContent: string;
    explanation: string;
  } | null>(null);
  const aiConfigRef = useRef<AiConfigStatus | null>(null);
  aiConfigRef.current = aiConfig;
  const aiRetryCountRef = useRef(0);
  const aiLastErrorSigRef = useRef<string | null>(null);

  const autosaveTimerRef = useRef<number | null>(null);
  const autoCompileTimerRef = useRef<number | null>(null);
  const workspaceRef = useRef(workspace);
  workspaceRef.current = workspace;
  const entryPathRef = useRef(entryPath);
  entryPathRef.current = entryPath;
  const compiledEntryPathRef = useRef(compiledEntryPath);
  compiledEntryPathRef.current = compiledEntryPath;
  const cursorRef = useRef(cursor);
  cursorRef.current = cursor;
  const autoCompileRef = useRef(autoCompile);
  autoCompileRef.current = autoCompile;
  const draftModeRef = useRef(draftMode);
  draftModeRef.current = draftMode;
  const onlyCachedRef = useRef(onlyCached);
  onlyCachedRef.current = onlyCached;
  const isCompilingRef = useRef(isCompiling);
  isCompilingRef.current = isCompiling;
  const fileMtimeMapRef = useRef<Map<string, string>>(new Map());
  const sessionRestoredRef = useRef(false);
  const completionIndexRef = useRef<ProjectCompletionIndex>({
    labels: [],
    citations: [],
  });
  const hoverIndexRef = useRef<EditorHoverIndex>({
    citations: {},
    labels: {},
  });
  const jumpNonceRef = useRef(1);
  const insertNonceRef = useRef(1);
  const formatNonceRef = useRef(1);
  const forwardClearTimerRef = useRef<number | null>(null);
  const runCompileRef = useRef<((explicitEntry?: string) => Promise<void>) | null>(null);

  const {
    recentProjects,
    initialSession,
    trackRecentProject,
    persistSession,
    readPerProjectSettings,
    writePerProjectSettings,
  } = useAppSettings();

  const effectiveAccent = useMemo<SystemAccent>(() => {
    if (editorPrefs.accentOverride && /^#[0-9a-f]{6}$/i.test(editorPrefs.accentOverride)) {
      const hex = editorPrefs.accentOverride;
      return {
        hex,
        r: Number.parseInt(hex.slice(1, 3), 16),
        g: Number.parseInt(hex.slice(3, 5), 16),
        b: Number.parseInt(hex.slice(5, 7), 16),
        source: "custom",
      };
    }
    return systemAccent;
  }, [editorPrefs.accentOverride, systemAccent]);

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
    applySystemAccentToRoot(effectiveAccent, theme);
    try {
      window.localStorage.setItem("setlo-theme", theme);
    } catch {
      // Ignore storage errors in restricted environments.
    }
  }, [theme, effectiveAccent]);

  useEffect(() => {
    const syncAccent = () => {
      fetchSystemAccent()
        .then((accent) => setSystemAccent(accent))
        .catch(() => {
          // Ignore outside Tauri runtime (e.g., unit tests).
        });
    };
    syncAccent();
    window.addEventListener("focus", syncAccent);
    return () => window.removeEventListener("focus", syncAccent);
  }, []);

  const activeTab = getActiveTab(workspace);

  const texFiles = useMemo(
    () => (project ? collectTexFiles(project.entries) : []),
    [project],
  );

  const outlineHeadings = useMemo(
    () =>
      activeTab && activeTab.path.toLowerCase().endsWith(".tex")
        ? extractOutline(activeTab.content)
        : [],
    [activeTab?.path, activeTab?.content],
  );

  const selectedProfile = useMemo(
    () =>
      checkProfiles.find((p) => p.id === selectedProfileId) ??
      checkProfiles[0] ??
      null,
    [checkProfiles, selectedProfileId],
  );

  useEffect(() => {
    loadCheckProfiles()
      .then((list) => {
        setCheckProfiles(list);
        if (list.length > 0) setSelectedProfileId(list[0].id);
      })
      .catch(() => {
        // Ignore outside Tauri runtime (e.g., unit tests).
      });
    inspectTectonicCache()
      .then(setCacheStatus)
      .catch(() => {
        // Ignore outside Tauri runtime.
      });
    getAiConfig()
      .then(setAiConfig)
      .catch(() => {
        // Ignore outside Tauri runtime.
      });
  }, []);

  useEffect(() => {
    detectCompilers()
      .then((info) => {
        setCompilers(info);
        if (!info.tectonicAvailable && info.latexmkAvailable) {
          setEngine("latexmk");
        }
      })
      .catch(() => {
        setCompilers({
          tectonicAvailable: false,
          tectonicPath: null,
          latexmkAvailable: false,
          latexmkPath: null,
        });
      });
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    listen<string>("compile://progress", (event) => {
      setCompileProgress(event.payload);
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {
        // Ignore outside Tauri runtime (e.g., unit tests).
      });
    return () => {
      unlisten?.();
    };
  }, []);

  const refreshCompletionIndex = useCallback(async (entries: FileNode[]) => {
    const texPaths: string[] = [];
    const bibPaths: string[] = [];
    const walk = (nodes: FileNode[]) => {
      for (const n of nodes) {
        if (n.kind === "dir" && n.children) walk(n.children);
        else if (n.kind === "file") {
          const lower = n.path.toLowerCase();
          if (lower.endsWith(".tex")) texPaths.push(n.path);
          else if (lower.endsWith(".bib")) bibPaths.push(n.path);
        }
      }
    };
    walk(entries);

    const readMany = async (paths: string[]) => {
      const results = await Promise.all(
        paths.map(async (p) => {
          const openTab = workspaceRef.current.tabs.find((t) => t.path === p);
          if (openTab) return openTab.content;
          try {
            return (await readProjectFile(p)).content;
          } catch {
            return "";
          }
        }),
      );
      return results;
    };

    const [texContents, bibContents] = await Promise.all([
      readMany(texPaths),
      readMany(bibPaths),
    ]);

    completionIndexRef.current = {
      labels: scanLabels(texContents),
      citations: scanBibKeys(bibContents),
    };
    hoverIndexRef.current = {
      citations: extractBibCitationDetails(bibContents),
      labels: extractLabelDetails(
        texPaths.map((p, idx) => ({ path: p, content: texContents[idx] ?? "" })),
      ),
    };
  }, []);

  const clearAutosaveTimer = useCallback(() => {
    if (autosaveTimerRef.current !== null) {
      window.clearTimeout(autosaveTimerRef.current);
      autosaveTimerRef.current = null;
    }
  }, []);

  const clearAutoCompileTimer = useCallback(() => {
    if (autoCompileTimerRef.current !== null) {
      window.clearTimeout(autoCompileTimerRef.current);
      autoCompileTimerRef.current = null;
    }
  }, []);

  const persistFile = useCallback(async (relPath: string, content: string) => {
    setWorkspace((prev) => markTabSaving(prev, relPath));
    try {
      await writeProjectFile(relPath, content);
      setWorkspace((prev) => markTabSaved(prev, relPath, content));
      void clearRecoveryDraft(relPath).catch(() => {});
      return true;
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setWorkspace((prev) => markTabSaveError(prev, relPath, message));
      setNotice(`Save failed: ${message}`);
      return false;
    }
  }, []);

  const saveAllDirtyTabs = useCallback(async () => {
    clearAutosaveTimer();
    const dirty = workspaceRef.current.tabs.filter(
      (t) => t.content !== t.savedContent,
    );
    for (const tab of dirty) {
      const ok = await persistFile(tab.path, tab.content);
      if (!ok) return false;
    }
    return true;
  }, [clearAutosaveTimer, persistFile]);

  const reloadOpenTabsFromDisk = useCallback(async () => {
    const refreshedTabs = await Promise.all(
      workspaceRef.current.tabs.map(async (tab) => {
        try {
          const loaded = await readProjectFile(tab.path);
          return {
            ...tab,
            content: loaded.content,
            savedContent: loaded.content,
            saveStatus: "saved" as const,
            saveError: undefined,
          };
        } catch {
          return tab;
        }
      }),
    );
    setWorkspace((prev) => {
      const next = { ...prev, tabs: refreshedTabs };
      workspaceRef.current = next;
      return next;
    });
    setExternalChangedPaths([]);
    fileMtimeMapRef.current.clear();
  }, []);

  const projectSearch = useProjectSearch(
    project !== null,
    saveAllDirtyTabs,
    reloadOpenTabsFromDisk,
    setNotice,
  );

  const runAiFixRef = useRef<
    ((
      targetFile: string,
      errorLog: string,
      errorLine: number | null,
      fallbackFile: string,
      isAuto: boolean,
    ) => Promise<void>) | null
  >(null);

  const runCompile = useCallback(
    async (explicitEntry?: string, isAutoRetry = false) => {
      if (!project) return;
      const active = getActiveTab(workspaceRef.current);
      const target = chooseCompileTarget(
        explicitEntry,
        active,
        entryPathRef.current,
        texFiles,
      );
      if (!target) {
        setNotice("No .tex file found in this project.");
        return;
      }

      clearAutoCompileTimer();
      setNotice(null);
      if (!isAutoRetry) {
        setAiError(null);
        setAiSummary(null);
        aiRetryCountRef.current = 0;
        aiLastErrorSigRef.current = null;
      }
      const savedOk = await saveAllDirtyTabs();
      if (!savedOk) return;

      entryPathRef.current = target;
      setEntryPath(target);
      setRightOpen(true);
      setCompileProgress(
        onlyCachedRef.current
          ? "Starting offline compile (-C)…"
          : draftModeRef.current
            ? "Starting fast draft compile (-r 0)…"
            : "Starting compiler…",
      );
      setIsCompiling(true);
      try {
        const outcome = await compileProject(
          target,
          engine,
          draftModeRef.current,
          onlyCachedRef.current,
        );
        setLastOutcome(outcome);
        if (outcome.diagnostics.length > 0) {
          setCoachOpen(true);
        } else if (outcome.ok) {
          setCoachOpen(false);
        }
        if (outcome.ok) {
          aiRetryCountRef.current = 0;
          aiLastErrorSigRef.current = null;
          setAiError(null);
        }
        if (outcome.ok && outcome.hasPdf) {
          const bytes = await readLastPdf();
          setPdfBytes(bytes);
          setCompiledEntryPath(outcome.entryPath);
          void refreshSnapshots();
          void inspectTectonicCache().then(setCacheStatus).catch(() => {});
        } else if (
          !outcome.ok &&
          !outcome.cancelled &&
          !outcome.timedOut &&
          aiConfigRef.current?.autoFixOnError
        ) {
          const cfg = aiConfigRef.current;
          if (cfg.provider !== "ollama" && !cfg.hasApiKey) {
            setAiError(
              "No AI API key saved. Click AI Settings to paste your key (or switch to Local Ollama).",
            );
            setCoachOpen(true);
          } else {
            const firstErr = outcome.diagnostics.find((d) => d.severity === "error");
            const errorSig = `${firstErr?.ruleId ?? "err"}:${firstErr?.file ?? outcome.entryPath}:${firstErr?.line ?? 0}:${(firstErr?.detail ?? outcome.error ?? "").slice(0, 80)}`;
            if (
              aiRetryCountRef.current < 3 &&
              aiLastErrorSigRef.current !== errorSig
            ) {
              aiRetryCountRef.current += 1;
              aiLastErrorSigRef.current = errorSig;
              void runAiFixRef.current?.(
                firstErr?.file ?? outcome.entryPath,
                outcome.log,
                firstErr?.line ?? null,
                outcome.entryPath,
                true,
              );
            }
          }
        }
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        setNotice(`Compile error: ${message}`);
      } finally {
        setIsCompiling(false);
        setCompileProgress(null);
      }
    },
    [project, texFiles, saveAllDirtyTabs, engine, clearAutoCompileTimer],
  );
  runCompileRef.current = runCompile;

  const handleSaveAndCompile = useCallback(async () => {
    await runCompile(undefined, false);
  }, [runCompile]);

  const handleRunAiFix = useCallback(
    async (
      targetFile: string,
      errorLog: string,
      errorLine: number | null,
      fallbackFile: string | null = null,
      isAuto = false,
    ) => {
      if (!project) return;
      const cfg = aiConfigRef.current;
      if (!cfg) return;
      if (cfg.provider !== "ollama" && !cfg.hasApiKey) {
        const msg =
          "No AI API key saved. Open Preferences -> AI Error Auto-Fix, paste your API key, and click Save AI settings (or pick Local Ollama).";
        setAiError(msg);
        setCoachOpen(true);
        setSettingsOpen(true);
        setNotice(msg);
        return;
      }
      setAiBusy(true);
      setAiError(null);
      setNotice(
        `Asking ${cfg.provider === "ollama" ? "local Ollama" : `${cfg.provider} (${cfg.model})`} to fix ${targetFile}…`,
      );
      try {
        await saveAllDirtyTabs();
        const suggestion = await suggestAiFix(
          targetFile,
          errorLog,
          errorLine,
          fallbackFile ?? entryPathRef.current,
        );
        // Preserve the earliest pre-AI content when chaining multi-step auto-fixes.
        setLastAiUndo((prev) =>
          prev && prev.file === suggestion.targetFile
            ? { ...prev, explanation: suggestion.explanation }
            : {
                file: suggestion.targetFile,
                previousContent: suggestion.originalContent,
                explanation: suggestion.explanation,
              },
        );
        void saveRecoveryDraft(suggestion.targetFile, suggestion.originalContent).catch(() => {});
        await writeProjectFile(suggestion.targetFile, suggestion.fixedContent);
        setWorkspace((prev) => {
          const exists = prev.tabs.some((t) => t.path === suggestion.targetFile);
          const next = exists
            ? {
                ...prev,
                tabs: prev.tabs.map((t) =>
                  t.path === suggestion.targetFile
                    ? {
                        ...t,
                        content: suggestion.fixedContent,
                        savedContent: suggestion.fixedContent,
                        saveStatus: "saved" as const,
                        saveError: undefined,
                      }
                    : t,
                ),
              }
            : openOrFocusTab(prev, suggestion.targetFile, suggestion.fixedContent);
          workspaceRef.current = next;
          return next;
        });
        setAiSummary(`${suggestion.targetFile}: ${suggestion.explanation}`);
        setNotice(`AI fixed ${suggestion.targetFile}: ${suggestion.explanation}`);
        await runCompile(entryPathRef.current ?? suggestion.targetFile, isAuto);
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        setAiError(message);
        setCoachOpen(true);
        setNotice(`AI Fix failed: ${message}`);
      } finally {
        setAiBusy(false);
      }
    },
    [project, saveAllDirtyTabs, runCompile, setNotice],
  );
  runAiFixRef.current = handleRunAiFix;

  const handleRevertAiFix = useCallback(async () => {
    if (!lastAiUndo) return;
    try {
      await writeProjectFile(lastAiUndo.file, lastAiUndo.previousContent);
      setWorkspace((prev) => {
        const next = {
          ...prev,
          tabs: prev.tabs.map((t) =>
            t.path === lastAiUndo.file
              ? {
                  ...t,
                  content: lastAiUndo.previousContent,
                  savedContent: lastAiUndo.previousContent,
                  saveStatus: "saved" as const,
                  saveError: undefined,
                }
              : t,
          ),
        };
        workspaceRef.current = next;
        return next;
      });
      setNotice(`Reverted AI fix on ${lastAiUndo.file}.`);
      setLastAiUndo(null);
    } catch (err) {
      setNotice(`Could not revert AI fix: ${err instanceof Error ? err.message : String(err)}`);
    }
  }, [lastAiUndo, setNotice]);

  const handleCancelCompile = useCallback(async () => {
    try {
      await cancelCompile();
    } catch {
      // Ignore cancel race when process already finished.
    }
  }, []);

  const handleRefreshProject = useCallback(async () => {
    if (!project) return;
    setNotice(null);
    try {
      const entries = await listProjectTree();
      setProject((prev) => (prev ? { ...prev, entries } : prev));
      await runCompile();
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setNotice(`Could not refresh project: ${message}`);
    }
  }, [project, runCompile]);

  const openProjectAtPath = useCallback(
    async (folderPath: string, restoreTabs?: string[], restoreActive?: string | null) => {
      const info = await openProject(folderPath);
      clearAutosaveTimer();
      clearAutoCompileTimer();
      setFilesTab("tree");
      projectSearch.resetSearch();
      setActiveImage(null);
      setExternalChangedPaths([]);
      fileMtimeMapRef.current.clear();

      const savedProj = await readPerProjectSettings();
      const foundTex = collectTexFiles(info.entries);
      const defaultEntry =
        (savedProj?.entryPath && foundTex.includes(savedProj.entryPath)
          ? savedProj.entryPath
          : null) ?? pickDefaultEntryTex(foundTex, null);
      if (savedProj) {
        if (savedProj.engine === "latexmk" || savedProj.engine === "tectonic") {
          setEngine(savedProj.engine);
        }
        setDraftMode(savedProj.draftMode);
        setAutoCompile(savedProj.autoCompile);
        setOnlyCached(savedProj.onlyCached);
        if (savedProj.checkProfileId) {
          setSelectedProfileId(savedProj.checkProfileId);
        }
      }

      setProject(info);
      setEntryPath(defaultEntry);
      setCompiledEntryPath(null);
      setPdfBytes(null);
      setLastOutcome(null);
      setRailSection("files");
      setLeftOpen(true);

      let nextWs: TabWorkspaceState = { tabs: [], activePath: null };
      const targets =
        restoreTabs && restoreTabs.length > 0
          ? restoreTabs
          : defaultEntry
            ? [defaultEntry]
            : [];
      for (const rel of targets.slice(0, 12)) {
        try {
          const loaded = await readProjectFile(rel);
          nextWs = openOrFocusTab(nextWs, loaded.path, loaded.content);
        } catch {
          // Ignore deleted tabs from old sessions.
        }
      }
      if (restoreActive && nextWs.tabs.some((t) => t.path === restoreActive)) {
        nextWs = { ...nextWs, activePath: restoreActive };
      }
      setWorkspace(nextWs);
      workspaceRef.current = nextWs;

      // Keep compile target aligned with the restored active tab when it is a standalone .tex file.
      const restoredActiveTab = getActiveTab(nextWs);
      if (
        restoredActiveTab &&
        restoredActiveTab.path.toLowerCase().endsWith(".tex") &&
        hasDocumentClass(restoredActiveTab.content)
      ) {
        entryPathRef.current = restoredActiveTab.path;
        setEntryPath(restoredActiveTab.path);
      } else {
        entryPathRef.current = defaultEntry;
      }

      setInlineEdit(null);
      setInlineEditError(null);
      setForwardHighlight(null);
      setRefAudit(null);
      setSnapshots([]);
      setSnapshotCmp(null);
      setCheckReport(null);
      void trackRecentProject(info.path, info.name);
      void refreshCompletionIndex(info.entries);
      void listSnapshots().then(setSnapshots).catch(() => {});
      void auditReferences().then(setRefAudit).catch(() => {});
      void loadRecoveryDrafts()
        .then((drafts) => {
          if (drafts.length > 0) {
            const first = drafts[0];
            if (
              window.confirm(
                `Found ${drafts.length} unsaved recovery draft(s) (e.g. '${first.relPath}'). Restore into open tabs?`,
              )
            ) {
              setWorkspace((prev) => {
                let next = prev;
                for (const d of drafts) {
                  const exists = next.tabs.some((t) => t.path === d.relPath);
                  next = exists
                    ? updateTabContent(next, d.relPath, d.content)
                    : openOrFocusTab(next, d.relPath, d.content);
                }
                workspaceRef.current = next;
                return next;
              });
            }
          }
        })
        .catch(() => {});
    },
    [
      clearAutosaveTimer,
      clearAutoCompileTimer,
      projectSearch,
      readPerProjectSettings,
      trackRecentProject,
      refreshCompletionIndex,
    ],
  );

  const handleOpenFolder = useCallback(async () => {
    setNotice(null);
    try {
      const folder = await pickProjectFolder();
      if (!folder) return;
      await openProjectAtPath(folder);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setNotice(`Could not open folder: ${message}`);
    }
  }, [openProjectAtPath]);

  const handleImportZipProject = useCallback(async () => {
    setNotice(null);
    try {
      const zipPath = await pickZipFile();
      if (!zipPath) return;
      const destDir = await pickExtractDestination();
      if (!destDir) return;
      const info = await importZipProject(zipPath, destDir);
      await openProjectAtPath(info.path);
      setNotice(`Imported .zip project "${info.name}".`);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setNotice(`Could not import .zip: ${message}`);
    }
  }, [openProjectAtPath]);

  // Restore last opened session once on launch.
  useEffect(() => {
    if (sessionRestoredRef.current || !initialSession?.projectPath || project) return;
    sessionRestoredRef.current = true;
    if (initialSession.theme === "dark" || initialSession.theme === "light") {
      setTheme(initialSession.theme);
    }
    if (Number.isFinite(initialSession.zoom)) {
      setZoom(initialSession.zoom);
    }
    if (initialSession.zoomMode === "fit" || initialSession.zoomMode === "manual") {
      setZoomMode(initialSession.zoomMode);
    }
    if (initialSession.layout === "continuous" || initialSession.layout === "single") {
      setLayout(initialSession.layout);
    }
    void openProjectAtPath(
      initialSession.projectPath,
      initialSession.openTabs,
      initialSession.activeTab,
    ).catch(() => {
      // Ignore if the previous folder was moved or deleted.
    });
  }, [initialSession, project, openProjectAtPath]);

  // Persist last session and per-project settings cleanly.
  useEffect(() => {
    if (!project) return;
    const timer = window.setTimeout(() => {
      void persistSession({
        projectPath: project.path,
        openTabs: workspace.tabs.map((t) => t.path),
        activeTab: workspace.activePath,
        zoom,
        zoomMode,
        layout,
        theme,
      });
      void writePerProjectSettings({
        entryPath,
        engine,
        draftMode,
        autoCompile,
        onlyCached,
        checkProfileId: selectedProfileId,
      });
    }, 600);
    return () => window.clearTimeout(timer);
  }, [
    project,
    workspace.tabs,
    workspace.activePath,
    zoom,
    zoomMode,
    layout,
    theme,
    entryPath,
    engine,
    draftMode,
    autoCompile,
    onlyCached,
    selectedProfileId,
    persistSession,
    writePerProjectSettings,
  ]);

  // Lightweight polling watcher for external edits (Git / OneDrive / VS Code).
  useEffect(() => {
    if (!project || workspace.tabs.length === 0) return;
    const interval = window.setInterval(() => {
      const paths = workspaceRef.current.tabs.map((t) => t.path);
      if (paths.length === 0) return;
      getFileMtimes(paths)
        .then((stamps) => {
          const changed: string[] = [];
          for (const st of stamps) {
            if (!st.exists) continue;
            const sig = `${st.modifiedMs}:${st.sizeBytes}`;
            const prev = fileMtimeMapRef.current.get(st.path);
            fileMtimeMapRef.current.set(st.path, sig);
            if (prev && prev !== sig) {
              const tab = workspaceRef.current.tabs.find((t) => t.path === st.path);
              if (tab && tab.saveStatus === "saved" && tab.content === tab.savedContent) {
                changed.push(st.path);
              }
            }
          }
          if (changed.length > 0) {
            setExternalChangedPaths((prev) =>
              Array.from(new Set([...prev, ...changed])),
            );
          }
        })
        .catch(() => {
          // Ignore transient FS checks.
        });
    }, 2500);
    return () => window.clearInterval(interval);
  }, [project, workspace.tabs.length]);

  const handleRefreshTree = useCallback(async () => {
    if (!project) return;
    setNotice(null);
    try {
      const entries = await listProjectTree();
      setProject((prev) => (prev ? { ...prev, entries } : prev));
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setNotice(`Could not refresh folder: ${message}`);
    }
  }, [project]);

  const handleOpenFile = useCallback(
    async (relPath: string, autoCompileStandalone = false) => {
      setNotice(null);
      if (isImagePath(relPath)) {
        try {
          const img = await readProjectImage(relPath);
          setActiveImage(img);
        } catch (err) {
          const message = err instanceof Error ? err.message : String(err);
          setNotice(`Could not preview image: ${message}`);
        }
        return;
      }

      setActiveImage(null);
      const prevActive = workspaceRef.current.activePath;
      const alreadyOpen = workspaceRef.current.tabs.find(
        (t) => t.path === relPath,
      );
      let fileContent: string;
      if (alreadyOpen) {
        fileContent = alreadyOpen.content;
        setWorkspace((prev) => ({ ...prev, activePath: relPath }));
      } else {
        try {
          const loaded = await readProjectFile(relPath);
          fileContent = loaded.content;
          setWorkspace((prev) =>
            openOrFocusTab(prev, loaded.path, loaded.content),
          );
        } catch (err) {
          const message = err instanceof Error ? err.message : String(err);
          setNotice(`Could not open file: ${message}`);
          return;
        }
      }

      // Smart root detection: standalone files become the entry; partial chapters resolve their parent root.
      let nextEntry = resolveEntryOnFocus(
        relPath,
        fileContent,
        entryPathRef.current,
      );
      if (relPath.toLowerCase().endsWith(".tex") && nextEntry !== relPath) {
        try {
          const smartRoot = await detectRootTex(relPath);
          if (smartRoot) nextEntry = smartRoot;
        } catch {
          // Keep current entry fallback.
        }
      }
      if (nextEntry !== entryPathRef.current) {
        entryPathRef.current = nextEntry;
        setEntryPath(nextEntry);
      }

      const canAutoCompile =
        autoCompileStandalone &&
        prevActive !== relPath &&
        nextEntry === relPath &&
        nextEntry !== compiledEntryPathRef.current &&
        (engine === "tectonic"
          ? (compilers?.tectonicAvailable ?? false)
          : (compilers?.latexmkAvailable ?? false));

      if (canAutoCompile && nextEntry) {
        void runCompileRef.current?.(nextEntry);
      }
    },
    [engine, compilers],
  );

  const handleSelectEntry = useCallback(
    (nextPath: string) => {
      if (!nextPath) return;
      entryPathRef.current = nextPath;
      setEntryPath(nextPath);
      const available =
        engine === "tectonic"
          ? (compilers?.tectonicAvailable ?? false)
          : (compilers?.latexmkAvailable ?? false);
      if (available && project) {
        void runCompileRef.current?.(nextPath);
      }
    },
    [engine, compilers, project],
  );

  const handleEditorChange = useCallback(
    (nextContent: string) => {
      const tab = getActiveTab(workspaceRef.current);
      if (!tab) return;
      const targetPath = tab.path;
      // Update ref synchronously so an immediate Ctrl+S never saves stale text.
      const nextState = updateTabContent(workspaceRef.current, targetPath, nextContent);
      workspaceRef.current = nextState;
      setWorkspace(nextState);

      clearAutosaveTimer();
      autosaveTimerRef.current = window.setTimeout(() => {
        const latest = workspaceRef.current.tabs.find(
          (t) => t.path === targetPath,
        );
        if (latest && latest.content !== latest.savedContent) {
          void saveRecoveryDraft(latest.path, latest.content).catch(() => {});
          void persistFile(latest.path, latest.content);
        }
      }, editorPrefsRef.current.autosaveDelayMs);

      clearAutoCompileTimer();
      if (autoCompileRef.current) {
        autoCompileTimerRef.current = window.setTimeout(() => {
          if (!isCompilingRef.current && autoCompileRef.current) {
            void runCompileRef.current?.();
          }
        }, AUTO_COMPILE_DELAY_MS);
      }
    },
    [clearAutosaveTimer, clearAutoCompileTimer, persistFile],
  );

  const handleCloseTab = useCallback(
    async (relPath: string) => {
      const tab = workspaceRef.current.tabs.find((t) => t.path === relPath);
      if (tab && tab.content !== tab.savedContent) {
        await persistFile(tab.path, tab.content);
      }
      setWorkspace((prev) => closeTab(prev, relPath));
    },
    [persistFile],
  );

  const handleApplyUnicodeGuard = useCallback(async () => {
    if (!project || !entryPath) return;
    setNotice(null);
    try {
      const openTab = workspaceRef.current.tabs.find((t) => t.path === entryPath);
      const source = openTab
        ? openTab.content
        : (await readProjectFile(entryPath)).content;
      const fixed = guardPdfTexUnicodeLines(source);
      if (!fixed.changed) {
        setNotice(
          "No unguarded \\input{glyphtounicode} or \\pdfgentounicode=1 lines were found in the entry file.",
        );
        return;
      }
      await writeProjectFile(entryPath, fixed.content);
      setWorkspace((prev) => {
        const exists = prev.tabs.some((t) => t.path === entryPath);
        if (!exists) {
          return openOrFocusTab(prev, entryPath, fixed.content);
        }
        return {
          ...prev,
          tabs: prev.tabs.map((t) =>
            t.path === entryPath
              ? {
                  ...t,
                  content: fixed.content,
                  savedContent: fixed.content,
                  saveStatus: "saved",
                  saveError: undefined,
                }
              : t,
          ),
        };
      });
      await runCompile(entryPath);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setNotice(`Could not apply compatibility fix: ${message}`);
    }
  }, [project, entryPath, runCompile]);

  const handleCoachJumpToLine = useCallback(
    async (file: string | null, line: number) => {
      if (!project) return;
      const targetFile =
        file && texFiles.includes(file)
          ? file
          : entryPath ?? workspaceRef.current.activePath;
      if (!targetFile) return;
      await handleOpenFile(targetFile);
      jumpNonceRef.current += 1;
      setJumpTarget({ line, nonce: jumpNonceRef.current });
    },
    [project, texFiles, entryPath, handleOpenFile],
  );

  const handleApplyCoachFix = useCallback(
    async (card: LogCard) => {
      if (!project) return;
      setNotice(null);
      const targetFile =
        card.fix?.kind === "guard_pdftex_unicode"
          ? entryPath
          : card.file && texFiles.includes(card.file)
            ? card.file
            : entryPath;
      if (!targetFile) {
        setNotice("Could not determine which file to fix.");
        return;
      }
      try {
        const openTab = workspaceRef.current.tabs.find(
          (t) => t.path === targetFile,
        );
        const source = openTab
          ? openTab.content
          : (await readProjectFile(targetFile)).content;
        const result = applyDiagnosticFix(source, card);
        if (!result.changed) {
          setNotice(result.reason ?? "Could not apply automatic fix.");
          return;
        }
        await writeProjectFile(targetFile, result.content);
        setWorkspace((prev) => {
          const exists = prev.tabs.some((t) => t.path === targetFile);
          const next = exists
            ? {
                ...prev,
                tabs: prev.tabs.map((t) =>
                  t.path === targetFile
                    ? {
                        ...t,
                        content: result.content,
                        savedContent: result.content,
                        saveStatus: "saved" as const,
                        saveError: undefined,
                      }
                    : t,
                ),
              }
            : openOrFocusTab(prev, targetFile, result.content);
          workspaceRef.current = next;
          return next;
        });
        await runCompile(entryPath ?? targetFile);
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        setNotice(`Could not apply fix: ${message}`);
      }
    },
    [project, entryPath, texFiles, runCompile],
  );

  const refreshRefAudit = useCallback(async () => {
    if (!project) return;
    try {
      const res = await auditReferences();
      setRefAudit(res);
    } catch (err) {
      setNotice(`Reference scan failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  }, [project]);

  const refreshSnapshots = useCallback(async () => {
    if (!project) return;
    try {
      const list = await listSnapshots();
      setSnapshots(list);
    } catch {
      // Ignore outside active project.
    }
  }, [project]);

  const handleInsertIntoEditor = useCallback((text: string) => {
    insertNonceRef.current += 1;
    setInsertRequest({ text, nonce: insertNonceRef.current });
  }, []);

  const handleFormatEditor = useCallback((kind: FormatKind) => {
    formatNonceRef.current += 1;
    setFormatRequest({ kind, nonce: formatNonceRef.current });
  }, []);

  const handleDropAssetFile = useCallback(
    async (file: File) => {
      if (!project) return;
      setNotice(null);
      try {
        const buffer = await file.arrayBuffer();
        const b64 = arrayBufferToBase64(buffer);
        const target = `figures/${file.name}`;
        const savedRel = await importAssetBytes(target, b64);
        const entries = await listProjectTree();
        setProject((prev) => (prev ? { ...prev, entries } : prev));
        if (isImagePath(savedRel)) {
          const snippet = [
            "\\begin{figure}[htbp]",
            "  \\centering",
            `  \\includegraphics[width=0.8\\linewidth]{${savedRel}}`,
            `  \\caption{Caption for ${file.name}.}`,
            "\\end{figure}",
          ].join("\n");
          handleInsertIntoEditor(`\n${snippet}\n`);
        }
        setNotice(`Imported dropped file to ${savedRel}`);
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        setNotice(`Drop import failed: ${message}`);
      }
    },
    [project, handleInsertIntoEditor],
  );

  const handleExportSubmissionBundle = useCallback(async () => {
    if (!project || !selectedProfile) return;
    setNotice(null);
    setCheckRunning(true);
    try {
      await saveAllDirtyTabs();
      const report = await runSubmissionCheck(selectedProfile);
      setCheckReport(report);
      const summaryLines = [
        `Setlo Submission Check — ${project.name}`,
        `Profile: ${selectedProfile.name}`,
        `Result: ${report.passCount} pass, ${report.warnCount} warn, ${report.failCount} fail`,
        "",
        ...report.items.map(
          (item) => `[${item.status.toUpperCase()}] ${item.label}: ${item.summary}`,
        ),
      ].join("\n");
      const safeName = project.name.replace(/[^\w.-]+/g, "_") || "submission";
      const dest = await pickBundleExportPath(`${safeName}-bundle.zip`);
      if (!dest) return;
      const pdfName = compiledEntryPath
        ? suggestedPdfName(compiledEntryPath)
        : "submission.pdf";
      const bytes = await exportSubmissionBundle(
        dest,
        summaryLines,
        pdfBytes !== null,
        pdfName,
      );
      setNotice(`Exported submission bundle (${Math.round(bytes / 1024)} KB).`);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setNotice(`Bundle export failed: ${message}`);
    } finally {
      setCheckRunning(false);
    }
  }, [project, selectedProfile, saveAllDirtyTabs, compiledEntryPath, pdfBytes]);

  const handleDeleteFolder = useCallback(
    async (relPath: string) => {
      if (!project) return;
      if (
        !window.confirm(
          `Delete folder '${relPath}' and ALL files inside it from disk?`,
        )
      ) {
        return;
      }
      setNotice(null);
      try {
        await deleteProjectFolder(relPath);
        setWorkspace((prev) => {
          const remaining = prev.tabs.filter(
            (t) => t.path !== relPath && !t.path.startsWith(`${relPath}/`),
          );
          const next: TabWorkspaceState = {
            tabs: remaining,
            activePath: remaining.some((t) => t.path === prev.activePath)
              ? prev.activePath
              : (remaining[0]?.path ?? null),
          };
          workspaceRef.current = next;
          return next;
        });
        const entries = await listProjectTree();
        setProject((prev) => (prev ? { ...prev, entries } : prev));
        void refreshCompletionIndex(entries);
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        setNotice(`Folder delete failed: ${message}`);
      }
    },
    [project, refreshCompletionIndex],
  );

  const handleImportAsset = useCallback(async () => {
    if (!project) return;
    setNotice(null);
    try {
      const source = await pickAssetFile();
      if (!source) return;
      const importedRel = await importProjectAsset(source);
      const entries = await listProjectTree();
      setProject((prev) => (prev ? { ...prev, entries } : prev));
      setNotice(`Imported ${importedRel}`);
      void refreshCompletionIndex(entries);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setNotice(`Import failed: ${message}`);
    }
  }, [project, refreshCompletionIndex]);

  const handleExportSourceZip = useCallback(async () => {
    if (!project) return;
    setNotice(null);
    try {
      await saveAllDirtyTabs();
      const safeName = project.name.replace(/[^\w.-]+/g, "_") || "project";
      const dest = await pickSourceZipExportPath(`${safeName}-source.zip`);
      if (!dest) return;
      const bytes = await exportProjectZip(dest);
      setNotice(`Exported source archive (${Math.round(bytes / 1024)} KB).`);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setNotice(`Source export failed: ${message}`);
    }
  }, [project, saveAllDirtyTabs]);

  const handleRenameFile = useCallback(
    async (oldRel: string, newRel: string) => {
      if (!project) return;
      setNotice(null);
      try {
        const normalized = await renameProjectEntry(oldRel, newRel);
        const newName = normalized.split("/").pop() ?? normalized;
        setWorkspace((prev) => {
          const updatedTabs = prev.tabs.map((t) => {
            if (t.path === oldRel) {
              return { ...t, path: normalized, name: newName };
            }
            if (t.path.startsWith(`${oldRel}/`)) {
              const nextPath = `${normalized}${t.path.slice(oldRel.length)}`;
              return { ...t, path: nextPath };
            }
            return t;
          });
          const nextActive =
            prev.activePath === oldRel
              ? normalized
              : prev.activePath?.startsWith(`${oldRel}/`)
                ? `${normalized}${prev.activePath.slice(oldRel.length)}`
                : prev.activePath;
          const next: TabWorkspaceState = { activePath: nextActive, tabs: updatedTabs };
          workspaceRef.current = next;
          return next;
        });
        setEntryPath((prev) =>
          prev === oldRel
            ? normalized
            : prev?.startsWith(`${oldRel}/`)
              ? `${normalized}${prev.slice(oldRel.length)}`
              : prev,
        );
        const entries = await listProjectTree();
        setProject((prev) => (prev ? { ...prev, entries } : prev));
        void refreshCompletionIndex(entries);
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        setNotice(`Rename failed: ${message}`);
      }
    },
    [project, refreshCompletionIndex],
  );

  const handleDeleteFile = useCallback(
    async (relPath: string) => {
      if (!project) return;
      if (!window.confirm(`Delete '${relPath}' from this project folder?`)) {
        return;
      }
      setNotice(null);
      try {
        await deleteProjectFile(relPath);
        setWorkspace((prev) => {
          const next = closeTab(prev, relPath);
          workspaceRef.current = next;
          return next;
        });
        const entries = await listProjectTree();
        setProject((prev) => (prev ? { ...prev, entries } : prev));
        setEntryPath((prev) => {
          if (prev !== relPath) return prev;
          return pickDefaultEntryTex(collectTexFiles(entries), null);
        });
        void refreshCompletionIndex(entries);
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        setNotice(`Delete failed: ${message}`);
      }
    },
    [project, refreshCompletionIndex],
  );

  const handleRestoreSnapshot = useCallback(
    async (snapshotId: string, label: string) => {
      if (!project) return;
      if (
        !window.confirm(
          `Restore project source files to snapshot from ${label}? Unsaved changes will be replaced.`,
        )
      ) {
        return;
      }
      setNotice(null);
      clearAutoCompileTimer();
      try {
        const count = await restoreSnapshot(snapshotId);
        const entries = await listProjectTree();
        setProject((prev) => (prev ? { ...prev, entries } : prev));

        const refreshedTabs = await Promise.all(
          workspaceRef.current.tabs.map(async (tab) => {
            try {
              const loaded = await readProjectFile(tab.path);
              return {
                ...tab,
                content: loaded.content,
                savedContent: loaded.content,
                saveStatus: "saved" as const,
                saveError: undefined,
              };
            } catch {
              return tab;
            }
          }),
        );
        setWorkspace((prev) => {
          const next = { ...prev, tabs: refreshedTabs };
          workspaceRef.current = next;
          return next;
        });
        void refreshCompletionIndex(entries);
        setNotice(`Restored ${count} file(s) from ${label}.`);
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        setNotice(`Restore failed: ${message}`);
      }
    },
    [project, clearAutoCompileTimer, refreshCompletionIndex],
  );

  const handleCreateFromTemplate = useCallback(
    async (
      templateId: TemplateId,
      meta: { title: string; author: string; institution: string },
    ) => {
      setNotice(null);
      try {
        const parent = await pickProjectFolder();
        if (!parent) return;
        const info = await openProject(parent);
        const files = generateTemplateFiles(templateId, meta);
        for (const [relPath, content] of Object.entries(files)) {
          try {
            await createProjectFile(relPath, content);
          } catch {
            // If user selected a folder that already has the file, avoid overwriting silently.
          }
        }
        const entries = await listProjectTree();
        setProject({ ...info, entries });
        setEntryPath("main.tex");
        setCompiledEntryPath(null);
        setPdfBytes(null);
        setLastOutcome(null);
        setBuilderOpen(false);
        setRailSection("files");
        setLeftOpen(true);
        const main = await readProjectFile("main.tex");
        setWorkspace(openOrFocusTab({ tabs: [], activePath: null }, main.path, main.content));
        void refreshCompletionIndex(entries);
      } catch (err) {
        setNotice(`Template creation failed: ${err instanceof Error ? err.message : String(err)}`);
      }
    },
    [refreshCompletionIndex],
  );

  const handleRunSubmissionCheck = useCallback(async () => {
    if (!project || !selectedProfile) return;
    setNotice(null);
    setCheckRunning(true);
    setRailSection("check");
    setLeftOpen(true);
    try {
      await saveAllDirtyTabs();
      const report = await runSubmissionCheck(selectedProfile);
      setCheckReport(report);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setNotice(`Submission check failed: ${message}`);
    } finally {
      setCheckRunning(false);
    }
  }, [project, selectedProfile, saveAllDirtyTabs]);

  const handleCreateNewFile = useCallback(
    async (rawName: string) => {
      const trimmed = rawName.trim();
      if (!trimmed || !project) return;
      setNotice(null);
      try {
        if (newEntryKind === "folder") {
          await createProjectFolder(trimmed);
          const entries = await listProjectTree();
          setProject((prev) => (prev ? { ...prev, entries } : prev));
          setNewFileOpen(false);
          setNewFileName("");
          setNotice(`Created folder '${trimmed}'.`);
          return;
        }
        const starter = trimmed.toLowerCase().endsWith(".tex")
          ? "% New section\n"
          : "";
        const created = await createProjectFile(trimmed, starter);
        const entries = await listProjectTree();
        setProject((prev) => (prev ? { ...prev, entries } : prev));
        setWorkspace((prev) => openOrFocusTab(prev, created.path, created.content));
        if (!entryPath && created.path.toLowerCase().endsWith(".tex")) {
          setEntryPath(created.path);
        }
        setNewFileOpen(false);
        setNewFileName("");
        void refreshCompletionIndex(entries);
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        setNotice(`Could not create file: ${message}`);
      }
    },
    [project, entryPath, refreshCompletionIndex],
  );

  const handleExportPdf = useCallback(async () => {
    if (!pdfBytes) return;
    setNotice(null);
    try {
      const dest = await pickPdfExportPath(suggestedPdfName(entryPath));
      if (!dest) return;
      await exportPdf(dest);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setNotice(`Export failed: ${message}`);
    }
  }, [pdfBytes, entryPath]);

  const handleForwardSync = useCallback(async () => {
    const tab = getActiveTab(workspaceRef.current);
    if (!tab || !pdfBytes) return;
    setNotice(null);
    try {
      const hit = await synctexForward(tab.path, cursorRef.current.line);
      if (!hit) {
        setNotice("No SyncTeX match found for the current line. Compile once first.");
        return;
      }
      setRightOpen(true);
      jumpNonceRef.current += 1;
      setForwardHighlight({ ...hit, nonce: jumpNonceRef.current });
      if (forwardClearTimerRef.current !== null) {
        window.clearTimeout(forwardClearTimerRef.current);
      }
      forwardClearTimerRef.current = window.setTimeout(() => {
        setForwardHighlight(null);
      }, 2400);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setNotice(`SyncTeX jump failed: ${message}`);
    }
  }, [pdfBytes]);

  const handlePdfPointClick = useCallback(
    async (pageNumber: number, xPt: number, yPt: number) => {
      if (!project) return;
      try {
        const hit = await synctexBackward(pageNumber, xPt, yPt);
        if (!hit) return;
        await handleOpenFile(hit.file);
        jumpNonceRef.current += 1;
        setJumpTarget({ line: hit.line, nonce: jumpNonceRef.current });
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        setNotice(`SyncTeX jump failed: ${message}`);
      }
    },
    [project, handleOpenFile],
  );

  const handlePdfTextSelected = useCallback(
    async (
      pageNumber: number,
      xPt: number,
      yPt: number,
      selectedText: string,
    ) => {
      if (!project) return;
      setInlineEditError(null);
      try {
        const hit = await synctexBackward(pageNumber, xPt, yPt);
        if (!hit) {
          setNotice("Could not map selection to source via SyncTeX.");
          return;
        }
        setInlineEdit({
          pageNumber,
          xPt,
          yPt,
          selectedText,
          file: hit.file,
          line: hit.line,
        });
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        setNotice(`SyncTeX lookup failed: ${message}`);
      }
    },
    [project],
  );

  const handleCommitInlineEdit = useCallback(
    async (replacement: string) => {
      if (!inlineEdit) return;
      setInlineEditError(null);
      try {
        const openTab = workspaceRef.current.tabs.find(
          (t) => t.path === inlineEdit.file,
        );
        const source = openTab
          ? openTab.content
          : (await readProjectFile(inlineEdit.file)).content;

        const patched = applyInlineSourcePatch(
          source,
          inlineEdit.line,
          inlineEdit.selectedText,
          replacement,
        );
        if (!patched.ok) {
          setInlineEditError(patched.reason);
          return;
        }

        if (patched.nextSource === source) {
          setInlineEdit(null);
          return;
        }

        await writeProjectFile(inlineEdit.file, patched.nextSource);
        setWorkspace((prev) => {
          const exists = prev.tabs.some((t) => t.path === inlineEdit.file);
          if (!exists) {
            return openOrFocusTab(prev, inlineEdit.file, patched.nextSource);
          }
          return {
            ...prev,
            tabs: prev.tabs.map((t) =>
              t.path === inlineEdit.file
                ? {
                    ...t,
                    content: patched.nextSource,
                    savedContent: patched.nextSource,
                    saveStatus: "saved",
                    saveError: undefined,
                  }
                : t,
            ),
          };
        });
        setInlineEdit(null);
        window.getSelection()?.removeAllRanges();
        await runCompile();
      } catch (err) {
        setInlineEditError(err instanceof Error ? err.message : String(err));
      }
    },
    [inlineEdit, runCompile],
  );

  const handleToggleWordWrap = useCallback(() => {
    setWordWrap((prev) => !prev);
  }, []);

  const handleZoomIn = useCallback(() => {
    setZoomMode("manual");
    setZoom((prev) => stepZoom(prev, "in"));
  }, []);

  const handleZoomOut = useCallback(() => {
    setZoomMode("manual");
    setZoom((prev) => stepZoom(prev, "out"));
  }, []);

  const handleFitWidth = useCallback(() => {
    setZoomMode("fit");
  }, []);

  useEffect(() => {
    return () => {
      clearAutosaveTimer();
      clearAutoCompileTimer();
      if (forwardClearTimerRef.current !== null) {
        window.clearTimeout(forwardClearTimerRef.current);
      }
    };
  }, [clearAutosaveTimer, clearAutoCompileTimer]);

  useEffect(() => {
    if (!project) return;
    if (activeTab?.saveStatus === "saved") {
      void refreshCompletionIndex(project.entries);
    }
  }, [project, activeTab?.saveStatus, refreshCompletionIndex]);

  useEffect(() => {
    function onKeyDown(e: KeyboardEvent) {
      const ctrl = e.ctrlKey || e.metaKey;
      if (ctrl && e.shiftKey && e.key.toLowerCase() === "p") {
        e.preventDefault();
        setPaletteOpen((v) => !v);
        return;
      }
      if (ctrl && e.key.toLowerCase() === "s") {
        e.preventDefault();
        void handleSaveAndCompile();
        return;
      }
      if (ctrl && (e.key === "=" || e.key === "+")) {
        e.preventDefault();
        handleZoomIn();
        return;
      }
      if (ctrl && e.key === "-") {
        e.preventDefault();
        handleZoomOut();
        return;
      }
      if (ctrl && e.key === "0") {
        e.preventDefault();
        handleFitWidth();
        return;
      }
      if (ctrl && e.key.toLowerCase() === "p" && !e.shiftKey) {
        e.preventDefault();
        if (project) setQuickOpen((v) => !v);
        return;
      }
      if (ctrl && e.shiftKey && e.key.toLowerCase() === "z") {
        e.preventDefault();
        setZenMode((v) => !v);
        return;
      }
      if (e.key === "F11") {
        e.preventDefault();
        setRightOpen(true);
        setPdfFullscreen((v) => !v);
        return;
      }
      if (e.key === "Escape") {
        if (quickOpen) {
          setQuickOpen(false);
        } else if (settingsOpen) {
          setSettingsOpen(false);
        } else if (paletteOpen) {
          setPaletteOpen(false);
        } else if (pdfSearchOpen) {
          setPdfSearchOpen(false);
        } else if (pdfFullscreen) {
          setPdfFullscreen(false);
        } else if (zenMode) {
          setZenMode(false);
        }
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    project,
    handleSaveAndCompile,
    handleZoomIn,
    handleZoomOut,
    handleFitWidth,
    quickOpen,
    settingsOpen,
    zenMode,
    paletteOpen,
    pdfSearchOpen,
    pdfFullscreen,
  ]);

  function startResize(side: "left" | "right", startX: number) {
    const originWidth = side === "left" ? leftWidth : rightWidth;
    function onMove(ev: PointerEvent) {
      const delta = ev.clientX - startX;
      if (side === "left") {
        setLeftWidth(
          Math.max(MIN_SIDE_WIDTH, Math.min(MAX_SIDE_WIDTH, originWidth + delta)),
        );
      } else {
        setRightWidth(
          Math.max(MIN_PDF_WIDTH, Math.min(MAX_PDF_WIDTH, originWidth - delta)),
        );
      }
    }
    function onUp() {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      document.body.classList.remove("is-resizing");
    }
    document.body.classList.add("is-resizing");
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  }

  const saveLabel = activeTab
    ? activeTab.saveStatus === "saving"
      ? "Saving…"
      : activeTab.saveStatus === "unsaved"
        ? "Unsaved"
        : activeTab.saveStatus === "error"
          ? "Save error"
          : "Saved"
    : "Ready";

  const compileStatusLabel = isCompiling
    ? "Compiling…"
    : lastOutcome
      ? lastOutcome.ok
        ? `Compiled in ${formatDuration(lastOutcome.durationMs)}`
        : lastOutcome.cancelled
          ? "Cancelled"
          : lastOutcome.timedOut
            ? "Timed out"
            : "Build failed"
      : null;

  const engineAvailable =
    engine === "tectonic"
      ? (compilers?.tectonicAvailable ?? false)
      : (compilers?.latexmkAvailable ?? false);

  const paletteCommands = useMemo<PaletteCommand[]>(
    () => [
      {
        id: "open-folder",
        group: "Project",
        label: "Open project folder",
        run: () => void handleOpenFolder(),
      },
      {
        id: "new-file",
        group: "Project",
        label: "New file…",
        disabled: !project,
        run: () => {
          setRailSection("files");
          setLeftOpen(true);
          setNewFileOpen(true);
        },
      },
      {
        id: "compile",
        group: "Build",
        label: "Save and compile",
        shortcut: "Ctrl+S",
        disabled: !project || !entryPath || !engineAvailable || isCompiling,
        run: () => void handleSaveAndCompile(),
      },
      {
        id: "cancel-compile",
        group: "Build",
        label: "Cancel active compile",
        disabled: !isCompiling,
        run: () => void handleCancelCompile(),
      },
      {
        id: "refresh-compile",
        group: "Build",
        label: "Refresh files and recompile",
        disabled: !project || isCompiling,
        run: () => void handleRefreshProject(),
      },
      {
        id: "run-check",
        group: "Check",
        label: "Run Submission Check",
        disabled: !project,
        run: () => void handleRunSubmissionCheck(),
      },
      {
        id: "toggle-coach",
        group: "Check",
        label: coachOpen ? "Hide Error Coach" : "Show Error Coach",
        run: () => setCoachOpen((v) => !v),
      },
      {
        id: "sync-pdf",
        group: "View",
        label: "Jump from cursor to PDF",
        shortcut: "Ctrl+J",
        disabled: !activeTab || !pdfBytes,
        run: () => void handleForwardSync(),
      },
      {
        id: "export-pdf",
        group: "Build",
        label: "Export PDF…",
        disabled: !pdfBytes,
        run: () => void handleExportPdf(),
      },
      {
        id: "export-source-zip",
        group: "Project",
        label: "Download source (.zip)…",
        disabled: !project,
        run: () => void handleExportSourceZip(),
      },
      {
        id: "import-asset",
        group: "Project",
        label: "Import file or image…",
        disabled: !project,
        run: () => void handleImportAsset(),
      },
      {
        id: "search-project",
        group: "Project",
        label: "Search across project…",
        disabled: !project,
        run: () => {
          setRailSection("files");
          setFilesTab("search");
          setLeftOpen(true);
        },
      },
      {
        id: "toggle-auto-compile",
        group: "Build",
        label: `Auto-compile: ${autoCompile ? "Turn off" : "Turn on"}`,
        run: () => setAutoCompile((v) => !v),
      },
      {
        id: "open-zip",
        group: "Project",
        label: "Import Overleaf / LaTeX .zip…",
        run: () => void handleImportZipProject(),
      },
      {
        id: "export-bundle",
        group: "Check",
        label: "Export Submission Bundle (.zip)…",
        disabled: !project,
        run: () => void handleExportSubmissionBundle(),
      },
      {
        id: "toggle-only-cached",
        group: "Build",
        label: `Offline cache-only mode (-C): ${onlyCached ? "Turn off" : "Turn on"}`,
        run: () => setOnlyCached((v) => !v),
      },
      {
        id: "inspect-cache",
        group: "Build",
        label: "Show Tectonic offline cache status",
        run: () => {
          void inspectTectonicCache().then((st) => {
            setCacheStatus(st);
            const mb = (st.totalBytes / (1024 * 1024)).toFixed(1);
            setNotice(
              st.exists
                ? `Tectonic cache: ${st.fileCount} files (${mb} MB) at ${st.path}`
                : "Tectonic offline cache has not been created yet.",
            );
          });
        },
      },
      {
        id: "toggle-spellcheck",
        group: "Editor",
        label: `LaTeX Spellcheck: ${spellcheckEnabled ? "Turn off" : "Turn on"}`,
        run: () => setSpellcheckEnabled((v) => !v),
      },
      {
        id: "quick-open",
        group: "Project",
        label: "Quick open file…",
        shortcut: "Ctrl+P",
        disabled: !project,
        run: () => setQuickOpen(true),
      },
      {
        id: "open-settings",
        group: "Editor",
        label: "Preferences / Settings…",
        run: () => setSettingsOpen(true),
      },
      {
        id: "toggle-zen",
        group: "View",
        label: zenMode ? "Exit Zen focus mode" : "Enter Zen focus mode",
        shortcut: "Ctrl+Shift+Z",
        run: () => setZenMode((v) => !v),
      },
      {
        id: "toggle-split",
        group: "Editor",
        label: splitPath ? "Close split editor" : "Split editor side-by-side",
        disabled: !splitPath && workspace.tabs.length < 2,
        run: () => {
          if (splitPath) {
            setSplitPath(null);
          } else {
            const other = workspace.tabs.find((t) => t.path !== workspace.activePath);
            if (other) setSplitPath(other.path);
          }
        },
      },
      {
        id: "toggle-draft-mode",
        group: "Build",
        label: `Fast draft mode (-r 0): ${draftMode ? "Turn off" : "Turn on"}`,
        run: () => setDraftMode((v) => !v),
      },
      {
        id: "toggle-wrap",
        group: "Editor",
        label: `Word wrap: ${wordWrap ? "Turn off" : "Turn on"}`,
        shortcut: "Alt+Z",
        run: handleToggleWordWrap,
      },
      {
        id: "toggle-sidebar",
        group: "View",
        label: leftOpen ? "Collapse left sidebar" : "Expand left sidebar",
        run: () => setLeftOpen((v) => !v),
      },
      {
        id: "toggle-pdf",
        group: "View",
        label: rightOpen ? "Collapse PDF pane" : "Expand PDF pane",
        run: () => {
          setPdfFullscreen(false);
          setRightOpen((v) => !v);
        },
      },
      {
        id: "toggle-fullscreen",
        group: "View",
        label: pdfFullscreen ? "Exit PDF reader mode" : "Enter PDF reader mode",
        shortcut: "F11",
        run: () => {
          setRightOpen(true);
          setPdfFullscreen((v) => !v);
        },
      },
      {
        id: "pdf-search",
        group: "PDF",
        label: "Search inside PDF",
        disabled: !pdfBytes,
        run: () => {
          setRightOpen(true);
          setPdfSearchOpen(true);
        },
      },
      {
        id: "pdf-fit",
        group: "PDF",
        label: "Zoom PDF to fit width",
        shortcut: "Ctrl+0",
        disabled: !pdfBytes,
        run: handleFitWidth,
      },
      {
        id: "pdf-zoom-in",
        group: "PDF",
        label: "Zoom PDF in",
        shortcut: "Ctrl+=",
        disabled: !pdfBytes,
        run: handleZoomIn,
      },
      {
        id: "pdf-zoom-out",
        group: "PDF",
        label: "Zoom PDF out",
        shortcut: "Ctrl+-",
        disabled: !pdfBytes,
        run: handleZoomOut,
      },
      {
        id: "pdf-rotate",
        group: "PDF",
        label: "Rotate PDF 90°",
        disabled: !pdfBytes,
        run: () => setRotation((r) => rotateQuarterTurn(r)),
      },
      {
        id: "panel-files",
        group: "View",
        label: "Open Files panel",
        run: () => {
          setRailSection("files");
          setLeftOpen(true);
        },
      },
      {
        id: "panel-check",
        group: "View",
        label: "Open Submission Check panel",
        run: () => {
          setRailSection("check");
          setLeftOpen(true);
        },
      },
      {
        id: "panel-refs",
        group: "Refs",
        label: "Open Reference Desk",
        run: () => {
          setRailSection("refs");
          setLeftOpen(true);
          void refreshRefAudit();
        },
      },
      {
        id: "panel-history",
        group: "History",
        label: "Open Build Timeline",
        run: () => {
          setRailSection("history");
          setLeftOpen(true);
          void refreshSnapshots();
        },
      },
      {
        id: "builder-table",
        group: "Insert",
        label: "Table Builder (paste spreadsheet)…",
        run: () => {
          setBuilderTab("table");
          setBuilderOpen(true);
        },
      },
      {
        id: "builder-equation",
        group: "Insert",
        label: "Equation Builder…",
        run: () => {
          setBuilderTab("equation");
          setBuilderOpen(true);
        },
      },
      {
        id: "builder-templates",
        group: "Project",
        label: "New project from template…",
        run: () => {
          setBuilderTab("templates");
          setBuilderOpen(true);
        },
      },
      {
        id: "toggle-theme",
        group: "View",
        label: theme === "light" ? "Switch to dark theme" : "Switch to light theme",
        run: () => setTheme((t) => (t === "light" ? "dark" : "light")),
      },
    ],
    [
      project,
      entryPath,
      engineAvailable,
      isCompiling,
      coachOpen,
      activeTab,
      pdfBytes,
      wordWrap,
      leftOpen,
      rightOpen,
      pdfFullscreen,
      theme,
      handleOpenFolder,
      handleSaveAndCompile,
      handleCancelCompile,
      handleRefreshProject,
      handleRunSubmissionCheck,
      handleForwardSync,
      handleExportPdf,
      handleToggleWordWrap,
      handleFitWidth,
      handleZoomIn,
      handleZoomOut,
      refreshRefAudit,
      refreshSnapshots,
      handleExportSourceZip,
      handleImportAsset,
      autoCompile,
      draftMode,
    ],
  );

  const checkHasFail = (checkReport?.failCount ?? 0) > 0;
  const checkAllPass =
    checkReport !== null &&
    checkReport.failCount === 0 &&
    checkReport.warnCount === 0;
  const refsHasIssues =
    refAudit !== null &&
    (refAudit.duplicates.length > 0 || refAudit.missingKeys.length > 0);

  return (
    <div className="shell">
      <div className="glass-backdrop" aria-hidden="true">
        <span className="glass-orb is-blue" />
        <span className="glass-orb is-cyan" />
        <span className="glass-orb is-accent" />
      </div>
      <header className="top-bar" data-tauri-drag-region aria-label="Workspace toolbar">
        <div className="top-bar-left" data-tauri-drag-region>
          <div className="brand-lockup">
            <IconBrandMark size={24} />
            <span className="wordmark">Setlo</span>
          </div>
          <div className="crumb-pill">
            <span className="breadcrumb-project">
              {project ? project.name : "Workspace"}
            </span>
            {activeTab && (
              <>
                <span className="breadcrumb-dot" aria-hidden="true">/</span>
                <span className="breadcrumb-file">{activeTab.name}</span>
              </>
            )}
          </div>
          {compileStatusLabel && (
            <button
              type="button"
              className={`status-pill status-pill-btn${isCompiling ? " is-running" : lastOutcome?.ok ? " is-ok" : " is-fail"}`}
              onClick={() => setCoachOpen((v) => !v)}
              title="Toggle Error Coach"
            >
              <span className="pill-dot" aria-hidden="true" />
              {compileStatusLabel}
            </button>
          )}
        </div>

        <button
          type="button"
          className="cmd-trigger"
          onClick={() => setPaletteOpen(true)}
          title="Open Command Palette (Ctrl+Shift+P)"
        >
          <span className="cmd-trigger-label">Run a command…</span>
          <kbd className="cmd-trigger-kbd">Ctrl+Shift+P</kbd>
        </button>

        <div className="top-bar-right">
          {project && texFiles.length > 0 && (
            <label className="top-select-wrap" title="Main entry file to compile">
              <span className="sr-only">Entry file</span>
              <select
                className="top-select"
                value={entryPath ?? ""}
                onChange={(e) => handleSelectEntry(e.target.value)}
              >
                {texFiles.map((file) => (
                  <option key={file} value={file}>
                    {file}
                  </option>
                ))}
              </select>
            </label>
          )}

          {compilers && compilers.latexmkAvailable && (
            <label className="top-select-wrap" title="TeX compiler engine">
              <span className="sr-only">Compiler engine</span>
              <select
                className="top-select"
                value={engine}
                onChange={(e) => setEngine(e.target.value as CompilerEngine)}
              >
                <option value="tectonic" disabled={!compilers.tectonicAvailable}>
                  Tectonic
                </option>
                <option value="latexmk">latexmk</option>
              </select>
            </label>
          )}

          <button
            type="button"
            className="btn-secondary btn-compact"
            onClick={() => {
              setBuilderTab("table");
              setBuilderOpen(true);
            }}
            title="Table Builder, Equation Builder & Templates"
          >
            <IconTable />
            <span>Insert</span>
          </button>

          <div className="tool-capsule" role="group" aria-label="Workspace actions">
            <button
              type="button"
              className="capsule-btn"
              onClick={() => setSettingsOpen(true)}
              title="Preferences & Settings"
              aria-label="Open preferences"
            >
              <IconSliders />
            </button>
            <button
              type="button"
              className="capsule-btn"
              onClick={() => setTheme((t) => (t === "light" ? "dark" : "light"))}
              title={theme === "light" ? "Switch to dark theme" : "Switch to light theme"}
              aria-label="Toggle theme"
            >
              {theme === "light" ? <IconMoon /> : <IconSun />}
            </button>
            <button
              type="button"
              className="capsule-btn"
              onClick={() => void handleRefreshProject()}
              disabled={!project || isCompiling}
              title="Save, refresh files, and recompile"
              aria-label="Refresh and compile"
            >
              <IconRefresh />
            </button>
          </div>

          {isCompiling ? (
            <button
              type="button"
              className="btn-primary btn-cancel"
              onClick={() => void handleCancelCompile()}
              title="Stop active compile"
            >
              <IconStop />
              <span>Cancel</span>
            </button>
          ) : (
            <button
              type="button"
              className="btn-primary"
              onClick={() => void handleSaveAndCompile()}
              disabled={!project || !entryPath || !engineAvailable}
              title={
                engineAvailable
                  ? `Save and compile ${
                      chooseCompileTarget(
                        undefined,
                        activeTab,
                        entryPath,
                        texFiles,
                      ) ?? ""
                    } (Ctrl+S)`
                  : "Compiler binary not found"
              }
            >
              <IconPlay />
              <span>Compile</span>
              <kbd className="btn-kbd" aria-hidden="true">Ctrl+S</kbd>
            </button>
          )}
          <TitlebarControls />
        </div>
      </header>

      <div className="workspace">
        <div
          className={`nav-cluster${leftOpen && !pdfFullscreen && !zenMode ? " is-expanded" : ""}`}
          style={zenMode ? { display: "none" } : undefined}
        >
          <nav className="rail" aria-label="Workspace sections">
            <button
              type="button"
              className={`rail-btn${railSection === "files" && leftOpen ? " is-active" : ""}`}
              aria-label="Files"
              title="Files"
              onClick={() => {
                if (railSection === "files" && leftOpen) {
                  setLeftOpen(false);
                } else {
                  setRailSection("files");
                  setLeftOpen(true);
                }
              }}
            >
              <IconFiles />
              <span className="rail-label">Files</span>
            </button>
            <button
              type="button"
              className={`rail-btn${railSection === "check" && leftOpen ? " is-active" : ""}`}
              aria-label="Submission Check"
              title="Submission Check"
              onClick={() => {
                if (railSection === "check" && leftOpen) {
                  setLeftOpen(false);
                } else {
                  setRailSection("check");
                  setLeftOpen(true);
                }
              }}
            >
              <IconCheck />
              <span className="rail-label">Check</span>
              {checkHasFail && <span className="rail-dot is-fail" aria-hidden="true" />}
              {!checkHasFail && checkAllPass && (
                <span className="rail-dot is-ok" aria-hidden="true" />
              )}
            </button>
            <button
              type="button"
              className={`rail-btn${railSection === "refs" && leftOpen ? " is-active" : ""}`}
              aria-label="References"
              title="Reference Desk"
              onClick={() => {
                if (railSection === "refs" && leftOpen) {
                  setLeftOpen(false);
                } else {
                  setRailSection("refs");
                  setLeftOpen(true);
                  void refreshRefAudit();
                }
              }}
            >
              <IconRefs />
              <span className="rail-label">Refs</span>
              {refsHasIssues && <span className="rail-dot is-fail" aria-hidden="true" />}
            </button>
            <button
              type="button"
              className={`rail-btn${railSection === "history" && leftOpen ? " is-active" : ""}`}
              aria-label="History"
              title="Build Timeline"
              onClick={() => {
                if (railSection === "history" && leftOpen) {
                  setLeftOpen(false);
                } else {
                  setRailSection("history");
                  setLeftOpen(true);
                  void refreshSnapshots();
                }
              }}
            >
              <IconHistory />
              <span className="rail-label">History</span>
            </button>
            <div className="rail-spacer" />
            <button
              type="button"
              className="rail-btn rail-btn-compact"
              aria-label={leftOpen ? "Collapse sidebar" : "Expand sidebar"}
              title={leftOpen ? "Collapse sidebar" : "Expand sidebar"}
              onClick={() => setLeftOpen((v) => !v)}
            >
              <IconPanelLeft />
            </button>
            <button
              type="button"
              className="rail-btn rail-btn-compact"
              aria-label={rightOpen ? "Collapse PDF pane" : "Expand PDF pane"}
              title={rightOpen ? "Collapse PDF pane" : "Expand PDF pane"}
              onClick={() => {
                setPdfFullscreen(false);
                setRightOpen((v) => !v);
              }}
            >
              <IconPanelRight />
            </button>
          </nav>

          {leftOpen && !pdfFullscreen && (
            <aside
              className="sidebar"
              style={{ width: `${leftWidth}px` }}
              aria-label="Project panel"
            >
              <div className="panel-header">
                <span className="panel-title">
                  {railSection === "files"
                    ? project?.name ?? "Files"
                    : railSection === "check"
                      ? "Check"
                      : railSection === "refs"
                        ? "References"
                        : "History"}
                </span>
                {railSection === "files" && (
                  <div className="panel-actions">
                    {project && (
                      <>
                        <button
                          type="button"
                          className="icon-btn"
                          onClick={() => {
                            setFilesTab("tree");
                            setNewEntryKind("file");
                            setNewFileOpen((v) => (newEntryKind === "file" ? !v : true));
                          }}
                          title="New file"
                          aria-label="New file"
                        >
                          <IconFilePlus />
                        </button>
                        <button
                          type="button"
                          className="icon-btn"
                          onClick={() => {
                            setFilesTab("tree");
                            setNewEntryKind("folder");
                            setNewFileOpen((v) => (newEntryKind === "folder" ? !v : true));
                          }}
                          title="New folder"
                          aria-label="New folder"
                        >
                          <IconFolderPlus />
                        </button>
                        <button
                          type="button"
                          className="icon-btn"
                          onClick={() => void handleImportAsset()}
                          title="Import image or file"
                          aria-label="Import file"
                        >
                          <IconUpload />
                        </button>
                        <button
                          type="button"
                          className="icon-btn"
                          onClick={() => void handleExportSourceZip()}
                          title="Export project source (.zip)"
                          aria-label="Export source zip"
                        >
                          <IconArchive />
                        </button>
                      </>
                    )}
                    <button
                      type="button"
                      className="icon-btn"
                      onClick={() => void handleOpenFolder()}
                      title="Open folder"
                      aria-label="Open folder"
                    >
                      <IconFolderOpen />
                    </button>
                    {project && (
                      <button
                        type="button"
                        className="icon-btn"
                        onClick={() => void handleRefreshTree()}
                        title="Refresh files"
                        aria-label="Refresh files"
                      >
                        <IconRefresh />
                      </button>
                    )}
                  </div>
                )}
              </div>

              <div className="panel-body">
                {railSection === "files" ? (
                  project ? (
                    <div className="files-stack">
                      <div className="files-mode-tabs" role="tablist" aria-label="Files view">
                        <button
                          type="button"
                          role="tab"
                          aria-selected={filesTab === "tree"}
                          className={`files-mode-btn${filesTab === "tree" ? " is-active" : ""}`}
                          onClick={() => setFilesTab("tree")}
                        >
                          Files
                        </button>
                        <button
                          type="button"
                          role="tab"
                          aria-selected={filesTab === "search"}
                          className={`files-mode-btn${filesTab === "search" ? " is-active" : ""}`}
                          onClick={() => setFilesTab("search")}
                        >
                          Search
                        </button>
                      </div>

                      {filesTab === "search" ? (
                        <ProjectSearchPanel
                          query={projectSearch.searchQuery}
                          replaceText={projectSearch.replaceText}
                          caseSensitive={projectSearch.searchCaseSensitive}
                          matches={projectSearch.searchMatches}
                          isSearching={projectSearch.isSearching}
                          hasSearched={projectSearch.hasSearched}
                          onQueryChange={projectSearch.setSearchQuery}
                          onReplaceTextChange={projectSearch.setReplaceText}
                          onToggleCaseSensitive={() =>
                            projectSearch.setSearchCaseSensitive((v) => !v)
                          }
                          onRunSearch={() => void projectSearch.runSearch()}
                          onReplaceAll={() => void projectSearch.runReplaceAll()}
                          onOpenMatch={(path, line) => {
                            void (async () => {
                              await handleOpenFile(path);
                              jumpNonceRef.current += 1;
                              setJumpTarget({ line, nonce: jumpNonceRef.current });
                            })();
                          }}
                        />
                      ) : (
                        <>
                          {newFileOpen && (
                            <form
                              className="new-file-bar"
                              onSubmit={(e) => {
                                e.preventDefault();
                                void handleCreateNewFile(newFileName);
                              }}
                            >
                              <input
                                type="text"
                                className="new-file-input"
                                placeholder={
                                  newEntryKind === "folder"
                                    ? "figures"
                                    : "chapters/intro.tex"
                                }
                                value={newFileName}
                                autoFocus
                                onChange={(e) => setNewFileName(e.target.value)}
                                onKeyDown={(e) => {
                                  if (e.key === "Escape") {
                                    setNewFileOpen(false);
                                    setNewFileName("");
                                  }
                                }}
                              />
                              <button type="submit" className="btn-inline btn-inline-accent">
                                Add
                              </button>
                            </form>
                          )}
                          <div className="files-tree-wrap">
                            <FileTree
                              entries={project.entries}
                              activePath={activeImage?.path ?? workspace.activePath}
                              onOpenFile={(rel) => void handleOpenFile(rel, true)}
                              onRenameFile={(oldRel, newRel) =>
                                void handleRenameFile(oldRel, newRel)
                              }
                              onDeleteFile={(rel) => void handleDeleteFile(rel)}
                              onDeleteFolder={(rel) => void handleDeleteFolder(rel)}
                            />
                          </div>
                          {outlineHeadings.length > 0 && (
                            <section className="outline-section" aria-label="Document outline">
                              <div className="outline-header">Outline</div>
                              <ul className="outline-list">
                                {outlineHeadings.map((h, i) => (
                                  <li key={`${h.line}-${i}`}>
                                    <button
                                      type="button"
                                      className="outline-item"
                                      style={{ paddingLeft: `${12 + Math.max(0, h.level - 1) * 11}px` }}
                                      onClick={() => {
                                        jumpNonceRef.current += 1;
                                        setJumpTarget({ line: h.line, nonce: jumpNonceRef.current });
                                      }}
                                      title={`${h.kind} (line ${h.line})`}
                                    >
                                      <span className="outline-title">{h.title}</span>
                                      <span className="outline-line status-nums">{h.line}</span>
                                    </button>
                                  </li>
                                ))}
                              </ul>
                            </section>
                          )}
                        </>
                      )}
                    </div>
                  ) : (
                    <div className="panel-empty-block">
                      <p className="panel-empty">
                        Open a folder containing your LaTeX source files.
                      </p>
                      <button
                        type="button"
                        className="btn-primary"
                        onClick={() => void handleOpenFolder()}
                      >
                        Open Folder
                      </button>
                    </div>
                  )
                ) : railSection === "check" ? (
                  <SubmissionCheck
                    hasProject={project !== null}
                    profiles={checkProfiles}
                    selectedProfileId={selectedProfileId}
                    profile={selectedProfile}
                    report={checkReport}
                    isRunning={checkRunning}
                    onSelectProfile={setSelectedProfileId}
                    onUpdateProfile={(updated) => {
                      setCheckProfiles((prev) =>
                        prev.map((p) => (p.id === updated.id ? updated : p)),
                      );
                      void saveCustomCheckProfile(updated).catch(() => {});
                    }}
                    onRunCheck={() => void handleRunSubmissionCheck()}
                    onExportBundle={() => void handleExportSubmissionBundle()}
                    onJumpToIssue={(file, line) => {
                      void (async () => {
                        await handleOpenFile(file);
                        if (line !== null) {
                          jumpNonceRef.current += 1;
                          setJumpTarget({ line, nonce: jumpNonceRef.current });
                        }
                      })();
                    }}
                  />
                ) : railSection === "refs" ? (
                  <ReferenceDesk
                    hasProject={project !== null}
                    audit={refAudit}
                    onRefresh={() => void refreshRefAudit()}
                    onSaved={() => {
                      void refreshRefAudit();
                      if (project) {
                        void listProjectTree().then((entries) => {
                          setProject((p) => (p ? { ...p, entries } : p));
                          void refreshCompletionIndex(entries);
                        });
                      }
                    }}
                    onInsertCite={(key) => handleInsertIntoEditor(`\\cite{${key}}`)}
                  />
                ) : (
                  <BuildTimeline
                    hasProject={project !== null}
                    snapshots={snapshots}
                    comparison={snapshotCmp}
                    onRefresh={() => void refreshSnapshots()}
                    onCompare={(olderId, newerId) => {
                      void compareSnapshots(olderId, newerId)
                        .then(setSnapshotCmp)
                        .catch((err) =>
                          setNotice(
                            `Compare failed: ${err instanceof Error ? err.message : String(err)}`,
                          ),
                        );
                    }}
                    onVisualDiff={(olderId, newerId) =>
                      setVisualDiffPair({ olderId, newerId })
                    }
                    onRestore={(snapshotId, label) =>
                      void handleRestoreSnapshot(snapshotId, label)
                    }
                  />
                )}
              </div>
            </aside>
          )}
        </div>

        {leftOpen && !pdfFullscreen && (
          <div
            className="splitter"
            role="separator"
            aria-orientation="vertical"
            aria-label="Resize sidebar"
            onPointerDown={(e) => startResize("left", e.clientX)}
          />
        )}

        {!pdfFullscreen && (
          <main className="editor-pane">
            <div className="tab-bar" role="tablist" aria-label="Open files">
              {workspace.tabs.map((tab) => {
                const isActive = tab.path === workspace.activePath;
                const isDirty = tab.content !== tab.savedContent;
                return (
                  <div
                    key={tab.path}
                    className={`tab${isActive ? " is-active" : ""}`}
                    role="tab"
                    aria-selected={isActive}
                  >
                    <button
                      type="button"
                      className="tab-select"
                      onClick={() => void handleOpenFile(tab.path, true)}
                      title={tab.path}
                    >
                      <span className="tab-name">{tab.name}</span>
                      {isDirty && (
                        <span className="tab-dirty" aria-label="Unsaved changes" />
                      )}
                    </button>
                    <button
                      type="button"
                      className="tab-close"
                      aria-label={`Close ${tab.name}`}
                      onClick={() => void handleCloseTab(tab.path)}
                    >
                      <IconClose />
                    </button>
                  </div>
                );
              })}
              <div className="tab-bar-spacer" />
              {activeTab && pdfBytes && (
                <button
                  type="button"
                  className="tab-action-btn"
                  onClick={() => void handleForwardSync()}
                  title="Jump from cursor line to PDF (Ctrl+J)"
                  aria-label="Jump to PDF"
                >
                  <IconJump />
                  <span>Sync PDF</span>
                </button>
              )}
            </div>

            {activeTab && !activeImage && (
              <FormatToolbar
                isLatex={/\.(tex|sty|cls)$/i.test(activeTab.path)}
                autoCompile={autoCompile}
                draftMode={draftMode}
                onlyCached={onlyCached}
                spellcheckEnabled={spellcheckEnabled}
                cacheLabel={
                  cacheStatus?.exists
                    ? `${(cacheStatus.totalBytes / (1024 * 1024)).toFixed(0)} MB cached`
                    : null
                }
                onFormat={handleFormatEditor}
                onInsertSymbol={handleInsertIntoEditor}
                onOpenBuilder={(tab) => {
                  setBuilderTab(tab);
                  setBuilderOpen(true);
                }}
                onToggleAutoCompile={() => setAutoCompile((v) => !v)}
                onToggleDraftMode={() => setDraftMode((v) => !v)}
                onToggleOnlyCached={() => setOnlyCached((v) => !v)}
                onToggleSpellcheck={() => setSpellcheckEnabled((v) => !v)}
              />
            )}

            {externalChangedPaths.length > 0 && (
              <div className="external-change-bar" role="status">
                <span>
                  External change detected in {externalChangedPaths.join(", ")}.
                </span>
                <div className="pdf-banner-actions">
                  <button
                    type="button"
                    className="btn-inline btn-inline-accent"
                    onClick={() => void reloadOpenTabsFromDisk()}
                  >
                    Reload
                  </button>
                  <button
                    type="button"
                    className="btn-inline"
                    onClick={() => setExternalChangedPaths([])}
                  >
                    Keep mine
                  </button>
                </div>
              </div>
            )}

            <div className="editor-stage">
              {activeImage ? (
                <ImageViewer
                  image={activeImage}
                  onInsertGraphics={(imgRel) => {
                    setActiveImage(null);
                    handleInsertIntoEditor(
                      `\n\\begin{figure}[htbp]\n  \\centering\n  \\includegraphics[width=0.8\\linewidth]{${imgRel}}\n  \\caption{Caption.}\n\\end{figure}\n`,
                    );
                  }}
                />
              ) : activeTab ? (
                <div className={`editor-split-wrap${splitPath ? " is-split" : ""}`}>
                  <div className="editor-split-pane">
                    <CodeEditor
                      filePath={activeTab.path}
                      value={activeTab.content}
                      wordWrap={wordWrap}
                      spellcheckEnabled={spellcheckEnabled}
                      editorPrefs={editorPrefs}
                      diagnostics={(lastOutcome?.diagnostics ?? []).filter(
                        (d) =>
                          d.file === activeTab.path ||
                          (!d.file && activeTab.path === entryPath),
                      )}
                      jumpTarget={jumpTarget}
                      insertRequest={insertRequest}
                      formatRequest={formatRequest}
                      getCompletionIndex={() => completionIndexRef.current}
                      getHoverIndex={() => hoverIndexRef.current}
                      onChange={handleEditorChange}
                      onSaveShortcut={() => void handleSaveAndCompile()}
                      onForwardSync={() => void handleForwardSync()}
                      onToggleWordWrap={handleToggleWordWrap}
                      onCursorChange={setCursor}
                      onDropAssetFile={(file) => void handleDropAssetFile(file)}
                    />
                  </div>
                  {splitPath && (() => {
                    const secondary = workspace.tabs.find((t) => t.path === splitPath);
                    if (!secondary) return null;
                    return (
                      <div className="editor-split-pane is-secondary">
                        <div className="split-pane-header">
                          <span>{secondary.name}</span>
                          <button
                            type="button"
                            className="icon-btn"
                            aria-label="Close split view"
                            onClick={() => setSplitPath(null)}
                          >
                            <IconClose size={11} />
                          </button>
                        </div>
                        <CodeEditor
                          filePath={secondary.path}
                          value={secondary.content}
                          wordWrap={wordWrap}
                          editorPrefs={editorPrefs}
                          getCompletionIndex={() => completionIndexRef.current}
                          getHoverIndex={() => hoverIndexRef.current}
                          onChange={(val) => {
                            const nextState = updateTabContent(workspaceRef.current, secondary.path, val);
                            workspaceRef.current = nextState;
                            setWorkspace(nextState);
                          }}
                          onSaveShortcut={() => void handleSaveAndCompile()}
                          onToggleWordWrap={handleToggleWordWrap}
                          onCursorChange={() => {}}
                        />
                      </div>
                    );
                  })()}
                </div>
              ) : (
                <section className="empty-desk" aria-label="Welcome">
                  <div className="empty-mark" aria-hidden="true">
                    <IconBrandMark size={48} />
                  </div>
                  <h1 className="empty-title">Typeset without the guesswork.</h1>
                  <p className="empty-copy">
                    {project
                      ? "Select a .tex file from the sidebar to edit, proof, and inspect."
                      : "A local-first LaTeX proofing studio that catches what gets papers rejected."}
                  </p>
                  {!project && (
                    <div className="empty-actions">
                      <button
                        type="button"
                        className="btn-primary btn-lg"
                        onClick={() => void handleOpenFolder()}
                      >
                        <IconFolderOpen size={15} />
                        <span>Open Folder</span>
                      </button>
                      <button
                        type="button"
                        className="btn-secondary btn-lg"
                        onClick={() => void handleImportZipProject()}
                      >
                        Open .zip
                      </button>
                      <button
                        type="button"
                        className="btn-secondary btn-lg"
                        onClick={() => {
                          setBuilderTab("templates");
                          setBuilderOpen(true);
                        }}
                      >
                        New from Template
                      </button>
                    </div>
                  )}
                  {!project && recentProjects.length > 0 && (
                    <div className="recent-projects">
                      <div className="recent-heading">Recent projects</div>
                      <div className="recent-list">
                        {recentProjects.slice(0, 5).map((rec) => (
                          <button
                            key={rec.path}
                            type="button"
                            className="recent-item"
                            onClick={() =>
                              void openProjectAtPath(rec.path).catch((err) =>
                                setNotice(
                                  `Could not reopen project: ${err instanceof Error ? err.message : String(err)}`,
                                ),
                              )
                            }
                          >
                            <span className="recent-name">{rec.name}</span>
                            <span className="recent-path">{rec.path}</span>
                          </button>
                        ))}
                      </div>
                    </div>
                  )}
                  <div className="shortcut-strip" aria-label="Keyboard shortcuts">
                    <span className="shortcut-chip">
                      <kbd className="kbd">Ctrl+S</kbd> Compile
                    </span>
                    <span className="shortcut-chip">
                      <kbd className="kbd">Ctrl+Shift+P</kbd> Commands
                    </span>
                    <span className="shortcut-chip">
                      <kbd className="kbd">Ctrl+J</kbd> Sync PDF
                    </span>
                  </div>
                </section>
              )}
            </div>
            {coachOpen && (
              <ErrorCoach
                cards={lastOutcome?.diagnostics ?? []}
                rawLog={lastOutcome?.log ?? ""}
                hasCompileError={Boolean(lastOutcome && !lastOutcome.ok && !lastOutcome.cancelled)}
                aiBusy={aiBusy}
                aiError={aiError}
                aiSummary={aiSummary}
                canRevertAi={lastAiUndo !== null}
                onAiFix={() => {
                  if (!lastOutcome) return;
                  const firstErr = lastOutcome.diagnostics.find((d) => d.severity === "error");
                  void handleRunAiFix(
                    firstErr?.file ?? lastOutcome.entryPath,
                    lastOutcome.log,
                    firstErr?.line ?? null,
                    lastOutcome.entryPath,
                    false,
                  );
                }}
                onRevertAi={() => void handleRevertAiFix()}
                onDismissAiError={() => setAiError(null)}
                onOpenAiSettings={() => setSettingsOpen(true)}
                onJumpToLine={(file, line) => void handleCoachJumpToLine(file, line)}
                onApplyFix={(card) => void handleApplyCoachFix(card)}
                onClose={() => setCoachOpen(false)}
              />
            )}
          </main>
        )}

        {rightOpen && !zenMode && (
          <>
            {!pdfFullscreen && (
              <div
                className="splitter"
                role="separator"
                aria-orientation="vertical"
                aria-label="Resize PDF panel"
                onPointerDown={(e) => startResize("right", e.clientX)}
              />
            )}
            <aside
              className={`pdf-pane${pdfFullscreen ? " is-fullscreen" : ""}`}
              style={pdfFullscreen ? undefined : { width: `${rightWidth}px` }}
            >
              <PdfPreview
                pdfBytes={pdfBytes}
                isCompiling={isCompiling}
                compileProgress={compileProgress}
                compileError={
                  lastOutcome && !lastOutcome.ok && !lastOutcome.cancelled
                    ? lastOutcome.error
                    : null
                }
                compileLog={lastOutcome?.log ?? ""}
                compilePasses={lastOutcome?.passes ?? []}
                compatNotes={lastOutcome?.compatNotes ?? []}
                scrollKey={project && compiledEntryPath ? `${project.path}:${compiledEntryPath}` : null}
                compiledEntryPath={compiledEntryPath}
                selectedEntryPath={entryPath}
                failedEntryPath={
                  lastOutcome && !lastOutcome.ok && !lastOutcome.cancelled
                    ? lastOutcome.entryPath
                    : null
                }
                zoom={zoom}
                zoomMode={zoomMode}
                rotation={rotation}
                layout={layout}
                fullscreen={pdfFullscreen}
                searchOpen={pdfSearchOpen}
                forwardHighlight={forwardHighlight}
                inlineEdit={inlineEdit}
                inlineEditError={inlineEditError}
                onZoomIn={handleZoomIn}
                onZoomOut={handleZoomOut}
                onFitWidth={handleFitWidth}
                onRotate={() => setRotation((r) => rotateQuarterTurn(r))}
                onToggleLayout={() =>
                  setLayout((m) =>
                    m === "continuous" ? "single" : m === "single" ? "spread" : "continuous",
                  )
                }
                onToggleFullscreen={() => setPdfFullscreen((v) => !v)}
                onToggleSearch={() => setPdfSearchOpen((v) => !v)}
                onExportPdf={() => void handleExportPdf()}
                onApplyUnicodeGuard={() => void handleApplyUnicodeGuard()}
                onAiFixError={() => {
                  if (!lastOutcome) return;
                  const firstErr = lastOutcome.diagnostics.find((d) => d.severity === "error");
                  void handleRunAiFix(
                    firstErr?.file ?? lastOutcome.entryPath,
                    lastOutcome.log,
                    firstErr?.line ?? null,
                    lastOutcome.entryPath,
                    false,
                  );
                }}
                aiBusy={aiBusy}
                onPdfPointClick={(p, x, y) => void handlePdfPointClick(p, x, y)}
                onPdfTextSelected={(p, x, y, text) =>
                  void handlePdfTextSelected(p, x, y, text)
                }
                onCommitInlineEdit={(text) => void handleCommitInlineEdit(text)}
                onCancelInlineEdit={() => {
                  setInlineEdit(null);
                  setInlineEditError(null);
                }}
                canExport={pdfBytes !== null}
              />
            </aside>
          </>
        )}
      </div>

      <footer className="status-bar" aria-label="Editor status">
        <div className="status-left">
          <span className="status-item status-strong">
            {project?.name ?? formatAppLabel("Setlo", "0.1.0")}
          </span>
          {activeTab && <span className="status-item">{activeTab.path}</span>}
          <span
            className={`status-item${activeTab?.saveStatus === "error" ? " is-error" : activeTab?.saveStatus === "unsaved" ? " is-dirty" : ""}`}
            title={activeTab?.saveError}
          >
            {saveLabel}
          </span>
        </div>
        <div className="status-right">
          {lastOutcome && (
            <button
              type="button"
              className={`status-btn${lastOutcome.diagnostics.some((d) => d.severity === "error") ? " is-error-btn" : ""}`}
              onClick={() => setCoachOpen((v) => !v)}
              title="Toggle Error Coach"
            >
              Coach: {lastOutcome.diagnostics.length}
            </button>
          )}
          <span className="status-item status-engine">
            {engine === "tectonic" ? "Tectonic 0.17" : "latexmk"}
            {draftMode ? " · Draft (-r 0)" : ""}
            {autoCompile ? " · Auto" : ""}
          </span>
          <button
            type="button"
            className="status-btn"
            onClick={handleToggleWordWrap}
            title="Toggle word wrap (Alt+Z)"
          >
            Wrap: {wordWrap ? "On" : "Off"}
          </button>
          {activeTab && (
            <span className="status-item status-nums">
              Ln {cursor.line}, Col {cursor.column}
            </span>
          )}
        </div>
      </footer>

      <CommandPalette
        open={paletteOpen}
        commands={paletteCommands}
        onClose={() => setPaletteOpen(false)}
      />

      <BuildersModal
        open={builderOpen}
        initialTab={builderTab}
        canInsert={activeTab !== null}
        onClose={() => setBuilderOpen(false)}
        onInsertSnippet={handleInsertIntoEditor}
        onCreateFromTemplate={(id, meta) => void handleCreateFromTemplate(id, meta)}
      />

      {visualDiffPair && (
        <PdfVisualDiff
          olderId={visualDiffPair.olderId}
          newerId={visualDiffPair.newerId}
          onClose={() => setVisualDiffPair(null)}
        />
      )}

      <QuickOpenModal
        open={quickOpen}
        entries={project?.entries ?? []}
        onClose={() => setQuickOpen(false)}
        onSelectFile={(rel) => void handleOpenFile(rel, true)}
      />

      <SettingsModal
        open={settingsOpen}
        prefs={editorPrefs}
        systemAccentHex={systemAccent.hex}
        aiConfig={aiConfig}
        onAiConfigChange={setAiConfig}
        onChange={setEditorPrefs}
        onClose={() => setSettingsOpen(false)}
      />

      <ToastStack
        toasts={toasts}
        onDismiss={(id) => setToasts((prev) => prev.filter((t) => t.id !== id))}
      />
    </div>
  );
}
