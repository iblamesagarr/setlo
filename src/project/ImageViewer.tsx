import { useState } from "react";
import { IconImage, IconMinus, IconPlus } from "./Icons";
import type { ImagePreviewData } from "./types";

interface ImageViewerProps {
  image: ImagePreviewData;
  onInsertGraphics: (relPath: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function ImageViewer({ image, onInsertGraphics }: ImageViewerProps) {
  const [scale, setScale] = useState(1.0);
  const dataUrl = `data:${image.mimeType};base64,${image.dataBase64}`;
  // Estimate effective print DPI assuming standard 6.5 in text width (full) or 3.25 in (column).
  const fullWidthDpi = image.widthPx ? Math.round(image.widthPx / 6.5) : null;
  const colWidthDpi = image.widthPx ? Math.round(image.widthPx / 3.25) : null;
  const lowDpi = fullWidthDpi !== null && fullWidthDpi < 150;

  return (
    <div className="image-viewer">
      <div className="image-viewer-bar">
        <div className="image-meta-group">
          <IconImage size={14} />
          <strong className="image-name">{image.path}</strong>
          {image.widthPx && image.heightPx && (
            <span className="image-chip status-nums">
              {image.widthPx} × {image.heightPx} px
            </span>
          )}
          <span className="image-chip status-nums">
            {formatBytes(image.fileBytes)}
          </span>
          {fullWidthDpi !== null && (
            <span
              className={`image-chip status-nums${lowDpi ? " is-warn" : " is-ok"}`}
              title={`~${fullWidthDpi} DPI full-width (6.5 in) / ~${colWidthDpi} DPI column-width (3.25 in)`}
            >
              ~{fullWidthDpi} DPI {lowDpi ? "(low for print)" : "(print-ready)"}
            </span>
          )}
        </div>
        <div className="image-viewer-actions">
          <button
            type="button"
            className="icon-btn"
            aria-label="Zoom out image"
            onClick={() => setScale((s) => Math.max(0.25, Math.round((s - 0.25) * 100) / 100))}
          >
            <IconMinus />
          </button>
          <span className="image-scale status-nums">{Math.round(scale * 100)}%</span>
          <button
            type="button"
            className="icon-btn"
            aria-label="Zoom in image"
            onClick={() => setScale((s) => Math.min(4, Math.round((s + 0.25) * 100) / 100))}
          >
            <IconPlus />
          </button>
          <button
            type="button"
            className="btn-inline btn-inline-accent"
            onClick={() => onInsertGraphics(image.path)}
            title="Insert \\includegraphics snippet into active .tex file"
          >
            Insert in .tex
          </button>
        </div>
      </div>

      <div className="image-stage">
        <div className="image-frame">
          <img
            src={dataUrl}
            alt={image.path}
            style={{ transform: `scale(${scale})` }}
            className="image-preview-img"
          />
        </div>
      </div>
    </div>
  );
}
