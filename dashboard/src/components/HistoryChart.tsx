import { useEffect, useMemo, useState } from "react";
import type { AppConfig, BatterySample, Language } from "../types";
import { MESSAGES } from "../i18n/messages";
import { downsampleSamples, formatTimestamp } from "../utils/format";

interface Props {
  samples: BatterySample[];
  hours: 24 | 168;
  onChangeHours: (hours: 24 | 168) => void;
  onExportCsv: () => Promise<string | null>;
  cfg: AppConfig;
  lang: Language;
}

const WIDTH = 640;
const HEIGHT = 210;
const PAD = { top: 14, right: 16, bottom: 26, left: 38 };

export function HistoryChart({
  samples: rawSamples,
  hours,
  onChangeHours,
  onExportCsv,
  cfg,
  lang,
}: Props) {
  const m = MESSAGES[lang];
  const [hoveredIdx, setHoveredIdx] = useState<number | null>(null);
  const [exportNote, setExportNote] = useState<{ kind: "ok" | "err"; text: string } | null>(null);
  const [exporting, setExporting] = useState(false);
  const samples = useMemo(() => downsampleSamples(rawSamples, 240), [rawSamples]);

  useEffect(() => {
    setHoveredIdx(null);
  }, [samples]);

  useEffect(() => {
    setExportNote(null);
  }, [hours]);

  const handleExport = async () => {
    setExporting(true);
    setExportNote(null);
    try {
      const savedPath = await onExportCsv();
      if (savedPath) setExportNote({ kind: "ok", text: `${m.exportSaved} ${savedPath}` });
    } catch (err) {
      setExportNote({ kind: "err", text: `${m.errorPrefix} ${String(err)}` });
    } finally {
      setExporting(false);
    }
  };

  const innerW = WIDTH - PAD.left - PAD.right;
  const innerH = HEIGHT - PAD.top - PAD.bottom;

  const minTs = samples[0]?.ts_unix ?? 0;
  const maxTs = samples[samples.length - 1]?.ts_unix ?? 1;
  const tsSpan = Math.max(1, maxTs - minTs);

  const xOf = (ts: number) => PAD.left + ((ts - minTs) / tsSpan) * innerW;
  const yOf = (pct: number) => PAD.top + (1 - Math.max(0, Math.min(100, pct)) / 100) * innerH;

  const linePoints = samples.map((s) => `${xOf(s.ts_unix).toFixed(1)},${yOf(s.percent).toFixed(1)}`).join(" ");
  const areaPoints =
    samples.length >= 2
      ? `${xOf(samples[0].ts_unix).toFixed(1)},${yOf(0).toFixed(1)} ${linePoints} ${xOf(samples[samples.length - 1].ts_unix).toFixed(1)},${yOf(0).toFixed(1)}`
      : "";

  const hovered = hoveredIdx !== null ? samples[hoveredIdx] ?? null : null;

  return (
    <section className="card">
      <div className="section-header">
        <h2>{m.historyTitle}</h2>
        <div className="topbar-actions">
          <div className="segmented">
            <button
              type="button"
              className={hours === 24 ? "seg-btn active" : "seg-btn"}
              onClick={() => onChangeHours(24)}
            >
              {m.range24h}
            </button>
            <button
              type="button"
              className={hours === 168 ? "seg-btn active" : "seg-btn"}
              onClick={() => onChangeHours(168)}
            >
              {m.range7d}
            </button>
          </div>
          <button
            type="button"
            className="btn btn-sm"
            disabled={exporting || rawSamples.length === 0}
            onClick={() => void handleExport()}
          >
            {m.exportCsv}
          </button>
        </div>
      </div>

      {exportNote && (
        <p
          className={
            exportNote.kind === "ok"
              ? "save-ok small export-note"
              : "save-err small export-note"
          }
          role="status"
        >
          {exportNote.text}
        </p>
      )}

      {samples.length < 2 ? (
        <p className="muted empty-inline">{m.historyEmpty}</p>
      ) : (
        <div className="chart-wrap">
          <svg
            viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
            className="chart-svg"
            role="img"
            aria-label={m.historyTitle}
            onMouseLeave={() => setHoveredIdx(null)}
          >
            <defs>
              <linearGradient id="cifArea" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stopColor="#34d399" stopOpacity="0.28" />
                <stop offset="100%" stopColor="#34d399" stopOpacity="0.02" />
              </linearGradient>
            </defs>

            {[0, 50, 100].map((tick) => (
              <g key={tick}>
                <line
                  x1={PAD.left}
                  y1={yOf(tick)}
                  x2={WIDTH - PAD.right}
                  y2={yOf(tick)}
                  className="grid-line"
                />
                <text x={PAD.left - 8} y={yOf(tick) + 4} textAnchor="end" className="axis-label">
                  {tick}%
                </text>
              </g>
            ))}

            <line
              x1={PAD.left}
              y1={yOf(cfg.max_percent)}
              x2={WIDTH - PAD.right}
              y2={yOf(cfg.max_percent)}
              className="guide-max"
            />
            <line
              x1={PAD.left}
              y1={yOf(cfg.min_percent)}
              x2={WIDTH - PAD.right}
              y2={yOf(cfg.min_percent)}
              className="guide-min"
            />

            <polygon points={areaPoints} fill="url(#cifArea)" />
            <polyline points={linePoints} fill="none" className="series-line" />

            <text x={PAD.left} y={HEIGHT - 6} className="axis-label">
              {formatTimestamp(minTs, lang, hours === 168)}
            </text>
            <text x={WIDTH - PAD.right} y={HEIGHT - 6} textAnchor="end" className="axis-label">
              {formatTimestamp(maxTs, lang, hours === 168)}
            </text>

            {samples.map((s, idx) => (
              <circle
                key={`${s.ts_unix}-${idx}`}
                cx={xOf(s.ts_unix)}
                cy={yOf(s.percent)}
                r={hoveredIdx === idx ? 4.5 : 8}
                className={hoveredIdx === idx ? "dot-active" : "dot-hit"}
                onMouseEnter={() => setHoveredIdx(idx)}
              />
            ))}
          </svg>

          {hovered && (
            <div className="chart-tooltip small">
              <strong>{hovered.percent}%</strong> ·{" "}
              {formatTimestamp(hovered.ts_unix, lang, true)} ·{" "}
              {hovered.is_charging
                ? m.statusCharging
                : hovered.on_ac
                  ? m.statusPluggedIn
                  : m.statusOnBattery}
            </div>
          )}
        </div>
      )}
    </section>
  );
}
