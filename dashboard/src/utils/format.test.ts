import { describe, expect, it } from "vitest";
import {
  downsampleSamples,
  formatBytes,
  formatEta,
  formatPercent,
  formatWatts,
  formatWh,
  parseStrictInt,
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

describe("downsampleSamples", () => {
  it("caps long arrays while preserving first and last elements", () => {
    const data = Array.from({ length: 1000 }, (_, i) => i);
    const out = downsampleSamples(data, 200);
    expect(out.length).toBe(200);
    expect(out[0]).toBe(0);
    expect(out[out.length - 1]).toBe(999);
    expect(downsampleSamples([1, 2, 3], 10)).toEqual([1, 2, 3]);
  });
});

describe("parseStrictInt", () => {
  it("accepts only whole non-negative integers", () => {
    expect(parseStrictInt("20")).toBe(20);
    expect(parseStrictInt(" 60 ")).toBe(60);
    expect(Number.isNaN(parseStrictInt("20.9"))).toBe(true);
    expect(Number.isNaN(parseStrictInt(""))).toBe(true);
    expect(Number.isNaN(parseStrictInt("-5"))).toBe(true);
    expect(Number.isNaN(parseStrictInt("20abc"))).toBe(true);
  });
});

describe("validateConfig", () => {
  it("matches cif-core validation rules", () => {
    expect(
      validateConfig(
        {
          min_percent: 20,
          max_percent: 90,
          poll_interval_secs: 60,
          language: "id",
          auto_start: false,
          alarm_sound: "Alarm01.wav",
        },
        "id"
      )
    ).toBeNull();
    expect(
      validateConfig(
        {
          min_percent: 4,
          max_percent: 90,
          poll_interval_secs: 60,
          language: "en",
          auto_start: false,
          alarm_sound: "Alarm01.wav",
        },
        "en"
      )
    ).toMatch(/5%/);
    expect(
      validateConfig(
        {
          min_percent: 90,
          max_percent: 80,
          poll_interval_secs: 60,
          language: "id",
          auto_start: false,
          alarm_sound: "Alarm01.wav",
        },
        "id"
      )
    ).toMatch(/minimum/i);
    expect(
      validateConfig(
        {
          min_percent: 20,
          max_percent: 90,
          poll_interval_secs: 5,
          language: "en",
          auto_start: false,
          alarm_sound: "Alarm01.wav",
        },
        "en"
      )
    ).toMatch(/10/);
  });
});
