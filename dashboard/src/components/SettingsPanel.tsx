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
  const [minText, setMinText] = useState(String(cfg.min_percent));
  const [maxText, setMaxText] = useState(String(cfg.max_percent));
  const [intervalText, setIntervalText] = useState(String(cfg.poll_interval_secs));
  const [language, setLanguage] = useState<Language>(cfg.language);
  const [autoStart, setAutoStart] = useState(cfg.auto_start);
  const [saving, setSaving] = useState(false);
  const [feedback, setFeedback] = useState<{ kind: "ok" | "err"; text: string } | null>(null);

  useEffect(() => {
    setMinText(String(cfg.min_percent));
    setMaxText(String(cfg.max_percent));
    setIntervalText(String(cfg.poll_interval_secs));
    setLanguage(cfg.language);
    setAutoStart(cfg.auto_start);
  }, [cfg]);

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setFeedback(null);
    const next: AppConfig = {
      min_percent: Number.parseInt(minText, 10),
      max_percent: Number.parseInt(maxText, 10),
      poll_interval_secs: Number.parseInt(intervalText, 10),
      language,
      auto_start: autoStart,
    };
    const err = validateConfig(next, lang);
    if (err) {
      setFeedback({ kind: "err", text: err });
      return;
    }
    setSaving(true);
    try {
      await onSave(next);
      setFeedback({ kind: "ok", text: MESSAGES[next.language].savedMsg });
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
              value={minText}
              onChange={(e) => setMinText(e.target.value)}
            />
          </label>
          <label className="field">
            <span>{m.labelMaxPct}</span>
            <input
              type="number"
              min={6}
              max={100}
              value={maxText}
              onChange={(e) => setMaxText(e.target.value)}
            />
          </label>
          <label className="field">
            <span>{m.labelInterval}</span>
            <input
              type="number"
              min={10}
              value={intervalText}
              onChange={(e) => setIntervalText(e.target.value)}
            />
          </label>
          <label className="field">
            <span>{m.labelLanguage}</span>
            <select
              value={language}
              onChange={(e) => setLanguage(e.target.value as Language)}
            >
              <option value="id">Bahasa Indonesia</option>
              <option value="en">English</option>
            </select>
          </label>
        </div>
        <label className="checkbox-row">
          <input
            type="checkbox"
            checked={autoStart}
            onChange={(e) => setAutoStart(e.target.checked)}
          />
          <span>{m.labelAutoStart}</span>
        </label>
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
