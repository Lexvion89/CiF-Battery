export type Language = "id" | "en";

export interface AppConfig {
  min_percent: number;
  max_percent: number;
  poll_interval_secs: number;
  language: Language;
  auto_start: boolean;
  alarm_sound: string;
}

export interface BatterySample {
  ts_unix: number;
  percent: number;
  on_ac: boolean;
  is_charging: boolean;
  design_capacity_mwh: number | null;
  full_charge_capacity_mwh: number | null;
  remaining_mwh: number | null;
  rate_mw: number | null;
  cycle_count: number | null;
}

export interface BatteryStatusDto {
  sample: BatterySample;
  wear_level_pct: number | null;
  eta_minutes: number | null;
}

export interface ProcessLoad {
  ts_unix: number;
  pid: number;
  app_name: string;
  cpu_pct: number;
  memory_mb: number;
  disk_bytes_delta: number;
  load_score: number;
}

export interface DashboardSnapshotDto {
  status: BatteryStatusDto | null;
  history: BatterySample[];
  top_apps: ProcessLoad[];
  alarm_active: string | null;
}
