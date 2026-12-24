import { useState } from "react";
import { IconPackage, IconSliders } from "../project/Icons";
import type { CheckProfile, CheckReport, PaperSizeTarget } from "./types";

interface SubmissionCheckProps {
  hasProject: boolean;
  profiles: CheckProfile[];
  selectedProfileId: string;
  profile: CheckProfile | null;
  report: CheckReport | null;
  isRunning: boolean;
  onSelectProfile: (id: string) => void;
  onUpdateProfile: (next: CheckProfile) => void;
  onRunCheck: () => void;
  onExportBundle?: () => void;
  onJumpToIssue: (file: string, line: number | null) => void;
}

export function SubmissionCheck({
  hasProject,
  profiles,
  selectedProfileId,
  profile,
  report,
  isRunning,
  onSelectProfile,
  onUpdateProfile,
  onRunCheck,
  onExportBundle,
  onJumpToIssue,
}: SubmissionCheckProps) {
  const [editing, setEditing] = useState(false);

  if (!hasProject) {
    return (
      <div className="panel-empty-block">
        <p className="panel-empty">
          Open a project folder to run pre-flight submission checks.
        </p>
      </div>
    );
  }

  return (
    <div className="check-panel">
      <div className="check-controls">
        <div className="check-profile-row">
          <select
            className="check-select"
            value={selectedProfileId}
            onChange={(e) => onSelectProfile(e.target.value)}
            aria-label="Submission profile"
          >
            {profiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
          <button
            type="button"
            className={`icon-btn${editing ? " is-active" : ""}`}
            onClick={() => setEditing((v) => !v)}
            title="Edit profile rules"
            aria-label="Edit profile rules"
          >
            <IconSliders />
          </button>
        </div>

        {editing && profile && (
          <div className="check-editor">
            <label className="check-field">
              <span>Max pages</span>
              <input
                type="number"
                min={1}
                max={999}
                value={profile.maxPages}
                onChange={(e) =>
                  onUpdateProfile({
                    ...profile,
                    maxPages: Math.max(1, Number(e.target.value) || 1),
                  })
                }
              />
            </label>
            <label className="check-field">
              <span>Paper size</span>
              <select
                value={profile.paperSize}
                onChange={(e) =>
                  onUpdateProfile({
                    ...profile,
                    paperSize: e.target.value as PaperSizeTarget,
                  })
                }
              >
                <option value="any">Any</option>
                <option value="a4">A4</option>
                <option value="letter">US Letter</option>
              </select>
            </label>
            <label className="check-field">
              <span>Min margin (mm)</span>
              <input
                type="number"
                min={0}
                max={60}
                step={1}
                value={profile.minMarginMm}
                onChange={(e) =>
                  onUpdateProfile({
                    ...profile,
                    minMarginMm: Math.max(0, Number(e.target.value) || 0),
                  })
                }
              />
            </label>
            <label className="check-field">
              <span>Min image DPI</span>
              <input
                type="number"
                min={50}
                max={600}
                step={10}
                value={profile.minImageDpi}
                onChange={(e) =>
                  onUpdateProfile({
                    ...profile,
                    minImageDpi: Math.max(50, Number(e.target.value) || 150),
                  })
                }
              />
            </label>
            <label className="check-field">
              <span>Overfull limit (pt)</span>
              <input
                type="number"
                min={0}
                max={50}
                step={0.5}
                value={profile.maxOverfullPt}
                onChange={(e) =>
                  onUpdateProfile({
                    ...profile,
                    maxOverfullPt: Math.max(0, Number(e.target.value) || 0),
                  })
                }
              />
            </label>
            <label className="check-checkbox">
              <input
                type="checkbox"
                checked={profile.warnUnusedFigures}
                onChange={(e) =>
                  onUpdateProfile({
                    ...profile,
                    warnUnusedFigures: e.target.checked,
                  })
                }
              />
              <span>Warn on unused figures</span>
            </label>
          </div>
        )}

        <button
          type="button"
          className="btn-primary check-run-btn"
          onClick={onRunCheck}
          disabled={isRunning || !profile}
        >
          {isRunning ? "Checking…" : "Run Submission Check"}
        </button>
        {onExportBundle && (
          <button
            type="button"
            className="btn-secondary check-bundle-btn"
            onClick={onExportBundle}
            disabled={isRunning || !profile}
            title="Run check and export clean submission PDF, sources, and report (.zip)"
          >
            <IconPackage size={13} />
            <span>Export Submission Bundle</span>
          </button>
        )}
      </div>

      {report ? (
        <>
          <div className="check-summary">
            <span className="check-stat is-pass status-nums">
              {report.passCount} pass
            </span>
            <span className="check-stat is-warn status-nums">
              {report.warnCount} warn
            </span>
            <span className="check-stat is-fail status-nums">
              {report.failCount} fail
            </span>
          </div>

          <ul className="check-list">
            {report.items.map((item) => (
              <li key={item.id} className={`check-item is-${item.status}`}>
                <div className="check-item-top">
                  <span className="check-item-label">{item.label}</span>
                  <span className={`check-badge is-${item.status}`}>
                    {item.status}
                  </span>
                </div>
                <p className="check-item-summary">{item.summary}</p>
                {item.details.length > 0 && (
                  <ul className="check-details">
                    {item.details.map((d, i) => (
                      <li key={i}>{d}</li>
                    ))}
                  </ul>
                )}
                {item.file && (
                  <button
                    type="button"
                    className="coach-loc-btn status-nums check-jump"
                    onClick={() => onJumpToIssue(item.file!, item.line)}
                  >
                    {item.file}
                    {item.line !== null ? `:${item.line}` : ""}
                  </button>
                )}
              </li>
            ))}
          </ul>
        </>
      ) : (
        <p className="panel-empty">
          Click <strong>Run Submission Check</strong> to inspect references,
          citations, boxes, figures, DPI, fonts, page limit, paper size, and
          margins.
        </p>
      )}
    </div>
  );
}
