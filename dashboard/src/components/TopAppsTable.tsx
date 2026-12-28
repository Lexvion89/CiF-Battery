import type { Language, ProcessLoad } from "../types";
import { MESSAGES } from "../i18n/messages";
import { formatBytes } from "../utils/format";

interface Props {
  apps: ProcessLoad[];
  lang: Language;
}

export function TopAppsTable({ apps, lang }: Props) {
  const m = MESSAGES[lang];
  const maxScore = Math.max(1, ...apps.map((a) => a.load_score));

  return (
    <section className="card">
      <h2>{m.topAppsTitle}</h2>
      {apps.length === 0 ? (
        <p className="muted empty-inline">{m.topAppsEmpty}</p>
      ) : (
        <div className="table-wrap">
          <table className="apps-table">
            <thead>
              <tr>
                <th>{m.colApp}</th>
                <th className="num">{m.colCpu}</th>
                <th className="num">{m.colRam}</th>
                <th className="num">{m.colDisk}</th>
                <th className="score-col">{m.colScore}</th>
              </tr>
            </thead>
            <tbody>
              {apps.map((app) => {
                const widthPct = Math.min(100, (app.load_score / maxScore) * 100);
                return (
                  <tr key={`${app.pid}-${app.app_name}`}>
                    <td className="app-cell" title={`PID ${app.pid}`}>
                      {app.app_name}
                      <span className="pid muted">#{app.pid}</span>
                    </td>
                    <td className="num">{app.cpu_pct.toFixed(1)}%</td>
                    <td className="num">{app.memory_mb.toFixed(0)} MB</td>
                    <td className="num">{formatBytes(app.disk_bytes_delta)}</td>
                    <td className="score-col">
                      <div className="score-wrap">
                        <div className="score-track">
                          <div className="score-fill" style={{ width: `${widthPct}%` }} />
                        </div>
                        <span className="num score-val">{app.load_score.toFixed(1)}</span>
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
