import { describe, expect, it } from "vitest";
import {
  formatBytes,
  formatEta,
  formatPercent,
  formatWatts,
  formatWh,
  validateConfig,
} from "./format";

describe("format helpers", () => {
  it("formats nullable sensor fields as N/A", () => {
    expect(formatWh(null)).toBe("N/A");
    expect(formatWh(41000)).toBe("41.00 Wh");
    expect(formatWatts(null)).toBe("N/A");
    expect(formatWatts(18500)).toBe("+18.5 W");
    expect(formatWatts(-7200)).toBe("-7.2 W");
    expect(formatPercent(undefined)).toBe("N/A");
    expect(formatPercent(8.42)).toBe("8.4%");
  });

  it("formats ETA in Indonesian and English", () => {
    expect(formatEta(null, "id")).toBe("N/A");
    expect(formatEta(45, "id")).toBe("45 mnt");
    expect(formatEta(125, "id")).toBe("2 jam 5 mnt");
    expect(formatEta(125, "en")).toBe("2 h 5 min");
  });

  it("formats disk delta bytes cleanly", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(2048)).toBe("2.0 KB");
    expect(formatBytes(3 * 1024 * 1024)).toBe("3.0 MB");
  });
});

describe("validateConfig", () => {
  it("matches cif-core validation rules", () => {
    expect(
      validateConfig(
        { min_percent: 20, max_percent: 90, poll_interval_secs: 60, language: "id" },
        "id"
      )
    ).toBeNull();
    expect(
      validateConfig(
        { min_percent: 4, max_percent: 90, poll_interval_secs: 60, language: "en" },
        "en"
      )
    ).toMatch(/5%/);
    expect(
      validateConfig(
        { min_percent: 90, max_percent: 80, poll_interval_secs: 60, language: "id" },
        "id"
      )
    ).toMatch(/minimum/i);
    expect(
      validateConfig(
        { min_percent: 20, max_percent: 90, poll_interval_secs: 5, language: "en" },
        "en"
      )
    ).toMatch(/10/);
  });
});
