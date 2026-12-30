import type { Language } from "../types";

export interface Messages {
  appTitle: string;
  subtitle: string;
  refresh: string;
  lastUpdated: string;
  noDataTitle: string;
  noDataDesc: string;
  errorPrefix: string;
  loading: string;
  statusCharging: string;
  statusPluggedIn: string;
  statusOnBattery: string;
  wearLevel: string;
  designCapacity: string;
  fullCapacity: string;
  remaining: string;
  powerRate: string;
  cycleCount: string;
  etaToFull: string;
  etaRemaining: string;
  historyTitle: string;
  range24h: string;
  range7d: string;
  historyEmpty: string;
  thresholdMin: string;
  thresholdMax: string;
  topAppsTitle: string;
  topAppsEmpty: string;
  colApp: string;
  colCpu: string;
  colRam: string;
  colDisk: string;
  colScore: string;
  settingsTitle: string;
  labelMinPct: string;
  labelMaxPct: string;
  labelInterval: string;
  labelLanguage: string;
  saveSettings: string;
  saving: string;
  savedMsg: string;
  errOutOfBounds: string;
  errMinMax: string;
  errInterval: string;
  exportCsv: string;
  exportSaved: string;
  labelAutoStart: string;
  labelAlarmSound: string;
  browseSound: string;
  testSound: string;
  stopPreview: string;
  customSoundPrefix: string;
  alarmActiveBanner: string;
  stopAlarm: string;
  minutesShort: string;
  hoursShort: string;
}

export const MESSAGES: Record<Language, Messages> = {
  id: {
    appTitle: "CiF Battery",
    subtitle: "Pantau kesehatan baterai & aplikasi terberat — tanpa Administrator",
    refresh: "Muat Ulang",
    lastUpdated: "Terakhir diperbarui",
    noDataTitle: "Belum ada data baterai",
    noDataDesc:
      "Jalankan cif-daemon terlebih dahulu agar sampel baterai dan aplikasi mulai tercatat.",
    errorPrefix: "Gagal:",
    loading: "Memuat data...",
    statusCharging: "Mengisi Daya",
    statusPluggedIn: "Terhubung AC",
    statusOnBattery: "Mode Baterai",
    wearLevel: "Tingkat Aus",
    designCapacity: "Kapasitas Desain",
    fullCapacity: "Kapasitas Penuh",
    remaining: "Sisa Kapasitas",
    powerRate: "Laju Daya",
    cycleCount: "Jumlah Siklus",
    etaToFull: "Estimasi Penuh",
    etaRemaining: "Estimasi Sisa",
    historyTitle: "Riwayat Baterai",
    range24h: "24 Jam",
    range7d: "7 Hari",
    historyEmpty: "Belum cukup titik data untuk menampilkan grafik.",
    thresholdMin: "Min",
    thresholdMax: "Maks",
    topAppsTitle: "Top 10 Aplikasi Paling Membebani",
    topAppsEmpty: "Belum ada snapshot beban aplikasi.",
    colApp: "Aplikasi",
    colCpu: "CPU",
    colRam: "RAM",
    colDisk: "Disk Δ",
    colScore: "Skor",
    settingsTitle: "Pengaturan",
    labelMinPct: "Batas Min Notifikasi (%)",
    labelMaxPct: "Batas Maks Notifikasi (%)",
    labelInterval: "Interval Polling (detik)",
    labelLanguage: "Bahasa",
    saveSettings: "Simpan Pengaturan",
    saving: "Menyimpan...",
    savedMsg: "Pengaturan tersimpan.",
    errOutOfBounds: "Ambang harus di antara 5% dan 100%.",
    errMinMax: "Batas minimum harus lebih kecil dari batas maksimum.",
    errInterval: "Interval polling minimal 10 detik.",
    exportCsv: "Ekspor CSV",
    exportSaved: "CSV disimpan ke:",
    labelAutoStart: "Jalankan otomatis saat Windows startup",
    labelAlarmSound: "Nada Dering Alarm (Sistem Windows / File Lokal)",
    browseSound: "Pilih File...",
    testSound: "Uji Suara",
    stopPreview: "Hentikan",
    customSoundPrefix: "File lokal",
    alarmActiveBanner: "Alarm baterai sedang berbunyi.",
    stopAlarm: "Matikan Alarm",
    minutesShort: "mnt",
    hoursShort: "jam",
  },
  en: {
    appTitle: "CiF Battery",
    subtitle: "Track battery health & heavy apps — no Administrator required",
    refresh: "Refresh",
    lastUpdated: "Last updated",
    noDataTitle: "No battery data yet",
    noDataDesc:
      "Start cif-daemon first so battery samples and process rankings begin recording.",
    errorPrefix: "Error:",
    loading: "Loading data...",
    statusCharging: "Charging",
    statusPluggedIn: "Plugged In",
    statusOnBattery: "On Battery",
    wearLevel: "Wear Level",
    designCapacity: "Design Capacity",
    fullCapacity: "Full Charge",
    remaining: "Remaining",
    powerRate: "Power Rate",
    cycleCount: "Cycle Count",
    etaToFull: "Est. to Full",
    etaRemaining: "Est. Remaining",
    historyTitle: "Battery History",
    range24h: "24 Hours",
    range7d: "7 Days",
    historyEmpty: "Not enough data points to render the chart yet.",
    thresholdMin: "Min",
    thresholdMax: "Max",
    topAppsTitle: "Top 10 Heaviest Apps",
    topAppsEmpty: "No process load snapshots recorded yet.",
    colApp: "Application",
    colCpu: "CPU",
    colRam: "RAM",
    colDisk: "Disk Δ",
    colScore: "Score",
    settingsTitle: "Settings",
    labelMinPct: "Low Alert Threshold (%)",
    labelMaxPct: "High Alert Threshold (%)",
    labelInterval: "Polling Interval (seconds)",
    labelLanguage: "Language",
    saveSettings: "Save Settings",
    saving: "Saving...",
    savedMsg: "Settings saved.",
    errOutOfBounds: "Thresholds must be between 5% and 100%.",
    errMinMax: "Minimum threshold must be lower than maximum.",
    errInterval: "Polling interval must be at least 10 seconds.",
    exportCsv: "Export CSV",
    exportSaved: "CSV saved to:",
    labelAutoStart: "Start automatically with Windows",
    labelAlarmSound: "Alarm Ringtone (Windows System / Local File)",
    browseSound: "Browse...",
    testSound: "Test Sound",
    stopPreview: "Stop",
    customSoundPrefix: "Local file",
    alarmActiveBanner: "Battery alarm is currently ringing.",
    stopAlarm: "Stop Alarm",
    minutesShort: "min",
    hoursShort: "h",
  },
};
