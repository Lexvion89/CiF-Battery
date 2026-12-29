import { useCallback, useEffect, useRef, useState } from "react";
import {
  DEFAULT_CONFIG,
  exportBatteryCsv,
  getAlarmState,
  getConfig,
  getDashboardSnapshot,
  saveConfig,
  stopAlarm,
} from "./api";
import { HealthCard } from "./components/HealthCard";
import { HistoryChart } from "./components/HistoryChart";
import { SettingsPanel } from "./components/SettingsPanel";
import { TopAppsTable } from "./components/TopAppsTable";
import { MESSAGES } from "./i18n/messages";
import type { AppConfig, BatterySample, BatteryStatusDto, Language, ProcessLoad } from "./types";

export default function App() {
  const [cfg, setCfg] = useState<AppConfig>(DEFAULT_CONFIG);
  const [status, setStatus] = useState<BatteryStatusDto | null>(null);
  const [history, setHistory] = useState<BatterySample[]>([]);
  const [apps, setApps] = useState<ProcessLoad[]>([]);
  const [alarmActive, setAlarmActive] = useState<string | null>(null);
  const [hours, setHours] = useState<24 | 168>(24);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const requestSeq = useRef(0);
  const langSeq = useRef(0);

  const lang = cfg.language;
  const m = MESSAGES[lang];

  const loadData = useCallback(async (rangeHours: 24 | 168, includeConfig = false) => {
    const seq = ++requestSeq.current;
    setLoading(true);
    setError(null);
    try {
      const [snapshot, loadedCfg] = await Promise.all([
        getDashboardSnapshot(rangeHours, 10),
        includeConfig ? getConfig() : Promise.resolve(null),
      ]);
      if (seq !== requestSeq.current) return;
      if (loadedCfg) setCfg(loadedCfg);
      setStatus(snapshot.status);
      setHistory(snapshot.history);
      setApps(snapshot.top_apps);
      setAlarmActive(snapshot.alarm_active);
    } catch (err) {
      if (seq !== requestSeq.current) return;
      setError(String(err));
    } finally {
      if (seq === requestSeq.current) setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadData(hours, true);
    // Load config only once on mount so range changes do not wipe unsaved SettingsPanel drafts.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    let active = true;
    const id = window.setInterval(() => {
      void getAlarmState()
        .then((next) => {
          if (active) setAlarmActive((prev) => (prev === next ? prev : next));
        })
        .catch(() => {});
    }, 2000);
    return () => {
      active = false;
      window.clearInterval(id);
    };
  }, []);

  const handleRangeChange = (nextHours: 24 | 168) => {
    setHours(nextHours);
    void loadData(nextHours, false);
  };

  const handleLanguageSwitch = async (next: Language) => {
    if (next === cfg.language) return;
    const seq = ++langSeq.current;
    const prev = cfg;
    const updated = { ...cfg, language: next };
    setCfg(updated);
    setError(null);
    try {
      await saveConfig(updated);
    } catch (err) {
      if (seq !== langSeq.current) return;
      setCfg(prev);
      setError(String(err));
    }
  };

  const handleSaveConfig = async (next: AppConfig) => {
    await saveConfig(next);
    setCfg(next);
  };

  const handleStopAlarm = async () => {
    try {
      await stopAlarm();
      setAlarmActive(null);
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <main className="shell">
      <header className="topbar">
        <div>
          <h1>{m.appTitle}</h1>
          <p className="muted small">{m.subtitle}</p>
        </div>
        <div className="topbar-actions">
          <div className="segmented" role="group" aria-label={m.labelLanguage}>
            <button
              type="button"
              className={lang === "id" ? "seg-btn active" : "seg-btn"}
              onClick={() => void handleLanguageSwitch("id")}
            >
              ID
            </button>
            <button
              type="button"
              className={lang === "en" ? "seg-btn active" : "seg-btn"}
              onClick={() => void handleLanguageSwitch("en")}
            >
              EN
            </button>
          </div>
          <button
            type="button"
            className="btn"
            onClick={() => void loadData(hours, true)}
            disabled={loading}
          >
            {m.refresh}
          </button>
        </div>
      </header>

      {alarmActive && (
        <div className="alarm-banner" role="alert">
          <div>
            <strong>{m.alarmActiveBanner}</strong>
            <div className="small">{alarmActive}</div>
          </div>
          <button type="button" className="btn btn-danger" onClick={() => void handleStopAlarm()}>
            {m.stopAlarm}
          </button>
        </div>
      )}

      {error && (
        <div className="error-banner" role="alert">
          {m.errorPrefix} {error}
        </div>
      )}

      {loading && !status ? (
        <section className="card empty-card">
          <p className="muted">{m.loading}</p>
        </section>
      ) : (
        <>
          <HealthCard status={status} cfg={cfg} lang={lang} />
          <HistoryChart
            samples={history}
            hours={hours}
            onChangeHours={handleRangeChange}
            onExportCsv={() => exportBatteryCsv(hours)}
            cfg={cfg}
            lang={lang}
          />
          <TopAppsTable apps={apps} lang={lang} />
          <SettingsPanel cfg={cfg} lang={lang} onSave={handleSaveConfig} />
        </>
      )}
    </main>
  );
}
