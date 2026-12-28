import type { AppConfig, Language } from "../types";
import { MESSAGES } from "../i18n/messages";

export function formatWh(mwh: number | null | undefined): string {
  if (mwh === null || mwh === undefined || !Number.isFinite(mwh)) return "N/A";
  return `${(mwh / 1000).toFixed(2)} Wh`;
}

export function formatWatts(mw: number | null | undefined): string {
  if (mw === null || mw === undefined || !Number.isFinite(mw)) return "N/A";
  const w = mw / 1000;
  const sign = w > 0 ? "+" : "";
  return `${sign}${w.toFixed(1)} W`;
}

export function formatPercent(value: number | null | undefined, digits = 1): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return "N/A";
  return `${value.toFixed(digits)}%`;
}

export function formatEta(minutes: number | null | undefined, lang: Language): string {
  if (minutes === null || minutes === undefined || !Number.isFinite(minutes) || minutes < 0) {
    return "N/A";
  }
  const m = MESSAGES[lang];
  const hrs = Math.floor(minutes / 60);
  const rem = Math.round(minutes % 60);
  if (hrs === 0) return `${rem} ${m.minutesShort}`;
  return `${hrs} ${m.hoursShort} ${rem} ${m.minutesShort}`;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(1)} KB`;
  const mb = kb / 1024;
  if (mb < 1024) return `${mb.toFixed(1)} MB`;
  return `${(mb / 1024).toFixed(2)} GB`;
}

export function formatTimestamp(tsUnix: number, lang: Language, withDate = false): string {
  const locale = lang === "id" ? "id-ID" : "en-US";
  const date = new Date(tsUnix * 1000);
  if (withDate) {
    return date.toLocaleString(locale, {
      month: "short",
      day: "numeric",
      hour: "2-digit",
      minute: "2-digit",
    });
  }
  return date.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" });
}

/** Parses a whole non-negative integer string, rejecting decimals or trailing text. */
export function parseStrictInt(raw: string): number {
  const trimmed = raw.trim();
  return /^\d+$/.test(trimmed) ? Number(trimmed) : Number.NaN;
}

/** Mirrors validation rules in `crates/cif-core/src/config.rs`. */
export function validateConfig(cfg: AppConfig, lang: Language): string | null {
  const m = MESSAGES[lang];
  if (
    !Number.isInteger(cfg.min_percent) ||
    !Number.isInteger(cfg.max_percent) ||
    cfg.min_percent < 5 ||
    cfg.max_percent > 100
  ) {
    return m.errOutOfBounds;
  }
  if (cfg.min_percent >= cfg.max_percent) {
    return m.errMinMax;
  }
  if (!Number.isInteger(cfg.poll_interval_secs) || cfg.poll_interval_secs < 10) {
    return m.errInterval;
  }
  return null;
}

/** Keeps first, evenly spaced, and last samples so long histories stay light in WebView2. */
export function downsampleSamples<T>(items: T[], maxPoints = 240): T[] {
  if (maxPoints < 2 || items.length <= maxPoints) return items;
  const step = (items.length - 1) / (maxPoints - 1);
  const out: T[] = [];
  for (let i = 0; i < maxPoints - 1; i++) {
    out.push(items[Math.round(i * step)]);
  }
  out.push(items[items.length - 1]);
  return out;
}
