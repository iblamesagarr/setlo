import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { PDFDocumentProxy, PageViewport, RenderTask } from "pdfjs-dist";
import type * as PdfjsModule from "pdfjs-dist";
import {
  IconCheckSimple,
  IconChevronDown,
  IconChevronLeft,
  IconChevronRight,
  IconClose,
  IconDownload,
  IconFullscreen,
  IconFullscreenExit,
  IconLayoutContinuous,
  IconLayoutSingle,
  IconList,
  IconMinus,
  IconPlus,
  IconRotate,
  IconSearch,
} from "../project/Icons";
import { loadPdfjs } from "./pdfWorker";
import type { ForwardJumpResult } from "./synctexApi";
import type {
  CompilePass,
  PdfLayoutMode,
  PdfSearchMatch,
  PdfZoomMode,
} from "./types";
import {
  clampPage,
  computeFitScale,
  extractFirstLatexError,
  findMatchesInStrings,
  formatDuration,
  hasPdfTexUnicodeError,
  suggestedPdfName,
} from "./viewState";

interface PdfBookmarkItem {
  title: string;
  pageNumber: number | null;
}

interface HighlightRect {
  left: number;
  top: number;
  width: number;
  height: number;
  isCurrent: boolean;
}

interface TextSpanBox {
  str: string;
  left: number;
  top: number;
  width: number;
  height: number;
  fontSize: number;
}

interface PageTextEntry {
  str: string;
  transform: number[];
  width: number;
  height: number;
}

export interface InlineEditRequest {
  pageNumber: number;
  xPt: number;
  yPt: number;
  selectedText: string;
  file: string;
  line: number;
}

interface PdfPageCanvasProps {
  pdfjs: typeof PdfjsModule;
  doc: PDFDocumentProxy;
  pageNumber: number;
  scale: number;
  rotation: number;
  searchQuery: string;
  activeMatch: PdfSearchMatch | null;
  forwardHighlight: ForwardJumpResult | null;
  onPointClick: (pageNumber: number, xPt: number, yPt: number) => void;
  onTextSelected: (
    pageNumber: number,
    xPt: number,
    yPt: number,
    selectedText: string,
  ) => void;
}

function PdfPageCanvas({
  pdfjs,
  doc,
  pageNumber,
  scale,
  rotation,
  searchQuery,
  activeMatch,
  forwardHighlight,
  onPointClick,
  onTextSelected,
}: PdfPageCanvasProps) {
  const sheetRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const viewportObjRef = useRef<PageViewport | null>(null);

  const [size, setSize] = useState<{ width: number; height: number } | null>(null);
  const [highlights, setHighlights] = useState<HighlightRect[]>([]);
  const [textSpans, setTextSpans] = useState<TextSpanBox[]>([]);
  const [syncRect, setSyncRect] = useState<{
    left: number;
    top: number;
    width: number;
    height: number;
  } | null>(null);

  useEffect(() => {
    let cancelled = false;
    let renderTask: RenderTask | null = null;

    async function render() {
      const canvas = canvasRef.current;
      if (!canvas) return;
      const page = await doc.getPage(pageNumber);
      if (cancelled) return;

      const viewport = page.getViewport({ scale, rotation });
      viewportObjRef.current = viewport;
      const dpr = Math.min(window.devicePixelRatio || 1, 3);

      canvas.width = Math.max(1, Math.floor(viewport.width * dpr));
      canvas.height = Math.max(1, Math.floor(viewport.height * dpr));
      canvas.style.width = `${Math.floor(viewport.width)}px`;
      canvas.style.height = `${Math.floor(viewport.height)}px`;
      setSize({
        width: Math.floor(viewport.width),
        height: Math.floor(viewport.height),
      });

      const ctx = canvas.getContext("2d", { alpha: false });
      if (!ctx) return;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.fillStyle = "#ffffff";
      ctx.fillRect(0, 0, viewport.width, viewport.height);

      renderTask = page.render({
        canvas,
        canvasContext: ctx,
        viewport,
      });
      await renderTask.promise;

      if (cancelled) return;

      const content = await page.getTextContent();
      if (cancelled) return;

      const items = content.items as PageTextEntry[];
      const needle = searchQuery.trim().toLowerCase();
      const nextHighlights: HighlightRect[] = [];
      const nextSpans: TextSpanBox[] = [];

      for (let i = 0; i < items.length; i += 1) {
        const item = items[i];
        if (!item || typeof item.str !== "string" || item.str.length === 0) {
          continue;
        }
        const tx = pdfjs.Util.transform(viewport.transform, item.transform);
        const fontHeight =
          Math.hypot(tx[2], tx[3]) || Math.max(8, item.height * scale);
        const fullW = Math.max(2, item.width * scale);

        nextSpans.push({
          str: item.str,
          left: tx[4],
          top: tx[5] - fontHeight * 0.88,
          width: fullW,
          height: fontHeight * 1.12,
          fontSize: Math.max(6, fontHeight * 0.92),
        });

        if (needle) {
          const hay = item.str.toLowerCase();
          let offset = 0;
          while (offset <= hay.length - needle.length) {
            const idx = hay.indexOf(needle, offset);
            if (idx === -1) break;
            const fracStart = item.str.length > 0 ? idx / item.str.length : 0;
            const fracLen =
              item.str.length > 0 ? needle.length / item.str.length : 1;
            const isCurrent =
              activeMatch !== null &&
              activeMatch.pageNumber === pageNumber &&
              activeMatch.itemIndex === i &&
              activeMatch.start === idx;

            nextHighlights.push({
              left: tx[4] + fullW * fracStart,
              top: tx[5] - fontHeight,
              width: Math.max(4, fullW * fracLen),
              height: fontHeight * 1.15,
              isCurrent,
            });
            offset = idx + Math.max(1, needle.length);
          }
        }
      }

      setTextSpans(nextSpans);
      setHighlights(nextHighlights);
    }

    render().catch(() => {
      // Ignore cancelled render tasks during rapid zoom/recompile.
    });

    return () => {
      cancelled = true;
      renderTask?.cancel();
    };
  }, [pdfjs, doc, pageNumber, scale, rotation, searchQuery, activeMatch]);

  useEffect(() => {
    if (!forwardHighlight || forwardHighlight.page !== pageNumber) {
      setSyncRect(null);
      return;
    }
    const vp = viewportObjRef.current;
    if (!vp) return;
    // SyncTeX uses top-left PDF points; viewport transform maps top-left when rotation is 0.
    if (rotation === 0) {
      setSyncRect({
        left: Math.max(0, forwardHighlight.xPt * scale - 4),
        top: Math.max(0, forwardHighlight.yPt * scale - 2),
        width: Math.max(40, forwardHighlight.widthPt * scale + 8),
        height: Math.max(14, forwardHighlight.heightPt * scale + 4),
      });
    } else {
      setSyncRect({
        left: 0,
        top: Math.max(0, forwardHighlight.yPt * scale),
        width: vp.width,
        height: Math.max(16, forwardHighlight.heightPt * scale),
      });
    }
  }, [forwardHighlight, pageNumber, scale, rotation]);

  function toPdfPoint(clientX: number, clientY: number): [number, number] | null {
    const el = sheetRef.current;
    if (!el) return null;
    const rect = el.getBoundingClientRect();
    const localX = clientX - rect.left;
    const localY = clientY - rect.top;
    return [localX / scale, localY / scale];
  }

  function handleMouseUp(e: React.MouseEvent<HTMLDivElement>) {
    if (e.button !== 0) return;
    const pt = toPdfPoint(e.clientX, e.clientY);
    if (!pt) return;

    const sel = window.getSelection();
    const selectedText = sel ? sel.toString() : "";
    if (selectedText.trim().length > 0 && sel && !sel.isCollapsed) {
      onTextSelected(pageNumber, pt[0], pt[1], selectedText);
    } else {
      onPointClick(pageNumber, pt[0], pt[1]);
    }
  }

  return (
    <div
      ref={sheetRef}
      className="pdf-sheet"
      data-page-number={pageNumber}
      style={
        size
          ? { width: `${size.width}px`, height: `${size.height}px` }
          : undefined
      }
      onMouseUp={handleMouseUp}
    >
      <canvas ref={canvasRef} className="pdf-canvas" />
      <div className="pdf-text-layer" aria-label={`Selectable text for page ${pageNumber}`}>
        {textSpans.map((span, idx) => (
          <span
            key={idx}
            className="pdf-text-span"
            style={{
              left: `${span.left}px`,
              top: `${span.top}px`,
              width: `${span.width}px`,
              height: `${span.height}px`,
              fontSize: `${span.fontSize}px`,
            }}
          >
            {span.str}
          </span>
        ))}
      </div>
      {highlights.length > 0 && (
        <div className="pdf-highlights" aria-hidden="true">
          {highlights.map((rect, idx) => (
            <div
              key={`${pageNumber}-${idx}`}
              className={`pdf-highlight${rect.isCurrent ? " is-current" : ""}`}
              style={{
                left: `${rect.left}px`,
                top: `${rect.top}px`,
                width: `${rect.width}px`,
                height: `${rect.height}px`,
              }}
            />
          ))}
        </div>
      )}
      {syncRect && (
        <div
          className="pdf-sync-highlight"
          aria-hidden="true"
          style={{
            left: `${syncRect.left}px`,
            top: `${syncRect.top}px`,
            width: `${syncRect.width}px`,
            height: `${syncRect.height}px`,
          }}
        />
      )}
    </div>
  );
}

export interface PdfPreviewProps {
  pdfBytes: Uint8Array | null;
  isCompiling: boolean;
  compileProgress: string | null;
  compileError: string | null;
  compileLog: string;
  compilePasses?: CompilePass[];
  compatNotes?: string[];
  scrollKey?: string | null;
  compiledEntryPath?: string | null;
  selectedEntryPath?: string | null;
  failedEntryPath?: string | null;
  zoom: number;
  zoomMode: PdfZoomMode;
  rotation: number;
  layout: PdfLayoutMode;
  fullscreen: boolean;
  searchOpen: boolean;
  forwardHighlight: (ForwardJumpResult & { nonce: number }) | null;
  inlineEdit: InlineEditRequest | null;
  inlineEditError: string | null;
  onZoomIn: () => void;
  onZoomOut: () => void;
  onFitWidth: () => void;
  onRotate: () => void;
  onToggleLayout: () => void;
  onToggleFullscreen: () => void;
  onToggleSearch: () => void;
  onExportPdf: () => void;
  onApplyUnicodeGuard: () => void;
  onAiFixError?: () => void;
  aiBusy?: boolean;
  onPdfPointClick: (pageNumber: number, xPt: number, yPt: number) => void;
  onPdfTextSelected: (
    pageNumber: number,
    xPt: number,
    yPt: number,
    selectedText: string,
  ) => void;
  onCommitInlineEdit: (replacement: string) => void;
  onCancelInlineEdit: () => void;
  canExport: boolean;
}

export function PdfPreview({
  pdfBytes,
  isCompiling,
  compileProgress,
  compileError,
  compileLog,
  compilePasses = [],
  compatNotes = [],
  scrollKey = null,
  compiledEntryPath = null,
  selectedEntryPath = null,
  failedEntryPath = null,
  zoom,
  zoomMode,
  rotation,
  layout,
  fullscreen,
  searchOpen,
  forwardHighlight,
  inlineEdit,
  inlineEditError,
  onZoomIn,
  onZoomOut,
  onFitWidth,
  onRotate,
  onToggleLayout,
  onToggleFullscreen,
  onToggleSearch,
  onExportPdf,
  onApplyUnicodeGuard,
  onAiFixError,
  aiBusy = false,
  onPdfPointClick,
  onPdfTextSelected,
  onCommitInlineEdit,
  onCancelInlineEdit,
  canExport,
}: PdfPreviewProps) {
  const viewportRef = useRef<HTMLDivElement | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const inlineInputRef = useRef<HTMLInputElement | null>(null);

  const [pdfjsMod, setPdfjsMod] = useState<typeof PdfjsModule | null>(null);
  const [doc, setDoc] = useState<PDFDocumentProxy | null>(null);
  const [numPages, setNumPages] = useState(0);
  const [pageNumber, setPageNumber] = useState(1);
  const [basePageWidth, setBasePageWidth] = useState(612);
  const [containerWidth, setContainerWidth] = useState(460);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [showLog, setShowLog] = useState(false);

  const [searchQuery, setSearchQuery] = useState("");
  const [searchMatches, setSearchMatches] = useState<PdfSearchMatch[]>([]);
  const [matchCursor, setMatchCursor] = useState(0);
  const [pageTexts, setPageTexts] = useState<Map<number, string[]>>(() => new Map());
  const [bookmarks, setBookmarks] = useState<PdfBookmarkItem[]>([]);
  const [bookmarksOpen, setBookmarksOpen] = useState(false);
  const [pageDraft, setPageDraft] = useState("1");

  const [draftReplacement, setDraftReplacement] = useState("");

  useEffect(() => {
    setPageDraft(String(pageNumber));
  }, [pageNumber]);

  useEffect(() => {
    if (inlineEdit) {
      setDraftReplacement(inlineEdit.selectedText);
      window.requestAnimationFrame(() => {
        inlineInputRef.current?.focus();
        inlineInputRef.current?.select();
      });
    }
  }, [inlineEdit]);

  useEffect(() => {
    const el = viewportRef.current;
    if (!el) return;
    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        setContainerWidth(entry.contentRect.width);
      }
    });
    observer.observe(el);
    setContainerWidth(el.clientWidth || 460);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    if (!pdfBytes) {
      setDoc(null);
      setNumPages(0);
      setPageTexts(new Map());
      setLoadError(null);
      return;
    }

    let cancelled = false;
    let activeTask: { destroy: () => Promise<void> } | null = null;

    loadPdfjs()
      .then(async (pdfjs) => {
        if (cancelled) return;
        setPdfjsMod(pdfjs);

        const task = pdfjs.getDocument({ data: pdfBytes.slice() });
        activeTask = task;

        const pdf = await task.promise;
        if (cancelled) {
          await task.destroy();
          return;
        }
        setDoc(pdf);
        setNumPages(pdf.numPages);
        setPageNumber((prev) => clampPage(prev, pdf.numPages));
        setLoadError(null);

        const pageNumbers = Array.from({ length: pdf.numPages }, (_, i) => i + 1);
        const extracted = await Promise.all(
          pageNumbers.map(async (p) => {
            const pg = await pdf.getPage(p);
            const content = await pg.getTextContent();
            return [
              p,
              (content.items as PageTextEntry[]).map((item) =>
                typeof item?.str === "string" ? item.str : "",
              ),
            ] as const;
          }),
        );
        if (!cancelled) {
          setPageTexts(new Map(extracted));
        }

        // Load PDF outline/bookmarks when present.
        try {
          const rawOutline = await pdf.getOutline();
          if (rawOutline && rawOutline.length > 0) {
            const parsed: PdfBookmarkItem[] = [];
            for (const entry of rawOutline.slice(0, 60)) {
              let pageNum: number | null = null;
              if (Array.isArray(entry.dest)) {
                try {
                  const idx = await pdf.getPageIndex(entry.dest[0] as Parameters<typeof pdf.getPageIndex>[0]);
                  pageNum = idx + 1;
                } catch {
                  pageNum = null;
                }
              } else if (typeof entry.dest === "string") {
                try {
                  const dest = await pdf.getDestination(entry.dest);
                  if (Array.isArray(dest) && dest[0]) {
                    const idx = await pdf.getPageIndex(dest[0] as Parameters<typeof pdf.getPageIndex>[0]);
                    pageNum = idx + 1;
                  }
                } catch {
                  pageNum = null;
                }
              }
              parsed.push({ title: entry.title, pageNumber: pageNum });
            }
            if (!cancelled) setBookmarks(parsed);
          } else if (!cancelled) {
            setBookmarks([]);
          }
        } catch {
          if (!cancelled) setBookmarks([]);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setLoadError(err instanceof Error ? err.message : String(err));
        }
      });

    return () => {
      cancelled = true;
      if (activeTask) {
        void activeTask.destroy();
      }
    };
  }, [pdfBytes]);

  useEffect(() => {
    if (!doc) return;
    let cancelled = false;
    doc
      .getPage(1)
      .then((firstPage) => {
        if (cancelled) return;
        const vp = firstPage.getViewport({ scale: 1, rotation });
        setBasePageWidth(vp.width);
      })
      .catch(() => {
        // Ignore if document is being replaced.
      });
    return () => {
      cancelled = true;
    };
  }, [doc, rotation]);

  useEffect(() => {
    if (searchOpen) {
      window.requestAnimationFrame(() => searchInputRef.current?.focus());
    }
  }, [searchOpen]);

  useEffect(() => {
    if (!searchQuery.trim() || pageTexts.size === 0) {
      setSearchMatches([]);
      setMatchCursor(0);
      return;
    }
    const found: PdfSearchMatch[] = [];
    for (let p = 1; p <= numPages; p += 1) {
      const strings = pageTexts.get(p);
      if (!strings) continue;
      found.push(...findMatchesInStrings(p, strings, searchQuery));
    }
    setSearchMatches(found);
    setMatchCursor(0);
    if (found.length > 0) {
      setPageNumber(found[0].pageNumber);
    }
  }, [searchQuery, pageTexts, numPages]);

  const activeMatch =
    searchMatches.length > 0
      ? searchMatches[Math.min(matchCursor, searchMatches.length - 1)]
      : null;

  const effectiveScale = useMemo(() => {
    if (zoomMode === "fit") {
      return computeFitScale(containerWidth, basePageWidth, 40);
    }
    return zoom;
  }, [zoomMode, containerWidth, basePageWidth, zoom]);

  const jumpToPage = useCallback(
    (target: number) => {
      const next = clampPage(target, numPages);
      setPageNumber(next);
      if (layout === "continuous" && viewportRef.current) {
        const el = viewportRef.current.querySelector<HTMLElement>(
          `[data-page-number="${next}"]`,
        );
        el?.scrollIntoView({ behavior: "smooth", block: "start" });
      }
    },
    [layout, numPages],
  );

  useEffect(() => {
    if (!forwardHighlight || !viewportRef.current) return;
    setPageNumber(clampPage(forwardHighlight.page, numPages));
    window.requestAnimationFrame(() => {
      const el = viewportRef.current?.querySelector<HTMLElement>(
        `[data-page-number="${forwardHighlight.page}"]`,
      );
      if (el && viewportRef.current) {
        const targetTop =
          el.offsetTop + forwardHighlight.yPt * effectiveScale - 120;
        viewportRef.current.scrollTo({
          top: Math.max(0, targetTop),
          behavior: "smooth",
        });
      }
    });
  }, [forwardHighlight, numPages, effectiveScale]);

  function cycleMatch(delta: number) {
    if (searchMatches.length === 0) return;
    const nextIdx =
      (matchCursor + delta + searchMatches.length) % searchMatches.length;
    setMatchCursor(nextIdx);
    jumpToPage(searchMatches[nextIdx].pageNumber);
  }

  // Restore and persist scroll position per project.
  useEffect(() => {
    if (!doc || !scrollKey || !viewportRef.current) return;
    try {
      const saved = Number(window.localStorage.getItem(`setlo-pdf-scroll:${scrollKey}`));
      if (Number.isFinite(saved) && saved > 0) {
        viewportRef.current.scrollTop = saved;
      }
    } catch {
      // Ignore storage errors.
    }
  }, [doc, scrollKey]);

  const pagesToRender = useMemo(() => {
    if (!doc || numPages === 0) return [];
    if (layout === "single") {
      return [clampPage(pageNumber, numPages)];
    }
    if (layout === "spread") {
      const first = clampPage(pageNumber, numPages);
      const second = first + 1 <= numPages ? [first + 1] : [];
      return [first, ...second];
    }
    return Array.from({ length: numPages }, (_, i) => i + 1);
  }, [doc, numPages, layout, pageNumber]);

  const zoomLabel =
    zoomMode === "fit" ? "Fit" : `${Math.round(effectiveScale * 100)}%`;

  return (
    <section
      className={`pdf-shell${fullscreen ? " is-fullscreen" : ""}`}
      aria-label="PDF preview"
    >
      {isCompiling && (
        <div className="compile-progress" role="status" aria-live="polite">
          <div className="compile-progress-bar" />
        </div>
      )}

      {isCompiling && compileProgress && (
        <div className="compile-ticker" aria-live="polite">
          <span className="ticker-dot" aria-hidden="true" />
          <span>{compileProgress}</span>
        </div>
      )}

      {compileError && (
        <div className="pdf-banner is-error" role="alert">
          <div className="pdf-banner-text">
            {hasPdfTexUnicodeError(compileLog) ? (
              <>
                <strong>pdfTeX-only command detected:</strong>{" "}
                <code>glyphtounicode</code> / <code>\pdfgentounicode</code> is
                not needed in Tectonic (XeTeX outputs Unicode natively).
              </>
            ) : (
              <>
                <strong>Build failed{failedEntryPath ? ` (${failedEntryPath})` : ""}</strong>
                {doc
                  ? ` — showing last good ${compiledEntryPath ? suggestedPdfName(compiledEntryPath) : "proof"}.`
                  : "."}
                <span className="pdf-banner-detail">
                  {" "}
                  {extractFirstLatexError(compileLog) ?? compileError}
                </span>
              </>
            )}
          </div>
          <div className="pdf-banner-actions">
            {onAiFixError && (
              <button
                type="button"
                className="btn-inline btn-inline-accent"
                disabled={aiBusy}
                onClick={onAiFixError}
                title="Use Generative AI to fix this compile error"
              >
                {aiBusy ? "Fixing…" : "AI Fix"}
              </button>
            )}
            {hasPdfTexUnicodeError(compileLog) && (
              <button
                type="button"
                className="btn-inline btn-inline-accent"
                onClick={onApplyUnicodeGuard}
                title="Wraps those lines in \ifdefined\pdfgentounicode ... \fi so Overleaf and Tectonic both work"
              >
                Fix for Tectonic
              </button>
            )}
            {compileLog && (
              <button
                type="button"
                className="btn-inline"
                onClick={() => setShowLog((v) => !v)}
              >
                {showLog ? "Hide log" : "Show log"}
                <IconChevronDown size={11} />
              </button>
            )}
          </div>
        </div>
      )}

      {showLog && compileLog && (
        <pre className="raw-log-drawer" aria-label="Compiler log">
          {compileLog}
        </pre>
      )}

      {!isCompiling && compilePasses.length > 0 && (
        <div className="pass-timeline" aria-label="Compile pass breakdown">
          {compilePasses.slice(0, 6).map((p, idx) => (
            <span key={idx} className="pass-chip status-nums">
              {p.label} <strong>{formatDuration(p.durationMs)}</strong>
            </span>
          ))}
        </div>
      )}

      {loadError && (
        <div className="pdf-banner is-error" role="alert">
          Could not render PDF: {loadError}
        </div>
      )}

      {inlineEdit && (
        <div className="pdf-inline-popover" role="dialog" aria-label="Edit selected PDF text">
          <div className="inline-popover-meta">
            <span>
              Edit source · <strong>{inlineEdit.file}:{inlineEdit.line}</strong>
            </span>
            <button
              type="button"
              className="tool-btn"
              onClick={onCancelInlineEdit}
              aria-label="Cancel inline edit"
            >
              <IconClose />
            </button>
          </div>
          <form
            className="inline-popover-form"
            onSubmit={(e) => {
              e.preventDefault();
              onCommitInlineEdit(draftReplacement);
            }}
          >
            <input
              ref={inlineInputRef}
              type="text"
              className="pdf-search-input"
              value={draftReplacement}
              onChange={(e) => setDraftReplacement(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Escape") {
                  e.preventDefault();
                  onCancelInlineEdit();
                }
              }}
              aria-label="Replacement text"
            />
            <button
              type="submit"
              className="btn-primary btn-sm"
              title="Apply edit and recompile (Enter)"
            >
              <IconCheckSimple />
              <span>Apply</span>
            </button>
          </form>
          {inlineEditError && (
            <p className="inline-popover-error" role="alert">
              {inlineEditError}
            </p>
          )}
        </div>
      )}

      {searchOpen && (
        <div className="pdf-search-bar">
          <IconSearch size={13} />
          <input
            ref={searchInputRef}
            type="text"
            className="pdf-search-input"
            placeholder="Find in PDF…"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                cycleMatch(e.shiftKey ? -1 : 1);
              } else if (e.key === "Escape") {
                e.preventDefault();
                onToggleSearch();
              }
            }}
          />
          <span className="pdf-search-count status-nums">
            {searchQuery.trim()
              ? searchMatches.length > 0
                ? `${matchCursor + 1} / ${searchMatches.length}`
                : "0 matches"
              : ""}
          </span>
          <button
            type="button"
            className="tool-btn"
            onClick={() => cycleMatch(-1)}
            disabled={searchMatches.length === 0}
            aria-label="Previous match"
          >
            <IconChevronLeft />
          </button>
          <button
            type="button"
            className="tool-btn"
            onClick={() => cycleMatch(1)}
            disabled={searchMatches.length === 0}
            aria-label="Next match"
          >
            <IconChevronRight />
          </button>
          <button
            type="button"
            className="tool-btn"
            onClick={onToggleSearch}
            aria-label="Close PDF search"
          >
            <IconClose />
          </button>
        </div>
      )}

      <div className="pdf-stage">
        {bookmarksOpen && (
          <aside className="pdf-bookmarks-drawer" aria-label="PDF bookmarks">
            <div className="pdf-bookmarks-head">
              <strong>Outline</strong>
              <button
                type="button"
                className="icon-btn"
                aria-label="Close outline"
                onClick={() => setBookmarksOpen(false)}
              >
                <IconClose size={11} />
              </button>
            </div>
            {bookmarks.length === 0 ? (
              <p className="panel-empty">No PDF bookmarks found.</p>
            ) : (
              <ul className="pdf-bookmark-list">
                {bookmarks.map((bm, i) => (
                  <li key={`${bm.title}-${i}`}>
                    <button
                      type="button"
                      className="outline-item"
                      disabled={!bm.pageNumber}
                      onClick={() => bm.pageNumber && jumpToPage(bm.pageNumber)}
                    >
                      <span className="outline-title">{bm.title}</span>
                      {bm.pageNumber && (
                        <span className="outline-line status-nums">{bm.pageNumber}</span>
                      )}
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </aside>
        )}
        <div
          ref={viewportRef}
          className="pdf-viewport"
          onScroll={(e) => {
            if (!scrollKey) return;
            try {
              window.localStorage.setItem(
                `setlo-pdf-scroll:${scrollKey}`,
                String(Math.round(e.currentTarget.scrollTop)),
              );
            } catch {
              // Ignore storage errors.
            }
          }}
        >
          {doc && pdfjsMod ? (
            <div className={`pdf-pages${layout === "spread" ? " is-spread" : ""}`}>
              {pagesToRender.map((pg) => (
                <PdfPageCanvas
                  key={pg}
                  pdfjs={pdfjsMod}
                  doc={doc}
                  pageNumber={pg}
                  scale={effectiveScale}
                  rotation={rotation}
                  searchQuery={searchQuery}
                  activeMatch={activeMatch}
                  forwardHighlight={forwardHighlight}
                  onPointClick={onPdfPointClick}
                  onTextSelected={onPdfTextSelected}
                />
              ))}
            </div>
          ) : (
            <div className="pdf-empty-state">
              <div className="proof-sheet">
                <div className="proof-sheet-lines" aria-hidden="true">
                  <span className="proof-rule" />
                  <span className="proof-ghost-line is-wide" />
                  <span className="proof-ghost-line" />
                  <span className="proof-ghost-line is-short" />
                </div>
                <p className="proof-heading">Ready to typeset</p>
                <p className="proof-copy">
                  Press <kbd className="kbd">Ctrl+S</kbd> or click{" "}
                  <strong>Compile</strong> to generate a crisp proof sheet.
                </p>
              </div>
            </div>
          )}
        </div>

        {doc && compiledEntryPath && (
          <div className="pdf-top-badges">
            <div
              className="pdf-entry-badge"
              title={`Currently displaying compiled output of ${compiledEntryPath}`}
            >
              {suggestedPdfName(compiledEntryPath)}
            </div>
            {compatNotes.length > 0 && (
              <div
                className="pdf-compat-badge"
                title={`Non-destructive compatibility shims applied (your file was not modified):\n• ${compatNotes.join("\n• ")}`}
              >
                Compat mode · {compatNotes.length}
              </div>
            )}
          </div>
        )}

        {compileError && doc ? (
          <div className="pdf-stale-badge" aria-live="polite">
            {failedEntryPath
              ? `Failed: ${failedEntryPath} — showing ${compiledEntryPath ? suggestedPdfName(compiledEntryPath) : "last good proof"}`
              : "Out of date — last good proof"}
          </div>
        ) : (
          doc &&
          selectedEntryPath &&
          compiledEntryPath &&
          selectedEntryPath !== compiledEntryPath && (
            <div className="pdf-stale-badge is-pending" aria-live="polite">
              Press Ctrl+S to compile {selectedEntryPath}
            </div>
          )
        )}

        <div className="pdf-dock" role="toolbar" aria-label="PDF viewer controls">
          <div className="pdf-toolbar-group">
            <button
              type="button"
              className="tool-btn"
              onClick={() => jumpToPage(pageNumber - 1)}
              disabled={numPages === 0 || pageNumber <= 1}
              title="Previous page"
              aria-label="Previous page"
            >
              <IconChevronLeft />
            </button>
            <form
              className="pdf-page-jump-form"
              onSubmit={(e) => {
                e.preventDefault();
                const parsed = Number.parseInt(pageDraft, 10);
                if (Number.isFinite(parsed)) jumpToPage(parsed);
              }}
            >
              <input
                type="text"
                inputMode="numeric"
                className="pdf-page-input status-nums"
                value={pageDraft}
                disabled={numPages === 0}
                aria-label="Current page number"
                onChange={(e) => setPageDraft(e.target.value)}
                onBlur={() => setPageDraft(String(pageNumber))}
              />
              <span className="pdf-page-total status-nums">
                / {numPages > 0 ? numPages : "—"}
              </span>
            </form>
            <button
              type="button"
              className="tool-btn"
              onClick={() => jumpToPage(pageNumber + 1)}
              disabled={numPages === 0 || pageNumber >= numPages}
              title="Next page"
              aria-label="Next page"
            >
              <IconChevronRight />
            </button>
          </div>

          <span className="dock-divider" aria-hidden="true" />

          <div className="pdf-toolbar-group">
            <button
              type="button"
              className="tool-btn"
              onClick={onZoomOut}
              disabled={!doc}
              title="Zoom out (Ctrl+-)"
              aria-label="Zoom out"
            >
              <IconMinus />
            </button>
            <button
              type="button"
              className="tool-btn tool-btn-text status-nums"
              onClick={onFitWidth}
              disabled={!doc}
              title="Fit to width (Ctrl+0)"
            >
              {zoomLabel}
            </button>
            <button
              type="button"
              className="tool-btn"
              onClick={onZoomIn}
              disabled={!doc}
              title="Zoom in (Ctrl+=)"
              aria-label="Zoom in"
            >
              <IconPlus />
            </button>
          </div>

          <span className="dock-divider" aria-hidden="true" />

          <div className="pdf-toolbar-group">
            <button
              type="button"
              className={`tool-btn${bookmarksOpen ? " is-active" : ""}`}
              onClick={() => setBookmarksOpen((v) => !v)}
              disabled={!doc}
              title="Toggle PDF outline / bookmarks"
              aria-label="Toggle PDF outline"
            >
              <IconList />
            </button>
            <button
              type="button"
              className={`tool-btn${layout !== "continuous" ? " is-active" : ""}`}
              onClick={onToggleLayout}
              disabled={!doc}
              title={`Page layout: ${layout} (click to cycle continuous / single / two-page spread)`}
              aria-label="Toggle page layout"
            >
              {layout === "continuous" ? (
                <IconLayoutSingle />
              ) : (
                <IconLayoutContinuous />
              )}
            </button>
            <button
              type="button"
              className="tool-btn"
              onClick={onRotate}
              disabled={!doc}
              title="Rotate 90 degrees"
              aria-label="Rotate 90 degrees"
            >
              <IconRotate />
            </button>
            <button
              type="button"
              className={`tool-btn${searchOpen ? " is-active" : ""}`}
              onClick={onToggleSearch}
              disabled={!doc}
              title="Search in PDF"
              aria-label="Search in PDF"
            >
              <IconSearch />
            </button>
            <button
              type="button"
              className="tool-btn"
              onClick={onExportPdf}
              disabled={!canExport}
              title="Export PDF"
              aria-label="Export PDF"
            >
              <IconDownload />
            </button>
            <button
              type="button"
              className={`tool-btn${fullscreen ? " is-active" : ""}`}
              onClick={onToggleFullscreen}
              title={
                fullscreen
                  ? "Exit fullscreen (Esc / F11)"
                  : "Fullscreen preview (F11)"
              }
              aria-label="Toggle fullscreen PDF preview"
            >
              {fullscreen ? <IconFullscreenExit /> : <IconFullscreen />}
            </button>
          </div>
        </div>
      </div>
    </section>
  );
}
