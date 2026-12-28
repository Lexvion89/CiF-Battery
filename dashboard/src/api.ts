import { invoke } from "@tauri-apps/api/core";
import type {
  AppConfig,
  BatterySample,
  BatteryStatusDto,
  DashboardSnapshotDto,
  ProcessLoad,
} from "./types";

export const DEFAULT_CONFIG: AppConfig = {
  min_percent: 20,
  max_percent: 90,
  poll_interval_secs: 60,
  language: "id",
  auto_start: false,
};

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function getDashboardSnapshot(
  hours: number,
  limit = 10
): Promise<DashboardSnapshotDto> {
  if (!isTauriRuntime()) return { status: null, history: [], top_apps: [] };
  return invoke<DashboardSnapshotDto>("get_dashboard_snapshot", { hours, limit });
}

export async function getLatestStatus(): Promise<BatteryStatusDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<BatteryStatusDto | null>("get_latest_status");
}

export async function getBatteryHistory(hours: number): Promise<BatterySample[]> {
  if (!isTauriRuntime()) return [];
  return invoke<BatterySample[]>("get_battery_history", { hours });
}

export async function getTopApps(limit = 10): Promise<ProcessLoad[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ProcessLoad[]>("get_top_apps", { limit });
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
