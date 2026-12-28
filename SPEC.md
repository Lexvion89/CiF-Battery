# Spec: CiF Battery — V1

Status: approved

## Assumptions

Asumsi yang dipakai dalam spesifikasi V1 ini (koreksi jika ada yang kurang tepat):

1. **Arsitektur dua proses terpisah:** `cif-daemon.exe` (Rust native di *system tray*, selalu aktif) dan `cif-dashboard.exe` (Tauri v2 + TypeScript/React, dibuka *on-demand* lalu benar-benar *exit* saat ditutup). Pemisahan ini menjamin proses WebView2 tidak tinggal di RAM 8 GB saat dashboard ditutup.
2. **Bahasa pelengkap tampilan:** TypeScript + React (via Tauri v2) untuk dashboard agar tampilan modern & kuat untuk portofolio, sementara seluruh logika inti, polling, notifikasi, dan penyimpanan ditulis dalam Rust.
3. **Sumber data baterai Windows tanpa Admin:** Menggunakan Win32 API (`GetSystemPowerStatus`, `CallNtPowerInformation(SystemBatteryState)`) dan/atau WMI `Win32_Battery` / `BatteryFullChargedCapacity` (read-only). Jika sensor tertentu (mis. *cycle count* atau watt *rate*) tidak diekspos firmware HP 14-hc0191TU, UI menampilkan `N/A` secara eksplisit tanpa crash.
4. **Peringkat beban aplikasi tanpa Admin:** Menggunakan selisih (*delta*) CPU time, ukuran memori (RSS/working set), dan disk I/O per proses melalui snapshot OS (crate `sysinfo`) — bukan ETW/kernel power metering.
5. **Pengembangan & verifikasi lintas-platform:** Karena sebagian pengembangan bisa dilakukan di Linux sebelum diuji di Windows 11, seluruh logika inti dipisahkan lewat trait (`BatteryProvider`, `ProcessProvider`, `Notifier`) dengan mock implementation agar `cargo test` bisa dijalankan di mana saja.

## Objective

Membangun **CiF Battery**, aplikasi Windows 11 ringan berbasis Rust untuk pengguna pribadi **HP AI 14-hc0191TU** (Intel Core Ultra 5 225U, baterai 41 Wh, RAM 8 GB DDR5) sekaligus proyek **portofolio**.

Masalah yang diselesaikan:
- Mengingatkan pengguna mencabut charger saat baterai mencapai **90%** dan mencolok charger saat turun ke **20%** (ambang dapat dikonfigurasi).
- Memantau kesehatan baterai (*wear level*, kapasitas desain vs kapasitas penuh saat ini, status AC/charging, daya Watt bila tersedia) dari waktu ke waktu.
- Menampilkan peringkat aplikasi yang paling membebani daya (estimasi beban CPU + disk I/O + RAM) **tanpa hak Administrator**.

### User Stories (V1)
- Sebagai pengguna harian, saya mendapat notifikasi toast Windows satu kali (tanpa spam) saat baterai ≥ **90%** sambil di-charge dan saat baterai ≤ **20%** tanpa charger.
- Sebagai pengguna, saya bisa mengklik kanan ikon *system tray* untuk melihat ringkasan %, status charge, membuka dashboard, menjeda notifikasi sementara (snooze), atau keluar.
- Sebagai pengguna, saya bisa membuka dashboard *on-demand* untuk melihat kartu kesehatan baterai, grafik riwayat level/kesehatan baterai, serta daftar Top 10 aplikasi paling boros daya.
- Sebagai pengguna dengan RAM 8 GB, saat dashboard saya tutup, hanya daemon ringan yang tersisa di memori (~5–15 MB).

## Tech Stack

- **Core & Daemon:** Rust (edition 2021, stable toolchain)
  - `windows` crate (Win32 power/battery API, `#[cfg(windows)]`)
  - `sysinfo` (snapshot CPU/RAM/disk I/O per proses tanpa Admin)
  - `tray-icon` (system tray Windows native)
  - `winrt-notification` / Windows toast API (notifikasi native)
  - `rusqlite` dengan feature `bundled` (database SQLite lokal di `%LOCALAPPDATA%\CiFBattery\data.db`)
  - `serde` + `toml` (konfigurasi di `%LOCALAPPDATA%\CiFBattery\config.toml`)
  - `tracing` + `tracing-appender` (log terstruktur ringan dengan rotasi)
- **Dashboard On-Demand (`dashboard/`):**
  - Tauri v2 (Rust backend membaca SQLite secara read-only + `config.toml`)
  - React + TypeScript + Vite
  - Tailwind CSS (atau CSS ringan) + library grafik ringan (mis. Recharts / Chart.js)
  - Lokalisasi **2 bahasa (Indonesia & Inggris)** via dictionary JSON ringan yang disimpan di `config.toml` (`language = "id" | "en"`)
- **Pengujian:** `cargo test` (unit & integration test Rust) + `vitest` (frontend bila diperlukan)

## Commands

```bash
# Cek & test logika inti (bisa dijalankan di Linux maupun Windows)
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check

# Build daemon (Windows target)
cargo build --release -p cif-daemon

# Pengembangan & build dashboard (Tauri v2)
cd dashboard && npm install
cd dashboard && npm run tauri dev
cd dashboard && npm run tauri build
```

## Project Structure

```text
CiF-Battery/
├── Cargo.toml                  # Workspace Rust (cif-core, cif-daemon)
├── SPEC.md                     # Dokumen spesifikasi ini
├── docs/
│   └── intent/
│       └── windows-battery-manager.md
├── crates/
│   ├── cif-core/               # Pure Rust: cross-platform & unit-testable
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── model.rs        # BatterySample, ProcessLoad, Config, AlertEvent
│   │       ├── alert.rs        # State machine hysteresis 20%–90% (anti-spam)
│   │       ├── health.rs       # Perhitungan wear level & estimasi ETA
│   │       ├── scoring.rs      # Formula peringkat beban aplikasi
│   │       ├── storage.rs      # SQLite schema & queries (rusqlite bundled)
│   │       ├── config.rs       # Baca/tulis config.toml + validasi
│   │       └── traits.rs       # BatteryProvider, ProcessProvider, Notifier
│   └── cif-daemon/             # Binary tray daemon (ringan, tanpa WebView)
│       └── src/
│           ├── main.rs
│           ├── polling.rs      # Loop polling hemat daya (default 60s)
│           ├── tray.rs         # Menu system tray & launch cif-dashboard.exe
│           └── platform/
│               ├── mod.rs
│               ├── windows.rs  # Implementasi Win32/toast nyata
│               └── mock.rs     # Fallback dev/test non-Windows
└── dashboard/                  # Aplikasi Tauri v2 terpisah (on-demand)
    ├── src/                    # Frontend React + TypeScript
    │   ├── i18n/               # Kamus bahasa ID & EN
    │   ├── components/         # HealthCard, HistoryChart, TopAppsTable, Settings
    │   └── App.tsx
    └── src-tauri/              # Backend Rust pembaca SQLite & config.toml
```

## Code Style

- Rust mengikuti `rustfmt` standar dan harus lolos `clippy -D warnings`.
- Tidak menggunakan `unwrap()`/`expect()` di jalur runtime daemon; selalu tangani error dengan `Result` dan log via `tracing`.
- Pisahkan logika murni (state machine, kalkulasi) dari efek samping OS lewat trait agar mudah diuji.

Contoh konvensi (`crates/cif-core/src/alert.rs`):

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlertAction {
    None,
    NotifyLow { percent: u8 },
    NotifyHigh { percent: u8 },
}

pub struct AlertStateMachine {
    low_notified: bool,
    high_notified: bool,
    hysteresis_pct: u8, // mis. 3% agar tidak spam saat persentase fluktuatif
}

impl AlertStateMachine {
    pub fn evaluate(&mut self, percent: u8, on_ac: bool, cfg: &AlertConfig) -> AlertAction {
        if on_ac {
            self.low_notified = false;
            if percent >= cfg.max_percent && !self.high_notified {
                self.high_notified = true;
                return AlertAction::NotifyHigh { percent };
            }
            if percent + self.hysteresis_pct <= cfg.max_percent {
                self.high_notified = false;
            }
        } else {
            self.high_notified = false;
            if percent <= cfg.min_percent && !self.low_notified {
                self.low_notified = true;
                return AlertAction::NotifyLow { percent };
            }
            if percent >= cfg.min_percent + self.hysteresis_pct {
                self.low_notified = false;
            }
        }
        AlertAction::None
    }
}
```

## Data Model (Ringkas — SQLite)

- `battery_samples`: `id`, `ts_unix`, `percent`, `on_ac`, `is_charging`, `design_capacity_mwh`, `full_charge_capacity_mwh`, `remaining_mwh`, `rate_mw` (nullable), `cycle_count` (nullable)
- `process_snapshots`: `id`, `ts_unix`, `app_name`, `pid`, `cpu_pct`, `memory_mb`, `disk_bytes_delta`, `load_score`
- Retensi otomatis (pruning): simpan sampel detail 30 hari terakhir agar ukuran DB tetap stabil (~40–50 MB pada puncak ~432 ribu baris `process_snapshots`).

## Testing Strategy

- **Unit test (`crates/cif-core`):**
  - `alert.rs`: transisi AC/baterai, hysteresis (tidak spam di 89%–90%), snooze, konfigurasi ambang kustom.
  - `health.rs`: kalkulasi *wear level* normal, kasus nilai sensor kosong/`0`/tidak valid (`N/A`), *wear level* clamped.
  - `scoring.rs`: peringkat aplikasi deterministik dan penanganan proses yang baru muncul/tutup.
  - `storage.rs`: skema SQLite in-memory, insert, query riwayat, dan pruning 30 hari.
  - `config.rs`: default 20%–90%, interval 60s, bahasa `id`/`en`, validasi (`min < max`, range 5%–100%), fallback aman jika file corrupt.
- **Integration test (manual di Windows 11 HP 14-hc0191TU):**
  - Verifikasi pembacaan kapasitas desain & penuh terhadap `powercfg /batteryreport`.
  - Verifikasi notifikasi toast muncul di ambang uji (mis. 90% / 20% atau ambang sementara untuk uji cepat).
  - Verifikasi Task Manager menunjukkan RAM `cif-daemon.exe` idle ringan dan proses WebView2/dashboard benar-benar hilang saat jendela dashboard ditutup.

## Boundaries

- **Always do:**
  - Jalankan `cargo test --workspace` dan `cargo clippy --workspace --all-targets -- -D warnings` sebelum commit.
  - Validasi input konfigurasi (`min_percent < max_percent`, interval polling minimal 10 detik).
  - Tangani field sensor baterai yang hilang (`None`/`N/A`) dengan aman tanpa panic.
  - Simpan data hanya secara lokal di `%LOCALAPPDATA%\CiFBattery\`.
- **Ask first:**
  - Menambah dependency crate besar atau mengganti stack UI dashboard (Tauri → egui/iced/dll.).
  - Mengubah skema SQLite setelah V1 digunakan.
  - Mengaktifkan fitur auto-start Windows (registry Run key / Startup shortcut) secara default.
- **Never do:**
  - Meminta hak Administrator / UAC manifest atau memodifikasi BIOS/EC/driver HP.
  - Mengirim telemetri atau data baterai ke server eksternal.
  - Menyimpan secret/token di repositori.
  - Membiarkan proses dashboard/WebView2 berjalan tersembunyi (*hide*) setelah tombol close ditekan.

## Success Criteria

1. `cif-daemon.exe` berjalan tanpa prompt UAC di Windows 11 HP 14-hc0191TU dengan penggunaan RAM idle **≤ 15 MB** dan rata-rata CPU idle **< 0.5%** (polling default **60 detik**).
2. Notifikasi toast muncul **1 kali** ketika baterai ≥ **90%** (sedang di-charge) dan ketika ≤ **20%** (tidak di-charge), tanpa spam berulang berkat hysteresis.
3. Pembacaan kesehatan baterai (*design capacity*, *full charge capacity*, *wear level*) selaras dengan hasil `powercfg /batteryreport` (toleransi pembulatan ±1–2%).
4. Dashboard menampilkan: status baterai saat ini, *wear level*, grafik riwayat dari SQLite, Top 10 aplikasi paling membebani daya (berbasis skor CPU + disk I/O + RAM tanpa Admin), pengaturan ambang min/max, dan **toggle bahasa Indonesia / Inggris** (berlaku untuk UI & notifikasi).
5. Saat jendela dashboard ditutup, proses `cif-dashboard.exe` dan proses WebView2 turun/hilang sepenuhnya dari Task Manager.
6. Seluruh unit test di `crates/cif-core` lulus (`cargo test --workspace`).

## Out of Scope (Deferred to V2+)

- *Hard-cap* / pemutusan arus charging otomatis lewat BIOS/EC/driver HP — ditolak di V1 karena keterbatasan HP consumer & tanpa API resmi.
- Pengukuran Watt per-aplikasi berbasis ETW/kernel/SRUM — ditunda karena butuh hak Administrator & kompleksitas tinggi.
- Auto-switch Windows Power Mode / kecerahan layar otomatis di ambang tertentu — ditunda ke V2.
- Ekspor laporan CSV/PDF & deteksi khusus merek laptop lain (ASUS/Lenovo/Dell) — ditunda ke V2.
- Installer MSI/MSIX otomatis dengan code signing — ditunda (V1 cukup portable `.exe` / folder rilis lokal).
- Backend cloud, sinkronisasi multi-perangkat, atau login akun — tidak direncanakan.

## Open Questions

Tidak ada — seluruh keputusan V1 telah dikonfirmasi (Tauri v2 + React + TypeScript, polling default 60 detik, UI & notifikasi 2 bahasa ID/EN).
