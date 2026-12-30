import { invoke } from "@tauri-apps/api/core";
import type { AppConfig, DashboardSnapshotDto } from "./types";

export const DEFAULT_CONFIG: AppConfig = {
  min_percent: 20,
  max_percent: 90,
  poll_interval_secs: 60,
  language: "id",
  auto_start: false,
  alarm_sound: "Alarm01.wav",
};

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function getDashboardSnapshot(
  hours: number,
  limit = 10
): Promise<DashboardSnapshotDto> {
  if (!isTauriRuntime()) {
    return { status: null, history: [], top_apps: [], alarm_active: null };
  }
  return invoke<DashboardSnapshotDto>("get_dashboard_snapshot", { hours, limit });
}

export async function getConfig(): Promise<AppConfig> {
  if (!isTauriRuntime()) return DEFAULT_CONFIG;
  return invoke<AppConfig>("get_config");
}

export async function saveConfig(cfg: AppConfig): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("save_config", { cfg });
}

export async function exportBatteryCsv(hours: number): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke<string>("export_battery_csv", { hours });
}

export async function listSystemSounds(): Promise<string[]> {
  if (!isTauriRuntime()) return ["Alarm01.wav"];
  return invoke<string[]>("list_system_sounds");
}

export async function previewAlarmSound(sound: string): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("preview_alarm_sound", { sound });
}

export async function stopPreviewSound(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("stop_preview_sound");
}

export async function pickAlarmSoundFile(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke<string | null>("pick_alarm_sound_file");
}

export async function getAlarmState(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke<string | null>("get_alarm_state");
}

export async function stopAlarm(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("stop_alarm");
}
