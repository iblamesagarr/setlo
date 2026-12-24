import { IconClose } from "./Icons";

export interface ToastItem {
  id: number;
  message: string;
  tone: "info" | "ok" | "error";
}

interface ToastStackProps {
  toasts: ToastItem[];
  onDismiss: (id: number) => void;
}

export function ToastStack({ toasts, onDismiss }: ToastStackProps) {
  if (toasts.length === 0) return null;
  return (
    <div className="toast-stack" aria-live="polite" aria-label="Notifications">
      {toasts.map((t) => (
        <div key={t.id} className={`toast-card is-${t.tone}`} role={t.tone === "error" ? "alert" : "status"}>
          <span className="toast-dot" aria-hidden="true" />
          <span className="toast-msg">{t.message}</span>
          <button
            type="button"
            className="toast-close"
            aria-label="Dismiss notification"
            onClick={() => onDismiss(t.id)}
          >
            <IconClose size={11} />
          </button>
        </div>
      ))}
    </div>
  );
}
