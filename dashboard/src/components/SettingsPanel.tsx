import { useEffect, useState, type FormEvent } from "react";
import { listSystemSounds, previewAlarmSound } from "../api";
import type { AppConfig, Language } from "../types";
import { MESSAGES } from "../i18n/messages";
import { parseStrictInt, validateConfig } from "../utils/format";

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
  const [alarmSound, setAlarmSound] = useState(cfg.alarm_sound);
  const [systemSounds, setSystemSounds] = useState<string[]>([]);
  const [saving, setSaving] = useState(false);
  const [feedback, setFeedback] = useState<{ kind: "ok" | "err"; text: string } | null>(null);

  useEffect(() => {
    setMinText(String(cfg.min_percent));
  }, [cfg.min_percent]);

  useEffect(() => {
    setMaxText(String(cfg.max_percent));
  }, [cfg.max_percent]);

  useEffect(() => {
    setIntervalText(String(cfg.poll_interval_secs));
  }, [cfg.poll_interval_secs]);

  useEffect(() => {
    setLanguage(cfg.language);
  }, [cfg.language]);

  useEffect(() => {
    setAutoStart(cfg.auto_start);
  }, [cfg.auto_start]);

  useEffect(() => {
    setAlarmSound(cfg.alarm_sound);
  }, [cfg.alarm_sound]);

  useEffect(() => {
    let active = true;
    void listSystemSounds()
      .then((list) => {
        if (active) setSystemSounds(list);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  const effectiveAlarmSound = alarmSound || systemSounds[0] || "Alarm01.wav";
  const soundOptions = systemSounds.includes(effectiveAlarmSound)
    ? systemSounds
    : [effectiveAlarmSound, ...systemSounds];

  const handlePreviewSound = () => {
    void previewAlarmSound(effectiveAlarmSound).catch((err) => {
      setFeedback({ kind: "err", text: String(err) });
    });
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setFeedback(null);
    const next: AppConfig = {
      min_percent: parseStrictInt(minText),
      max_percent: parseStrictInt(maxText),
      poll_interval_secs: parseStrictInt(intervalText),
      language,
      auto_start: autoStart,
      alarm_sound: effectiveAlarmSound,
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
              step={1}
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
              step={1}
              value={maxText}
              onChange={(e) => setMaxText(e.target.value)}
            />
          </label>
          <label className="field">
            <span>{m.labelInterval}</span>
            <input
              type="number"
              min={10}
              step={1}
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
        <div className="field sound-field">
          <span>{m.labelAlarmSound}</span>
          <div className="sound-picker">
            <select
              aria-label={m.labelAlarmSound}
              value={effectiveAlarmSound}
              onChange={(e) => setAlarmSound(e.target.value)}
            >
              {soundOptions.map((name) => (
                <option key={name} value={name}>
                  {name.replace(/\.wav$/i, "")}
                </option>
              ))}
            </select>
            <button
              type="button"
              className="btn"
              onClick={handlePreviewSound}
            >
              {m.testSound}
            </button>
          </div>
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
