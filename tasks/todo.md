# Task List: CiF Battery — V1

Source plan: [plan.md](plan.md) | Source spec: [SPEC.md](../SPEC.md)

## Phase 1: Foundation (`crates/cif-core`)

- [x] **Task 1: Scaffold Cargo workspace, `model.rs`, and `traits.rs`**
  - **Description:** Buat Cargo workspace root (`crates/cif-core`, `crates/cif-daemon`), definisikan tipe domain inti (`BatterySample`, `ProcessLoad`, `AppConfig`, `Language`, `AlertEvent`) dan trait abstraksi (`BatteryProvider`, `ProcessProvider`, `Notifier`).
  - **Acceptance criteria:**
    - [x] Workspace Rust terstruktur sesuai `SPEC.md`
    - [x] Tipe domain memiliki derive `Debug, Clone, Serialize, Deserialize` yang konsisten
    - [x] Trait tidak bergantung pada API spesifik Windows
  - **Verification:**
    - [x] Build succeeds: `cargo check --workspace`
  - **Dependencies:** None
  - **Files likely touched:** `Cargo.toml`, `crates/cif-core/Cargo.toml`, `crates/cif-core/src/lib.rs`, `crates/cif-core/src/model.rs`, `crates/cif-core/src/traits.rs`
  - **Estimated scope:** Medium (5 files)

- [x] **Task 2: Implement `config.rs` with defaults, validation, and bilingual preference**
  - **Description:** Baca/tulis `%LOCALAPPDATA%\CiFBattery\config.toml` (dengan override path untuk testing), default `min_percent = 20`, `max_percent = 90`, `poll_interval_secs = 60`, `language = "id"`.
  - **Acceptance criteria:**
    - [x] Validasi menolak `min_percent >= max_percent`, range di luar 5–100, atau `poll_interval_secs < 10`
    - [x] File corrupt atau hilang melakukan fallback aman ke default tanpa panic
  - **Verification:**
    - [x] Tests pass: `cargo test -p cif-core config`
  - **Dependencies:** Task 1
  - **Files likely touched:** `crates/cif-core/src/config.rs`, `crates/cif-core/src/lib.rs`
  - **Estimated scope:** Small (2 files)

- [x] **Task 3: Implement `alert.rs` hysteresis state machine & localized messages**
  - **Description:** Implementasikan state machine notifikasi 20%–90% dengan hysteresis (default 3%) dan dukungan *snooze*, plus generator teks notifikasi dalam bahasa Indonesia (`id`) dan Inggris (`en`).
  - **Acceptance criteria:**
    - [x] Tidak mengirim notifikasi berulang saat baterai berfluktuasi di sekitar 90% atau 20%
    - [x] Reset status notifikasi saat AC dicabut/dicolok atau melewati hysteresis
    - [x] Mendukung teks notifikasi `id` dan `en`
  - **Verification:**
    - [x] Tests pass: `cargo test -p cif-core alert`
  - **Dependencies:** Task 1, Task 2
  - **Files likely touched:** `crates/cif-core/src/alert.rs`, `crates/cif-core/src/lib.rs`
  - **Estimated scope:** Small (2 files)

- [x] **Task 4: Implement `health.rs` wear-level & ETA calculator**
  - **Description:** Hitung *wear level* (%) dari `design_capacity_mwh` vs `full_charge_capacity_mwh` dan estimasi waktu isi/habis dari `rate_mw` bila tersedia.
  - **Acceptance criteria:**
    - [x] Nilai sensor `None`, `0`, atau tidak masuk akal mengembalikan `None` (ditampilkan sebagai `N/A`)
    - [x] Hasil *wear level* di-clamp ke rentang `0.0..=100.0`
  - **Verification:**
    - [x] Tests pass: `cargo test -p cif-core health`
  - **Dependencies:** Task 1
  - **Files likely touched:** `crates/cif-core/src/health.rs`, `crates/cif-core/src/lib.rs`
  - **Estimated scope:** Small (2 files)

- [x] **Task 5: Implement `scoring.rs` process load ranking**
  - **Description:** Hitung skor beban daya estimasi tanpa Admin berdasarkan delta CPU%, disk I/O delta, dan memori per proses, lalu kelompokkan/urutkan Top N aplikasi.
  - **Acceptance criteria:**
    - [x] Peringkat deterministik & bebas `NaN`/negatif
    - [x] Menangani proses yang baru muncul atau sudah tertutup antar snapshot
  - **Verification:**
    - [x] Tests pass: `cargo test -p cif-core scoring`
  - **Dependencies:** Task 1
  - **Files likely touched:** `crates/cif-core/src/scoring.rs`, `crates/cif-core/src/lib.rs`
  - **Estimated scope:** Small (2 files)

- [x] **Task 6: Implement `storage.rs` SQLite store with WAL & 30-day pruning**
  - **Description:** Kelola skema SQLite (`battery_samples`, `process_snapshots`) via `rusqlite` (`bundled`) dengan mode WAL, fungsi insert, query riwayat, dan pruning data lebih tua dari 30 hari.
  - **Acceptance criteria:**
    - [x] Mode WAL aktif dan skema idempotent (`CREATE TABLE IF NOT EXISTS`)
    - [x] Pruning menghapus baris > 30 hari tanpa menyentuh data baru
  - **Verification:**
    - [x] Tests pass: `cargo test -p cif-core storage`
  - **Dependencies:** Task 1
  - **Files likely touched:** `crates/cif-core/src/storage.rs`, `crates/cif-core/src/lib.rs`
  - **Estimated scope:** Small (2 files)

## Checkpoint: Foundation
- [x] `cargo test --workspace` lulus semua
- [x] `cargo clippy --workspace --all-targets -- -D warnings` bersih
- [x] `cargo fmt --all -- --check` bersih
- [x] Review dengan user sebelum lanjut ke Phase 2

---

## Phase 2: Daemon (`crates/cif-daemon`)

- [x] **Task 7: Implement polling loop, `tracing` logging, and mock platform**
  - **Description:** Bangun loop polling 60 detik (bisa dikonfigurasi) yang membaca `BatteryProvider` + `ProcessProvider`, menyimpan ke SQLite, menjalankan `AlertStateMachine`, memanggil `Notifier`, dan menyediakan fallback `mock.rs` untuk non-Windows.
  - **Acceptance criteria:**
    - [x] Menangani error provider tanpa menghentikan daemon (`tracing::warn!`)
    - [x] Menjalankan pruning harian secara otomatis
    - [x] Berjalan dalam mode dry-run/test di Linux memakai `mock.rs`
  - **Verification:**
    - [x] Tests pass: `cargo test -p cif-daemon`
    - [x] Build succeeds: `cargo build -p cif-daemon`
  - **Dependencies:** Tasks 1–6
  - **Files likely touched:** `crates/cif-daemon/Cargo.toml`, `crates/cif-daemon/src/main.rs`, `crates/cif-daemon/src/polling.rs`, `crates/cif-daemon/src/platform/mod.rs`, `crates/cif-daemon/src/platform/mock.rs`
  - **Estimated scope:** Medium (5 files)

- [x] **Task 8: Implement Windows platform adapters (`#[cfg(windows)]`)**
  - **Description:** Implementasikan `BatteryProvider` (Win32 `GetSystemPowerStatus` / `CallNtPowerInformation`), `ProcessProvider` (`sysinfo`), dan `Notifier` (`winrt-notification` toast) di bawah `#[cfg(windows)]`.
  - **Acceptance criteria:**
    - [x] Tidak membutuhkan hak Administrator / UAC manifest
    - [x] Nilai sensor yang tidak tersedia dikembalikan sebagai `None` tanpa panic
  - **Verification:**
    - [x] Cross-check kode & compile gate di Linux (`cargo check --workspace --target x86_64-pc-windows-gnu`)
    - [x] Manual check (di Windows 11 HP 14-hc0191TU): cocokkan kapasitas dengan `powercfg /batteryreport`
  - **Dependencies:** Task 7
  - **Files likely touched:** `crates/cif-daemon/src/platform/windows.rs`, `crates/cif-daemon/Cargo.toml`
  - **Estimated scope:** Small (2 files)

- [x] **Task 9: Implement Windows system tray menu & dashboard launcher**
  - **Description:** Tambahkan menu *system tray* (ringkasan % & status AC, tombol buka `cif-dashboard.exe`, snooze 1 jam, ganti bahasa ID/EN cepat, dan keluar) dengan label dwibahasa.
  - **Acceptance criteria:**
    - [x] Klik "Buka Dashboard" menjalankan `cif-dashboard.exe` sebagai proses terpisah (jika belum berjalan)
    - [x] Klik "Keluar" menutup daemon dengan bersih tanpa meninggalkan proses yatim
  - **Verification:**
    - [x] Build succeeds: `cargo check --workspace --target x86_64-pc-windows-gnu`
    - [x] Manual check (di Windows 11): uji buka dashboard, snooze, dan RAM idle ≤ 15 MB
  - **Dependencies:** Task 8
  - **Files likely touched:** `crates/cif-daemon/src/tray.rs`, `crates/cif-daemon/src/main.rs`
  - **Estimated scope:** Small (2 files)

## Checkpoint: Daemon
- [x] Seluruh unit test workspace lulus
- [x] `cif-daemon` siap diuji di Windows 11 HP 14-hc0191TU

---

## Phase 3: On-Demand Dashboard (`dashboard/`) & Release Polish

- [x] **Task 10: Scaffold Tauri v2 + React + TypeScript app & IPC commands**
  - **Description:** Inisialisasi proyek `dashboard/` dengan Tauri v2 + React + TypeScript + Vite. Tambahkan Tauri command Rust untuk membaca `data.db` (read-only) dan membaca/menulis `config.toml`.
  - **Acceptance criteria:**
    - [x] Command IPC: `get_latest_status`, `get_battery_history`, `get_top_apps`, `get_config`, `save_config`
    - [x] Tombol close jendela benar-benar mengakhiri proses Tauri/WebView2 (bukan *hide*)
  - **Verification:**
    - [x] Build succeeds: `cd dashboard && npm run build`
  - **Dependencies:** Tasks 1–6
  - **Files likely touched:** `dashboard/package.json`, `dashboard/src-tauri/Cargo.toml`, `dashboard/src-tauri/src/main.rs`, `dashboard/src-tauri/src/commands.rs`, `dashboard/src-tauri/tauri.conf.json`
  - **Estimated scope:** Medium (5 files)

- [x] **Task 11: Build Dashboard UI components & bilingual ID/EN support**
  - **Description:** Buat tampilan dashboard rapi untuk portofolio: `HealthCard` (%, wear level, kapasitas, status/watt), `HistoryChart` (tren 24 jam / 7 hari), `TopAppsTable` (Top 10 beban aplikasi), dan `SettingsPanel` (ambang min/max, interval polling, toggle bahasa ID/EN).
  - **Acceptance criteria:**
    - [x] Toggle bahasa mengubah seluruh teks UI secara instan dan menyimpan ke `config.toml`
    - [x] Field sensor kosong tampil sebagai `N/A` dengan tampilan rapi (empty/loading/error state)
  - **Verification:**
    - [x] Build succeeds: `cd dashboard && npm run build`
    - [x] Unit tests pass: `cd dashboard && npm test`
    - [x] Manual check (di Windows 11): uji toggle ID ↔ EN dan tampilan empty state di WebView2
  - **Dependencies:** Task 10
  - **Files likely touched:** `dashboard/src/App.tsx`, `dashboard/src/i18n/messages.ts`, `dashboard/src/components/HealthCard.tsx`, `dashboard/src/components/HistoryChart.tsx`, `dashboard/src/components/TopAppsTable.tsx`
  - **Estimated scope:** Medium (5 files)

- [x] **Task 12: Add Settings panel, release docs, & Windows verification checklist**
  - **Description:** Selesaikan `SettingsPanel`, perbarui `README.md` (arsitektur, cara build di Windows 11, screenshot placeholder), dan tambahkan checklist verifikasi manual HP 14-hc0191TU (`powercfg /batteryreport`, RAM ≤ 15 MB, WebView2 exit).
  - **Acceptance criteria:**
    - [x] `README.md` memuat instruksi build & run daemon + dashboard yang akurat
    - [x] Validasi pengaturan di UI selaras dengan validasi `cif-core/src/config.rs`
  - **Verification:**
    - [x] Tests pass: `cargo test --workspace`
    - [x] Build succeeds: `cd dashboard && npm run build`
  - **Dependencies:** Task 11
  - **Files likely touched:** `dashboard/src/components/SettingsPanel.tsx`, `dashboard/src/App.tsx`, `README.md`
  - **Estimated scope:** Small (3 files)

## Checkpoint: Complete
- [x] `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check` lulus
- [x] `cd dashboard && npm test && npm run build` lulus
- [x] Seluruh *Success Criteria* di [SPEC.md](../SPEC.md) diverifikasi langsung di HP 14-hc0191TU Windows 11
