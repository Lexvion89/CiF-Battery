import { useCallback, useEffect, useState } from "react";
import {
  DEFAULT_CONFIG,
  getBatteryHistory,
  getConfig,
  getLatestStatus,
  getTopApps,
  saveConfig,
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
  const [hours, setHours] = useState<24 | 168>(24);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const lang = cfg.language;
  const m = MESSAGES[lang];

  const loadData = useCallback(async (rangeHours: 24 | 168) => {
    setLoading(true);
    setError(null);
    try {
      const [loadedCfg, latest, hist, top] = await Promise.all([
        getConfig(),
        getLatestStatus(),
        getBatteryHistory(rangeHours),
        getTopApps(10),
      ]);
      setCfg(loadedCfg);
      setStatus(latest);
      setHistory(hist);
      setApps(top);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadData(hours);
  }, [hours, loadData]);

  const handleLanguageSwitch = async (next: Language) => {
    const updated = { ...cfg, language: next };
    setCfg(updated);
    try {
      await saveConfig(updated);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleSaveConfig = async (next: AppConfig) => {
    await saveConfig(next);
    setCfg(next);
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
            onClick={() => void loadData(hours)}
            disabled={loading}
          >
            {m.refresh}
          </button>
        </div>
      </header>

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
            onChangeHours={setHours}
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
