import { useEffect, useState, type FormEvent } from "react";
import type { AppConfig, Language } from "../types";
import { MESSAGES } from "../i18n/messages";
import { validateConfig } from "../utils/format";

interface Props {
  cfg: AppConfig;
  lang: Language;
  onSave: (next: AppConfig) => Promise<void>;
}

export function SettingsPanel({ cfg, lang, onSave }: Props) {
  const m = MESSAGES[lang];
  const [draft, setDraft] = useState<AppConfig>(cfg);
  const [saving, setSaving] = useState(false);
  const [feedback, setFeedback] = useState<{ kind: "ok" | "err"; text: string } | null>(null);

  useEffect(() => {
    setDraft(cfg);
  }, [cfg]);

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setFeedback(null);
    const err = validateConfig(draft, lang);
    if (err) {
      setFeedback({ kind: "err", text: err });
      return;
    }
    setSaving(true);
    try {
      await onSave(draft);
      setFeedback({ kind: "ok", text: MESSAGES[draft.language].savedMsg });
    } catch (saveErr) {
      setFeedback({ kind: "err", text: String(saveErr) });
    } finally {
      setSaving(false);
    }
  };

  return (
    <section className="card">
      <h2>{m.settingsTitle}</h2>
      <form onSubmit={(e) => void handleSubmit(e)}>
        <div className="settings-grid">
          <label className="field">
            <span>{m.labelMinPct}</span>
            <input
              type="number"
              min={5}
              max={99}
              value={draft.min_percent}
              onChange={(e) =>
                setDraft({ ...draft, min_percent: Number.parseInt(e.target.value, 10) || 0 })
              }
            />
          </label>
          <label className="field">
            <span>{m.labelMaxPct}</span>
            <input
              type="number"
              min={6}
              max={100}
              value={draft.max_percent}
              onChange={(e) =>
                setDraft({ ...draft, max_percent: Number.parseInt(e.target.value, 10) || 0 })
              }
            />
          </label>
          <label className="field">
            <span>{m.labelInterval}</span>
            <input
              type="number"
              min={10}
              value={draft.poll_interval_secs}
              onChange={(e) =>
                setDraft({ ...draft, poll_interval_secs: Number.parseInt(e.target.value, 10) || 0 })
              }
            />
          </label>
          <label className="field">
            <span>{m.labelLanguage}</span>
            <select
              value={draft.language}
              onChange={(e) => setDraft({ ...draft, language: e.target.value as Language })}
            >
              <option value="id">Bahasa Indonesia</option>
              <option value="en">English</option>
            </select>
          </label>
        </div>
        <div className="settings-footer">
          <button type="submit" className="btn btn-primary" disabled={saving}>
            {saving ? m.saving : m.saveSettings}
          </button>
          {feedback && (
            <span className={feedback.kind === "ok" ? "save-ok" : "save-err"} role="status">
              {feedback.text}
            </span>
          )}
        </div>
      </form>
    </section>
  );
}
