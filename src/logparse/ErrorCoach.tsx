import { useMemo, useState } from "react";
import { IconChevronDown, IconClose } from "../project/Icons";
import type { DiagnosticSeverity, LogCard } from "./types";

interface ErrorCoachProps {
  cards: LogCard[];
  rawLog: string;
  hasCompileError?: boolean;
  aiBusy?: boolean;
  aiError?: string | null;
  aiSummary?: string | null;
  canRevertAi?: boolean;
  onAiFix?: () => void;
  onRevertAi?: () => void;
  onDismissAiError?: () => void;
  onOpenAiSettings?: () => void;
  onJumpToLine: (file: string | null, line: number) => void;
  onApplyFix: (card: LogCard) => void;
  onClose: () => void;
}

export function ErrorCoach({
  cards,
  rawLog,
  hasCompileError = false,
  aiBusy = false,
  aiError = null,
  aiSummary = null,
  canRevertAi = false,
  onAiFix,
  onRevertAi,
  onDismissAiError,
  onOpenAiSettings,
  onJumpToLine,
  onApplyFix,
  onClose,
}: ErrorCoachProps) {
  const [filter, setFilter] = useState<"all" | DiagnosticSeverity>("all");
  const [showRawLog, setShowRawLog] = useState(false);

  const counts = useMemo(() => {
    let errors = 0;
    let warnings = 0;
    let infos = 0;
    for (const c of cards) {
      if (c.severity === "error") errors += 1;
      else if (c.severity === "warning") warnings += 1;
      else infos += 1;
    }
    return { errors, warnings, infos };
  }, [cards]);

  const visible = useMemo(
    () => (filter === "all" ? cards : cards.filter((c) => c.severity === filter)),
    [cards, filter],
  );

  return (
    <section className="coach-drawer" aria-label="Error Coach">
      <header className="coach-header">
        <div className="coach-title-group">
          <span className="coach-title">Error Coach</span>
          <div className="coach-filters" role="tablist" aria-label="Filter diagnostics">
            <button
              type="button"
              className={`coach-chip${filter === "all" ? " is-active" : ""}`}
              onClick={() => setFilter("all")}
            >
              All {cards.length}
            </button>
            <button
              type="button"
              className={`coach-chip is-error${filter === "error" ? " is-active" : ""}`}
              onClick={() => setFilter("error")}
            >
              Errors {counts.errors}
            </button>
            <button
              type="button"
              className={`coach-chip is-warning${filter === "warning" ? " is-active" : ""}`}
              onClick={() => setFilter("warning")}
            >
              Warnings {counts.warnings}
            </button>
          </div>
        </div>

        <div className="coach-actions">
          {canRevertAi && onRevertAi && (
            <button
              type="button"
              className="btn-inline"
              onClick={onRevertAi}
              title="Undo the last AI error fix"
            >
              Revert AI fix
            </button>
          )}
          {hasCompileError && onAiFix && (
            <button
              type="button"
              className="btn-inline btn-inline-accent"
              disabled={aiBusy}
              onClick={onAiFix}
              title="Ask Generative AI to propose and apply a minimal fix for this compile error"
            >
              {aiBusy ? "Fixing…" : "AI Fix Error"}
            </button>
          )}
          <button
            type="button"
            className="btn-inline"
            onClick={() => setShowRawLog((v) => !v)}
            disabled={!rawLog}
          >
            {showRawLog ? "Hide raw log" : "Raw log"}
            <IconChevronDown size={11} />
          </button>
          <button
            type="button"
            className="icon-btn"
            onClick={onClose}
            aria-label="Close Error Coach"
          >
            <IconClose />
          </button>
        </div>
      </header>

      {aiError && (
        <div className="coach-ai-banner is-error" role="alert">
          <span>
            <strong>AI Fix failed:</strong> {aiError}
          </span>
          <div className="coach-ai-banner-actions">
            {onOpenAiSettings && (
              <button
                type="button"
                className="btn-inline btn-inline-accent"
                onClick={onOpenAiSettings}
              >
                AI Settings
              </button>
            )}
            {onDismissAiError && (
              <button
                type="button"
                className="icon-btn"
                onClick={onDismissAiError}
                aria-label="Dismiss AI error"
              >
                <IconClose size={11} />
              </button>
            )}
          </div>
        </div>
      )}

      {!aiError && aiSummary && (
        <div className="coach-ai-banner is-ok" role="status">
          <span>
            <strong>AI Fix applied:</strong> {aiSummary}
          </span>
          {canRevertAi && onRevertAi && (
            <button
              type="button"
              className="btn-inline"
              onClick={onRevertAi}
            >
              Revert
            </button>
          )}
        </div>
      )}

      {showRawLog && rawLog && (
        <pre className="raw-log-drawer" aria-label="Raw compiler log">
          {rawLog}
        </pre>
      )}

      <div className="coach-body">
        {visible.length === 0 ? (
          <p className="coach-empty">
            {cards.length === 0
              ? "No errors or warnings detected in the latest compile log."
              : "No items match this filter."}
          </p>
        ) : (
          <ul className="coach-list">
            {visible.map((card, idx) => (
              <li
                key={`${card.ruleId}-${card.file ?? ""}-${card.line ?? ""}-${idx}`}
                className={`coach-card is-${card.severity}`}
              >
                <div className="coach-card-top">
                  <div className="coach-card-head">
                    <span className={`coach-badge is-${card.severity}`}>
                      {card.severity}
                    </span>
                    <span className="coach-card-title">{card.title}</span>
                  </div>
                  {(card.file || card.line !== null) && (
                    <button
                      type="button"
                      className="coach-loc-btn status-nums"
                      disabled={card.line === null}
                      onClick={() => {
                        if (card.line !== null) {
                          onJumpToLine(card.file, card.line);
                        }
                      }}
                      title="Jump to source line"
                    >
                      {card.file ?? "source"}
                      {card.line !== null ? `:${card.line}` : ""}
                    </button>
                  )}
                </div>

                <p className="coach-card-detail">{card.detail}</p>
                <p className="coach-card-explain">{card.explanation}</p>
                <p className="coach-card-tip">{card.suggestion}</p>

                {card.fix && (
                  <div className="coach-card-actions">
                    <button
                      type="button"
                      className="btn-inline btn-inline-accent"
                      onClick={() => onApplyFix(card)}
                    >
                      {card.fix.label}
                    </button>
                  </div>
                )}
              </li>
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}
