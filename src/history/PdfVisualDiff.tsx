import { useEffect, useRef, useState } from "react";
import { loadPdfjs } from "../compile/pdfWorker";
import { IconChevronLeft, IconChevronRight, IconClose } from "../project/Icons";
import { readSnapshotPdf } from "./api";

interface PdfVisualDiffProps {
  olderId: string;
  newerId: string;
  onClose: () => void;
}

export function PdfVisualDiff({ olderId, newerId, onClose }: PdfVisualDiffProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [page, setPage] = useState(1);
  const [maxPages, setMaxPages] = useState(1);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [changedPct, setChangedPct] = useState<number | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setChangedPct(null);

    Promise.all([
      loadPdfjs(),
      readSnapshotPdf(olderId),
      readSnapshotPdf(newerId),
    ])
      .then(async ([pdfjs, oldBytes, newBytes]) => {
        if (cancelled) return;
        const oldTask = pdfjs.getDocument({ data: oldBytes.slice() });
        const newTask = pdfjs.getDocument({ data: newBytes.slice() });
        try {
          const [oldDoc, newDoc] = await Promise.all([
            oldTask.promise,
            newTask.promise,
          ]);
          if (cancelled) return;

          const total = Math.max(oldDoc.numPages, newDoc.numPages);
          setMaxPages(total);
          const safePage = Math.max(1, Math.min(page, total));
          if (safePage !== page) setPage(safePage);

          const scale = 1.25;
          const oldCanvas = document.createElement("canvas");
          const newCanvas = document.createElement("canvas");

          let ow = 0;
          let oh = 0;
          if (safePage <= oldDoc.numPages) {
            const p = await oldDoc.getPage(safePage);
            const vp = p.getViewport({ scale });
            ow = Math.floor(vp.width);
            oh = Math.floor(vp.height);
            oldCanvas.width = ow;
            oldCanvas.height = oh;
            const ctx = oldCanvas.getContext("2d")!;
            ctx.fillStyle = "#ffffff";
            ctx.fillRect(0, 0, ow, oh);
            await p.render({ canvas: oldCanvas, canvasContext: ctx, viewport: vp }).promise;
          }

          let nw = 0;
          let nh = 0;
          if (safePage <= newDoc.numPages) {
            const p = await newDoc.getPage(safePage);
            const vp = p.getViewport({ scale });
            nw = Math.floor(vp.width);
            nh = Math.floor(vp.height);
            newCanvas.width = nw;
            newCanvas.height = nh;
            const ctx = newCanvas.getContext("2d")!;
            ctx.fillStyle = "#ffffff";
            ctx.fillRect(0, 0, nw, nh);
            await p.render({ canvas: newCanvas, canvasContext: ctx, viewport: vp }).promise;
          }

          const width = Math.max(ow, nw, 1);
          const height = Math.max(oh, nh, 1);
          const outCanvas = canvasRef.current;
          if (!outCanvas || cancelled) return;
          outCanvas.width = width;
          outCanvas.height = height;
          const outCtx = outCanvas.getContext("2d")!;
          outCtx.fillStyle = "#ffffff";
          outCtx.fillRect(0, 0, width, height);

          const oldCtx = oldCanvas.getContext("2d");
          const newCtx = newCanvas.getContext("2d");
          const oldData = ow > 0 && oldCtx ? oldCtx.getImageData(0, 0, width, height).data : null;
          const newData = nw > 0 && newCtx ? newCtx.getImageData(0, 0, width, height).data : null;
          const imgOut = outCtx.createImageData(width, height);
          const dst = imgOut.data;

          let diffCount = 0;
          const totalPixels = width * height;
          for (let i = 0; i < totalPixels * 4; i += 4) {
            const or = oldData ? oldData[i] : 255;
            const og = oldData ? oldData[i + 1] : 255;
            const ob = oldData ? oldData[i + 2] : 255;
            const nr = newData ? newData[i] : 255;
            const ng = newData ? newData[i + 1] : 255;
            const nb = newData ? newData[i + 2] : 255;
            const delta = Math.abs(or - nr) + Math.abs(og - ng) + Math.abs(ob - nb);
            if (delta > 36) {
              diffCount += 1;
              // Highlight visual change in crisp crimson/blue tint
              dst[i] = 225;
              dst[i + 1] = 48;
              dst[i + 2] = 68;
              dst[i + 3] = 235;
            } else {
              // Faded newer page underneath for easy orientation
              dst[i] = Math.round(nr * 0.4 + 255 * 0.6);
              dst[i + 1] = Math.round(ng * 0.4 + 255 * 0.6);
              dst[i + 2] = Math.round(nb * 0.4 + 255 * 0.6);
              dst[i + 3] = 255;
            }
          }
          outCtx.putImageData(imgOut, 0, 0);
          setChangedPct((diffCount / Math.max(1, totalPixels)) * 100);
          setLoading(false);
        } finally {
          void oldTask.destroy();
          void newTask.destroy();
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : String(err));
          setLoading(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [olderId, newerId, page]);

  return (
    <div
      className="palette-backdrop"
      role="presentation"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="builder-dialog visual-diff-dialog" role="dialog" aria-modal="true" aria-label="Visual PDF diff">
        <header className="builder-header">
          <div className="visual-diff-head">
            <strong>Visual PDF Diff</strong>
            {changedPct !== null && (
              <span className={`coach-badge${changedPct > 0.01 ? " is-error" : ""}`}>
                {changedPct.toFixed(2)}% pixels changed
              </span>
            )}
          </div>
          <div className="visual-diff-nav">
            <button
              type="button"
              className="icon-btn"
              disabled={page <= 1}
              onClick={() => setPage((p) => Math.max(1, p - 1))}
              aria-label="Previous diff page"
            >
              <IconChevronLeft />
            </button>
            <span className="status-nums">
              {page} / {maxPages}
            </span>
            <button
              type="button"
              className="icon-btn"
              disabled={page >= maxPages}
              onClick={() => setPage((p) => Math.min(maxPages, p + 1))}
              aria-label="Next diff page"
            >
              <IconChevronRight />
            </button>
            <button
              type="button"
              className="icon-btn"
              onClick={onClose}
              aria-label="Close visual diff"
            >
              <IconClose />
            </button>
          </div>
        </header>
        <div className="visual-diff-body">
          {loading && <p className="panel-empty">Comparing rendered pages…</p>}
          {error && <p className="refs-error">{error}</p>}
          <canvas
            ref={canvasRef}
            className="visual-diff-canvas"
            style={{ display: loading || error ? "none" : "block" }}
          />
        </div>
      </div>
    </div>
  );
}
