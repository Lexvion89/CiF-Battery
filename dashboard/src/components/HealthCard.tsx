import type { AppConfig, BatteryStatusDto, Language } from "../types";
import { MESSAGES } from "../i18n/messages";
import { formatEta, formatPercent, formatTimestamp, formatWatts, formatWh } from "../utils/format";

interface Props {
  status: BatteryStatusDto | null;
  cfg: AppConfig;
  lang: Language;
}

export function HealthCard({ status, cfg, lang }: Props) {
  const m = MESSAGES[lang];

  if (!status) {
    return (
      <section className="card empty-card">
        <h2>{m.noDataTitle}</h2>
        <p className="muted">{m.noDataDesc}</p>
      </section>
    );
  }

  const { sample, wear_level_pct, eta_minutes } = status;
  const stateLabel = sample.is_charging
    ? m.statusCharging
    : sample.on_ac
      ? m.statusPluggedIn
      : m.statusOnBattery;
  const stateClass = sample.is_charging
    ? "badge-charging"
    : sample.on_ac
      ? "badge-ac"
      : sample.percent <= cfg.min_percent
        ? "badge-low"
        : "badge-battery";

  const clampedPct = Math.max(0, Math.min(100, sample.percent));
  const etaLabel = sample.is_charging ? m.etaToFull : m.etaRemaining;
  const fillClass =
    clampedPct <= cfg.min_percent
      ? "bar-danger"
      : clampedPct >= cfg.max_percent
        ? "bar-warn"
        : "bar-ok";

  return (
    <section className="card health-card">
      <div className="health-top">
        <div>
          <div className="pct-row">
            <span className="big-pct">{sample.percent}%</span>
            <span className={`badge ${stateClass}`}>{stateLabel}</span>
          </div>
          <p className="muted small">
            {m.lastUpdated}: {formatTimestamp(sample.ts_unix, lang, true)}
          </p>
        </div>
        <div className="eta-box">
          <span className="metric-label">{etaLabel}</span>
          <span className="metric-value">{formatEta(eta_minutes, lang)}</span>
        </div>
      </div>

      <div className="battery-track" role="progressbar" aria-valuenow={clampedPct} aria-valuemin={0} aria-valuemax={100}>
        <div className={`battery-fill ${fillClass}`} style={{ width: `${clampedPct}%` }} />
        <span className="threshold-tick" style={{ left: `${cfg.min_percent}%` }} title={`${m.thresholdMin}: ${cfg.min_percent}%`} />
        <span className="threshold-tick threshold-max" style={{ left: `${cfg.max_percent}%` }} title={`${m.thresholdMax}: ${cfg.max_percent}%`} />
      </div>
      <div className="threshold-caption muted small">
        <span>{m.thresholdMin}: {cfg.min_percent}%</span>
        <span>{m.thresholdMax}: {cfg.max_percent}%</span>
      </div>

      <div className="metric-grid">
        <div className="metric">
          <span className="metric-label">{m.wearLevel}</span>
          <span className="metric-value">{formatPercent(wear_level_pct, 1)}</span>
        </div>
        <div className="metric">
          <span className="metric-label">{m.designCapacity}</span>
          <span className="metric-value">{formatWh(sample.design_capacity_mwh)}</span>
        </div>
        <div className="metric">
          <span className="metric-label">{m.fullCapacity}</span>
          <span className="metric-value">{formatWh(sample.full_charge_capacity_mwh)}</span>
        </div>
        <div className="metric">
          <span className="metric-label">{m.remaining}</span>
          <span className="metric-value">{formatWh(sample.remaining_mwh)}</span>
        </div>
        <div className="metric">
          <span className="metric-label">{m.powerRate}</span>
          <span className="metric-value">{formatWatts(sample.rate_mw)}</span>
        </div>
        <div className="metric">
          <span className="metric-label">{m.cycleCount}</span>
          <span className="metric-value">{sample.cycle_count ?? "N/A"}</span>
        </div>
      </div>
    </section>
  );
}
