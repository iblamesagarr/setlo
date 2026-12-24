import { getCurrentWindow } from "@tauri-apps/api/window";

export function TitlebarControls() {
  async function handleMinimize() {
    try {
      await getCurrentWindow().minimize();
    } catch {
      // Ignore outside Tauri runtime.
    }
  }

  async function handleMaximize() {
    try {
      await getCurrentWindow().toggleMaximize();
    } catch {
      // Ignore outside Tauri runtime.
    }
  }

  async function handleClose() {
    try {
      await getCurrentWindow().close();
    } catch {
      // Ignore outside Tauri runtime.
    }
  }

  return (
    <div className="win-controls" aria-label="Window controls">
      <button
        type="button"
        className="win-btn"
        aria-label="Minimize window"
        title="Minimize"
        onClick={() => void handleMinimize()}
      >
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M1 5h8" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" />
        </svg>
      </button>
      <button
        type="button"
        className="win-btn"
        aria-label="Maximize or restore window"
        title="Maximize / Restore"
        onClick={() => void handleMaximize()}
      >
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true">
          <rect x="1.5" y="1.5" width="7" height="7" rx="1" stroke="currentColor" strokeWidth="1.1" />
        </svg>
      </button>
      <button
        type="button"
        className="win-btn is-close"
        aria-label="Close window"
        title="Close"
        onClick={() => void handleClose()}
      >
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M2 2l6 6M8 2L2 8" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" />
        </svg>
      </button>
    </div>
  );
}
