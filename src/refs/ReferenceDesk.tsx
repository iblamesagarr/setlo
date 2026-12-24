import { useState } from "react";
import { IconRefresh } from "../project/Icons";
import {
  appendBibEntry,
  formatBibFile,
  lookupArxivBibtex,
  lookupDoiBibtex,
  lookupIsbnBibtex,
} from "./api";
import type { ReferenceAudit } from "./types";

type LookupMode = "doi" | "arxiv" | "isbn";

interface ReferenceDeskProps {
  hasProject: boolean;
  audit: ReferenceAudit | null;
  onRefresh: () => void;
  onSaved: (key: string) => void;
  onInsertCite: (key: string) => void;
}

export function ReferenceDesk({
  hasProject,
  audit,
  onRefresh,
  onSaved,
  onInsertCite,
}: ReferenceDeskProps) {
  const [doi, setDoi] = useState("");
  const [lookupMode, setLookupMode] = useState<LookupMode>("doi");
  const [fetching, setFetching] = useState(false);
  const [reviewDraft, setReviewDraft] = useState<string | null>(null);
  const [targetBib, setTargetBib] = useState("refs.bib");
  const [error, setError] = useState<string | null>(null);
  const [success, setSuccess] = useState<string | null>(null);

  if (!hasProject) {
    return (
      <div className="panel-empty-block">
        <p className="panel-empty">
          Open a project folder to look up DOIs and audit citations.
        </p>
      </div>
    );
  }

  async function handleLookup(e: React.FormEvent) {
    e.preventDefault();
    if (!doi.trim()) return;
    setError(null);
    setSuccess(null);
    setFetching(true);
    try {
      const bib =
        lookupMode === "arxiv"
          ? await lookupArxivBibtex(doi.trim())
          : lookupMode === "isbn"
            ? await lookupIsbnBibtex(doi.trim())
            : await lookupDoiBibtex(doi.trim());
      setReviewDraft(bib);
      if (audit && audit.bibFiles.length > 0) {
        setTargetBib(audit.bibFiles[0]);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setFetching(false);
    }
  }

  async function handleSaveEntry() {
    if (!reviewDraft) return;
    setError(null);
    try {
      const savedKey = await appendBibEntry(targetBib, reviewDraft);
      setReviewDraft(null);
      setDoi("");
      setSuccess(`Saved @${savedKey} to ${targetBib}.`);
      onSaved(savedKey);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleFormatBib() {
    const file = audit?.bibFiles[0] ?? targetBib;
    setError(null);
    setSuccess(null);
    try {
      await formatBibFile(file);
      setSuccess(`Formatted & normalized keys in ${file}.`);
      onRefresh();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  }

  return (
    <div className="refs-panel">
      <div className="files-mode-tabs refs-mode-tabs" role="tablist" aria-label="Reference lookup source">
        {(["doi", "arxiv", "isbn"] as LookupMode[]).map((mode) => (
          <button
            key={mode}
            type="button"
            role="tab"
            aria-selected={lookupMode === mode}
            className={`files-mode-btn${lookupMode === mode ? " is-active" : ""}`}
            onClick={() => setLookupMode(mode)}
          >
            {mode.toUpperCase()}
          </button>
        ))}
      </div>
      <form className="refs-doi-form" onSubmit={(e) => void handleLookup(e)}>
        <input
          type="text"
          className="new-file-input"
          placeholder={
            lookupMode === "arxiv"
              ? "arXiv ID (e.g. 2301.00001)"
              : lookupMode === "isbn"
                ? "ISBN-10 or ISBN-13"
                : "Paste DOI (e.g. 10.1145/...)"
          }
          value={doi}
          onChange={(e) => setDoi(e.target.value)}
          aria-label="Reference identifier to look up"
        />
        <button
          type="submit"
          className="btn-primary btn-sm"
          disabled={fetching || !doi.trim()}
        >
          {fetching ? "…" : "Fetch"}
        </button>
      </form>

      {error && <p className="refs-error" role="alert">{error}</p>}
      {success && <p className="refs-ok">{success}</p>}

      {reviewDraft !== null && (
        <div className="refs-review">
          <div className="refs-review-head">
            <span>Review before saving</span>
            <select
              className="check-select"
              value={targetBib}
              onChange={(e) => setTargetBib(e.target.value)}
              aria-label="Target .bib file"
            >
              {(audit?.bibFiles.length ? audit.bibFiles : ["refs.bib"]).map((f) => (
                <option key={f} value={f}>{f}</option>
              ))}
            </select>
          </div>
          <textarea
            className="refs-textarea"
            rows={8}
            value={reviewDraft}
            onChange={(e) => setReviewDraft(e.target.value)}
            aria-label="BibTeX entry draft"
          />
          <div className="refs-review-actions">
            <button
              type="button"
              className="btn-inline btn-inline-accent"
              onClick={() => void handleSaveEntry()}
            >
              Save entry
            </button>
            <button
              type="button"
              className="btn-inline"
              onClick={() => setReviewDraft(null)}
            >
              Discard
            </button>
          </div>
        </div>
      )}

      <div className="refs-audit-bar">
        <span className="status-nums">
          {audit ? `${audit.entries.length} entries` : "Not scanned"}
        </span>
        <div className="panel-actions">
          {audit && audit.bibFiles.length > 0 && (
            <button
              type="button"
              className="btn-inline"
              onClick={() => void handleFormatBib()}
              title="Clean indentation, field order, and normalize citation keys"
            >
              Format .bib
            </button>
          )}
          <button
            type="button"
            className="icon-btn"
            onClick={onRefresh}
            title="Rescan references"
            aria-label="Rescan references"
          >
            <IconRefresh />
          </button>
        </div>
      </div>

      {audit && (
        <div className="refs-sections">
          {audit.duplicates.length > 0 && (
            <div className="refs-alert is-fail">
              <strong>Duplicates ({audit.duplicates.length})</strong>
              {audit.duplicates.map((d, i) => (
                <div key={i} className="refs-alert-line">
                  {d.keys.join(", ")} — {d.reason}
                </div>
              ))}
            </div>
          )}

          {audit.missingKeys.length > 0 && (
            <div className="refs-alert is-fail">
              <strong>Missing citations ({audit.missingKeys.length})</strong>
              <div className="refs-alert-line">{audit.missingKeys.join(", ")}</div>
            </div>
          )}

          {audit.unusedKeys.length > 0 && (
            <div className="refs-alert is-warn">
              <strong>Unused entries ({audit.unusedKeys.length})</strong>
              <div className="refs-alert-line">{audit.unusedKeys.join(", ")}</div>
            </div>
          )}

          <ul className="refs-list">
            {audit.entries.map((e) => (
              <li key={`${e.file}-${e.key}`} className="refs-item">
                <div className="refs-item-top">
                  <span className="refs-key">{e.key}</span>
                  <button
                    type="button"
                    className="btn-inline"
                    onClick={() => onInsertCite(e.key)}
                    title={`Insert \\cite{${e.key}}`}
                  >
                    Cite
                  </button>
                </div>
                {e.title && <p className="refs-item-title">{e.title}</p>}
                <p className="refs-item-meta">
                  {e.author ? `${e.author} · ` : ""}
                  {e.year || e.entryType}
                </p>
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}
