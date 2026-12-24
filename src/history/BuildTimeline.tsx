import { useState } from "react";
import { IconDiff, IconRefresh, IconUndo } from "../project/Icons";
import type { SnapshotComparison, SnapshotSummary } from "./types";

interface BuildTimelineProps {
  hasProject: boolean;
  snapshots: SnapshotSummary[];
  comparison: SnapshotComparison | null;
  onRefresh: () => void;
  onCompare: (olderId: string, newerId: string) => void;
  onVisualDiff?: (olderId: string, newerId: string) => void;
  onRestore?: (snapshotId: string, label: string) => void;
}

function formatTime(secs: number): string {
  const d = new Date(secs * 1000);
  return d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

export function BuildTimeline({
  hasProject,
  snapshots,
  comparison,
  onRefresh,
  onCompare,
  onVisualDiff,
  onRestore,
}: BuildTimelineProps) {
  const [olderId, setOlderId] = useState<string>("");
  const [newerId, setNewerId] = useState<string>("");

  if (!hasProject) {
    return (
      <div className="panel-empty-block">
        <p className="panel-empty">
          Open a project folder to record compile snapshots and compare builds.
        </p>
      </div>
    );
  }

  const effectiveNewer = newerId || snapshots[0]?.id || "";
  const effectiveOlder = olderId || snapshots[1]?.id || snapshots[0]?.id || "";

  return (
    <div className="history-panel">
      <div className="refs-audit-bar">
        <span className="status-nums">{snapshots.length} snapshot(s)</span>
        <button
          type="button"
          className="icon-btn"
          onClick={onRefresh}
          title="Refresh timeline"
          aria-label="Refresh timeline"
        >
          <IconRefresh />
        </button>
      </div>

      {snapshots.length >= 2 && (
        <div className="history-compare-box">
          <label className="check-field">
            <span>Older</span>
            <select
              value={effectiveOlder}
              onChange={(e) => setOlderId(e.target.value)}
            >
              {snapshots.map((s) => (
                <option key={s.id} value={s.id}>
                  {formatTime(s.timestampSecs)} ({s.pageCount}p)
                </option>
              ))}
            </select>
          </label>
          <label className="check-field">
            <span>Newer</span>
            <select
              value={effectiveNewer}
              onChange={(e) => setNewerId(e.target.value)}
            >
              {snapshots.map((s) => (
                <option key={s.id} value={s.id}>
                  {formatTime(s.timestampSecs)} ({s.pageCount}p)
                </option>
              ))}
            </select>
          </label>
          <button
            type="button"
            className="btn-primary check-run-btn"
            onClick={() => onCompare(effectiveOlder, effectiveNewer)}
            disabled={!effectiveOlder || !effectiveNewer}
          >
            Compare snapshots
          </button>
          {onVisualDiff && (
            <button
              type="button"
              className="btn-secondary check-run-btn"
              onClick={() => onVisualDiff(effectiveOlder, effectiveNewer)}
              disabled={
                !effectiveOlder ||
                !effectiveNewer ||
                !snapshots.find((s) => s.id === effectiveOlder)?.hasPdf ||
                !snapshots.find((s) => s.id === effectiveNewer)?.hasPdf
              }
              title="Highlight page-by-page pixel changes between both snapshot PDFs"
            >
              <IconDiff />
              <span>Visual PDF diff</span>
            </button>
          )}
        </div>
      )}

      {comparison && (
        <div className="history-diff">
          <div className="history-delta-pill status-nums">
            {comparison.olderPages}p → {comparison.newerPages}p{" "}
            ({comparison.pageDelta >= 0 ? `+${comparison.pageDelta}` : comparison.pageDelta})
          </div>
          {comparison.files.length === 0 ? (
            <p className="panel-empty">No source text differences.</p>
          ) : (
            comparison.files.map((f) => (
              <div key={f.path} className="diff-file">
                <div className="diff-file-head">
                  <span>{f.path}</span>
                  <span className="status-nums">
                    +{f.addedCount} / -{f.removedCount}
                  </span>
                </div>
                <pre className="diff-lines">
                  {f.lines
                    .filter((l) => l.kind !== "context")
                    .slice(0, 80)
                    .map((l, idx) => (
                      <div key={idx} className={`diff-line is-${l.kind}`}>
                        {l.kind === "added" ? "+ " : "- "}
                        {l.text}
                      </div>
                    ))}
                </pre>
              </div>
            ))
          )}
        </div>
      )}

      <ul className="history-list">
        {snapshots.length === 0 ? (
          <li className="panel-empty">
            Every successful compile saves a snapshot automatically.
          </li>
        ) : (
          snapshots.map((s) => (
            <li key={s.id} className="history-item">
              <div className="history-item-top">
                <strong className="status-nums">{formatTime(s.timestampSecs)}</strong>
                <div className="history-item-badges">
                  <span className="coach-badge">{s.pageCount} pg</span>
                  {onRestore && (
                    <button
                      type="button"
                      className="btn-inline history-restore-btn"
                      title="Restore project source files to this snapshot"
                      onClick={() => onRestore(s.id, formatTime(s.timestampSecs))}
                    >
                      <IconUndo />
                      <span>Restore</span>
                    </button>
                  )}
                </div>
              </div>
              <span className="refs-item-meta">
                {s.entryPath} · {s.durationMs} ms · {s.fileCount} files
              </span>
            </li>
          ))
        )}
      </ul>
    </div>
  );
}
