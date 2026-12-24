import { useState } from "react";
import {
  type AiConfigStatus,
  type AiProvider,
  clearAiApiKey,
  saveAiConfig,
  testAiConnection,
} from "../logparse/aiApi";
import { IconClose } from "./Icons";

export interface EditorPreferences {
  fontFamily: string;
  fontSize: number;
  tabSize: number;
  autosaveDelayMs: number;
  customIgnoreWords: string[];
  accentOverride: string | null;
}

export const DEFAULT_EDITOR_PREFS: EditorPreferences = {
  fontFamily: '"Cascadia Mono", "Consolas", ui-monospace, monospace',
  fontSize: 14,
  tabSize: 2,
  autosaveDelayMs: 1200,
  customIgnoreWords: [],
  accentOverride: null,
};

interface SettingsModalProps {
  open: boolean;
  prefs: EditorPreferences;
  systemAccentHex: string;
  aiConfig: AiConfigStatus | null;
  onAiConfigChange: (next: AiConfigStatus) => void;
  onChange: (next: EditorPreferences) => void;
  onClose: () => void;
}

export function SettingsModal({
  open,
  prefs,
  systemAccentHex,
  aiConfig,
  onAiConfigChange,
  onChange,
  onClose,
}: SettingsModalProps) {
  const [aiKeyDraft, setAiKeyDraft] = useState("");
  const [aiStatusMsg, setAiStatusMsg] = useState<string | null>(null);
  const [aiStatusTone, setAiStatusTone] = useState<"ok" | "error" | "info">("info");
  const [aiDirty, setAiDirty] = useState(false);
  const [aiSaving, setAiSaving] = useState(false);
  const [aiTesting, setAiTesting] = useState(false);

  if (!open) return null;

  async function handleSaveAi() {
    if (!aiConfig) return;
    setAiSaving(true);
    setAiStatusMsg(null);
    try {
      const updated = await saveAiConfig({
        provider: aiConfig.provider,
        model: aiConfig.model,
        baseUrl: aiConfig.baseUrl,
        autoFixOnError: aiConfig.autoFixOnError,
        apiKey: aiKeyDraft.trim() || undefined,
      });
      onAiConfigChange(updated);
      setAiKeyDraft("");
      setAiDirty(false);
      setAiStatusTone("ok");
      setAiStatusMsg(
        updated.provider === "ollama"
          ? "AI settings saved."
          : updated.hasApiKey
            ? "AI settings and API key saved securely."
            : "AI settings saved, but no API key is set yet.",
      );
    } catch (err) {
      setAiStatusTone("error");
      setAiStatusMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setAiSaving(false);
    }
  }

  async function handleTestAi() {
    if (!aiConfig) return;
    setAiTesting(true);
    setAiStatusMsg(null);
    try {
      const msg = await testAiConnection({
        provider: aiConfig.provider,
        model: aiConfig.model,
        baseUrl: aiConfig.baseUrl,
        apiKey: aiKeyDraft.trim() || undefined,
      });
      setAiStatusTone("ok");
      setAiStatusMsg(aiKeyDraft.trim() ? `${msg} Click Save AI settings to store your key.` : msg);
    } catch (err) {
      setAiStatusTone("error");
      setAiStatusMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setAiTesting(false);
    }
  }

  async function handleClearKey() {
    setAiSaving(true);
    setAiStatusMsg(null);
    try {
      const updated = await clearAiApiKey();
      onAiConfigChange(updated);
      setAiStatusTone("info");
      setAiStatusMsg("API key removed from Windows Credential Manager.");
    } catch (err) {
      setAiStatusTone("error");
      setAiStatusMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setAiSaving(false);
    }
  }

  return (
    <div
      className="palette-backdrop"
      role="presentation"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="builder-dialog settings-dialog" role="dialog" aria-modal="true" aria-label="Editor preferences">
        <header className="builder-header">
          <strong>Preferences</strong>
          <button
            type="button"
            className="icon-btn"
            onClick={onClose}
            aria-label="Close preferences"
          >
            <IconClose />
          </button>
        </header>

        <div className="builder-body">
          <div className="builder-stack">
            <label className="check-field">
              <span>Editor font</span>
              <select
                className="check-select settings-wide"
                value={prefs.fontFamily}
                onChange={(e) => onChange({ ...prefs, fontFamily: e.target.value })}
              >
                <option value='"Cascadia Mono", "Consolas", ui-monospace, monospace'>
                  Cascadia Mono
                </option>
                <option value='"Consolas", "Courier New", ui-monospace, monospace'>
                  Consolas
                </option>
                <option value='ui-monospace, "Cascadia Code", monospace'>
                  System Monospace
                </option>
              </select>
            </label>

            <label className="check-field">
              <span>Font size (px)</span>
              <input
                type="number"
                min={11}
                max={22}
                value={prefs.fontSize}
                onChange={(e) =>
                  onChange({
                    ...prefs,
                    fontSize: Math.max(11, Math.min(22, Number(e.target.value) || 14)),
                  })
                }
              />
            </label>

            <label className="check-field">
              <span>Tab width (spaces)</span>
              <select
                className="check-select settings-wide"
                value={prefs.tabSize}
                onChange={(e) =>
                  onChange({ ...prefs, tabSize: Number(e.target.value) === 4 ? 4 : 2 })
                }
              >
                <option value={2}>2 spaces</option>
                <option value={4}>4 spaces</option>
              </select>
            </label>

            <label className="check-field">
              <span>Autosave delay (ms)</span>
              <input
                type="number"
                min={500}
                max={5000}
                step={100}
                value={prefs.autosaveDelayMs}
                onChange={(e) =>
                  onChange({
                    ...prefs,
                    autosaveDelayMs: Math.max(500, Math.min(5000, Number(e.target.value) || 1200)),
                  })
                }
              />
            </label>

            <label className="check-field">
              <span>Accent color ({prefs.accentOverride ? "Custom" : `System ${systemAccentHex}`})</span>
              <div className="settings-accent-row">
                <input
                  type="color"
                  value={prefs.accentOverride ?? systemAccentHex}
                  onChange={(e) => onChange({ ...prefs, accentOverride: e.target.value })}
                  aria-label="Custom accent color"
                />
                {prefs.accentOverride && (
                  <button
                    type="button"
                    className="btn-inline"
                    onClick={() => onChange({ ...prefs, accentOverride: null })}
                  >
                    Use OS
                  </button>
                )}
              </div>
            </label>

            <label className="builder-label">
              Custom spellcheck ignore words (comma or newline separated)
              <textarea
                className="refs-textarea"
                rows={3}
                value={prefs.customIgnoreWords.join(", ")}
                placeholder="setlo, tectonic, synctex, transformer"
                onChange={(e) =>
                  onChange({
                    ...prefs,
                    customIgnoreWords: e.target.value
                      .split(/[,\n]+/)
                      .map((w) => w.trim())
                      .filter(Boolean),
                  })
                }
              />
            </label>

            {aiConfig && (
              <div className="check-editor" aria-label="AI Error Auto-Fix settings">
                <strong style={{ fontSize: "12.5px" }}>
                  AI Error Auto-Fix (runs only on compile errors)
                </strong>
                <label className="check-field">
                  <span>Provider</span>
                  <select
                    className="check-select settings-wide"
                    value={aiConfig.provider}
                    onChange={(e) => {
                      const nextProvider = e.target.value as AiProvider;
                      const defaultModel =
                        nextProvider === "gemini"
                          ? "gemini-3.5-flash-lite"
                          : nextProvider === "ollama"
                            ? "llama3.2"
                            : "gpt-4o-mini";
                      const defaultBase =
                        nextProvider === "ollama"
                          ? "http://localhost:11434/v1"
                          : "https://api.openai.com/v1";
                      setAiDirty(true);
                      onAiConfigChange({
                        ...aiConfig,
                        provider: nextProvider,
                        model: defaultModel,
                        baseUrl: defaultBase,
                      });
                    }}
                  >
                    <option value="gemini">Google Gemini</option>
                    <option value="openai">OpenAI-compatible</option>
                    <option value="ollama">Local Ollama (no key)</option>
                  </select>
                </label>

                <label className="check-field">
                  <span>Model</span>
                  <input
                    type="text"
                    className="new-file-input settings-wide"
                    list="setlo-ai-model-options"
                    value={aiConfig.model}
                    onChange={(e) => {
                      setAiDirty(true);
                      onAiConfigChange({ ...aiConfig, model: e.target.value });
                    }}
                  />
                  <datalist id="setlo-ai-model-options">
                    {aiConfig.provider === "gemini" ? (
                      <>
                        <option value="gemini-3.5-flash-lite" />
                        <option value="gemini-3.7-flash" />
                        <option value="gemini-3.8-flash" />
                      </>
                    ) : aiConfig.provider === "ollama" ? (
                      <>
                        <option value="llama3.2" />
                        <option value="qwen2.5-coder" />
                        <option value="deepseek-coder-v2" />
                      </>
                    ) : (
                      <>
                        <option value="gpt-4o-mini" />
                        <option value="gpt-4.1-mini" />
                      </>
                    )}
                  </datalist>
                </label>

                {aiConfig.provider !== "gemini" && (
                  <label className="check-field">
                    <span>Base URL</span>
                    <input
                      type="text"
                      className="new-file-input settings-wide"
                      value={aiConfig.baseUrl}
                      onChange={(e) => {
                        setAiDirty(true);
                        onAiConfigChange({ ...aiConfig, baseUrl: e.target.value });
                      }}
                    />
                  </label>
                )}

                {aiConfig.provider !== "ollama" && (
                  <label className="builder-label">
                    API Key ({aiConfig.hasApiKey ? "saved in Windows Credential Manager" : "not set"})
                    <div className="builder-row">
                      <input
                        type="password"
                        className="new-file-input"
                        placeholder={
                          aiConfig.hasApiKey
                            ? "Enter new key to replace…"
                            : "Paste API key (stored in OS keyring)"
                        }
                        value={aiKeyDraft}
                        onChange={(e) => {
                          setAiDirty(true);
                          setAiKeyDraft(e.target.value);
                        }}
                      />
                      {aiConfig.hasApiKey && (
                        <button
                          type="button"
                          className="btn-inline"
                          disabled={aiSaving || aiTesting}
                          onClick={() => void handleClearKey()}
                        >
                          Clear
                        </button>
                      )}
                    </div>
                    {!aiConfig.hasApiKey && !aiKeyDraft.trim() && (
                      <span className="ai-unsaved-note">
                        No API key saved yet — AI Fix cannot run until you paste a key and click Save AI settings.
                      </span>
                    )}
                  </label>
                )}

                <label className="check-checkbox">
                  <input
                    type="checkbox"
                    checked={aiConfig.autoFixOnError}
                    onChange={(e) => {
                      setAiDirty(true);
                      onAiConfigChange({
                        ...aiConfig,
                        autoFixOnError: e.target.checked,
                      });
                    }}
                  />
                  <span>Auto-run AI fix (up to 3 steps) when a compile fails</span>
                </label>

                {aiDirty && (
                  <span className="ai-unsaved-note">
                    Unsaved changes — click Save AI settings to persist.
                  </span>
                )}

                <div className="builder-row">
                  <button
                    type="button"
                    className="btn-primary btn-sm"
                    disabled={aiSaving || aiTesting}
                    onClick={() => void handleSaveAi()}
                  >
                    {aiSaving ? "Saving…" : "Save AI settings"}
                  </button>
                  <button
                    type="button"
                    className="btn-secondary btn-sm"
                    disabled={aiSaving || aiTesting}
                    onClick={() => void handleTestAi()}
                  >
                    {aiTesting ? "Testing…" : "Test connection"}
                  </button>
                </div>
                {aiStatusMsg && (
                  <span
                    className={`ai-status-text${aiStatusTone === "error" ? " is-error" : aiStatusTone === "ok" ? " is-ok" : ""}`}
                    role={aiStatusTone === "error" ? "alert" : "status"}
                  >
                    {aiStatusMsg}
                  </span>
                )}
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
