# CiF Battery

Aplikasi Windows 11 berbasis Rust untuk membantu menjaga kesehatan dan penggunaan baterai laptop — dirancang pertama untuk **HP AI 14-hc0191TU** (Intel Core Ultra 5 225U, baterai 41 Wh, RAM 8 GB DDR5), sekaligus proyek portofolio.

## Arsitektur

CiF Battery memakai arsitektur **dua proses terpisah** agar RAM tetap ringan:

1. **`cif-daemon.exe`** (`crates/cif-daemon`) — *system tray daemon* Rust native tanpa WebView, tanpa hak Administrator/UAC.
   - Polling hemat daya (default **60 detik**, tidur via `MsgWaitForMultipleObjectsEx`).
   - **Alarm baterai berulang** dengan *hysteresis* 3% di batas default **min 20% / maks 90%**:
     - Memutar nada dering sistem Windows (`%SystemRoot%\Media\*.wav`, default `Alarm01.wav`) via Win32 `PlaySoundW` **atau** file audio lokal pilihan pengguna (`.wav`, `.mp3`, `.m4a`, `.wma`, `.flac`, `.ogg`) via WinRT `MediaPlayer`.
     - Menampilkan pop up notifikasi Windows Toast persisten dengan tombol **Matikan Alarm**.
     - Alarm & pop up Toast (termasuk daftar Notification Center) berhenti otomatis saat **dimatikan manual** (Toast, *System Tray*, atau banner merah Dashboard) **atau** saat **charger dicabut** (batas maks) / **charger dicolokkan** (batas min) dalam ≤ 0,5 detik.
     - Lengkap dengan toggle **Jeda Notifikasi 1 Jam / Batalkan Jeda**.
   - Peringkat beban aplikasi estimasi berbasis CPU%, RAM, dan disk I/O delta (`sysinfo`).
   - Menyimpan riwayat ke `%LOCALAPPDATA%\CiFBattery\data.db` (SQLite WAL, *pruning* otomatis 30 hari) dan log harian ke `%LOCALAPPDATA%\CiFBattery\logs\`.
   - Dukungan **auto-start Windows** opsional (default mati, lewat `HKCU\...\Run` tanpa Admin).
2. **`cif-dashboard.exe`** (`dashboard/`) — dashboard **Tauri v2 + React + TypeScript** yang dibuka *on-demand* dari *system tray* (*single-instance*).
   - Banner merah **Matikan Alarm** yang muncul otomatis saat alarm berbunyi.
   - Kartu kesehatan baterai (*wear level*, kapasitas desain vs penuh, daya Watt, siklus, ETA).
   - Grafik riwayat baterai SVG ringan (24 jam / 7 hari, *downsampled* 240 titik di sisi Rust) dengan garis batas min/maks & tombol **Ekspor CSV** (`cif-battery-report-{24h|168h}.csv`).
   - Tabel Top 10 aplikasi paling membebani daya.
   - Pengaturan ambang min/maks, interval polling, **pilihan nada dering sistem Windows atau pilih file audio dari File Explorer + tombol Uji Suara / Hentikan**, auto-start Windows (sinkron instan), dan toggle **2 bahasa (Indonesia / Inggris)**.
   - Saat jendela ditutup, proses `cif-dashboard.exe` & WebView2 **keluar sepenuhnya** dari memori (bukan *hide*).

```text
CiF-Battery/
├── crates/cif-core/     # Logika murni (config, alert, health, scoring, SQLite)
├── crates/cif-daemon/   # Daemon system tray + adaptor Win32/WinRT (baterai, alarm, Toast)
├── dashboard/           # Aplikasi Tauri v2 + React + TypeScript (on-demand)
├── docs/intent/         # Statement of Intent yang terkonfirmasi
├── SPEC.md              # Spesifikasi teknis V1
└── tasks/               # Implementation plan & checklist
```

## Build & Pengujian

### 1. Pengujian inti & lint (Linux / Windows)
```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check

cd dashboard
npm install
npm test
npm run build
```

### 2. Build rilis di Windows 11
Prasyarat: Rust stable (`x86_64-pc-windows-msvc`), Node.js 20+, MSVC Build Tools, dan WebView2 Runtime (bawaan Windows 11).

```powershell
# Daemon system tray
cargo build --release -p cif-daemon

# Dashboard Tauri v2
cd dashboard
npm install
npm run tauri build
```

Letakkan `cif-daemon.exe` dan `cif-dashboard.exe` di **folder yang sama** agar menu *"Buka Dashboard"* di *system tray* dan opsi *auto-start* langsung menemukannya.

> Untuk uji cepat tanpa GUI di terminal: `target\release\cif-daemon.exe --once`

## Screenshot

Tampilan asli dari **HP AI 14-hc0191TU (Windows 11)**:

![CiF Battery — Status Kesehatan & Riwayat](docs/screenshots/dashboard-overview.png)

![CiF Battery — Top 10 Aplikasi & Pengaturan](docs/screenshots/dashboard-apps-settings.png)

## Checklist Verifikasi Manual (Windows 11 — HP AI 14-hc0191TU)

- [x] Jalankan `cif-daemon.exe` → tidak ada prompt UAC / Administrator.
- [x] Cek Task Manager → RAM idle `cif-daemon.exe` **≤ 15 MB** dan CPU idle **< 0.5%**.
- [x] Bandingkan kapasitas desain, kapasitas penuh, dan *wear level* terhadap `powercfg /batteryreport` (toleransi ±1–2%).
- [x] Uji ambang notifikasi → alarm & Toast persisten muncul **1 kali** tanpa spam, lalu suara & pop up Toast langsung hilang bersih saat charger dicabut/dicolok atau dimatikan manual.
- [x] Uji menu *system tray*: **Matikan Alarm**, **Buka Dashboard**, **Jeda Notifikasi 1 Jam**, ganti bahasa **ID ↔ EN**, dan **Keluar**.
- [x] Tutup jendela dashboard → pastikan `cif-dashboard.exe` dan proses WebView2 hilang sepenuhnya dari Task Manager.

## Riwayat Perubahan (Changelog)

- **`v0.4.0`** — Pilihan nada dering alarm dari file audio lokal lewat Windows File Explorer (`.wav`, `.mp3`, `.m4a`, `.wma`, `.flac`, `.ogg`) dengan pemutar WinRT `MediaPlayer`, tombol **Pilih File...** & **Hentikan** preview suara di Pengaturan, serta pembaruan dokumentasi.
- **`v0.3.2`** — Pop up notifikasi Toast & Notification Center otomatis ikut hilang saat alarm berhenti (migrasi ke WinRT `ToastNotification` langsung, menghapus 12 crate wrapper/duplikat), perbaikan *race condition* `AlarmState` dengan `Mutex` + `Drop`, reset *latch* segera saat charger berubah, dan polling status alarm otomatis di Dashboard.
- **`v0.3.1`** — Alarm otomatis berhenti dalam ≤ 0,5 detik saat charger dicabut (batas maks) atau dicolokkan (batas min), di samping tombol matikan manual.
- **`v0.3.0`** — Alarm baterai berulang dengan pilihan nada dering sistem Windows (`%SystemRoot%\Media\*.wav`), tombol **Uji Suara**, tombol **Matikan Alarm** pada Toast / *System Tray* / banner merah Dashboard.
- **`v0.2.2`** — Proteksi nilai sentinel `BATTERY_UNKNOWN_CAPACITY` pada fallback persen Windows, *downsampling* grafik 7 hari di Rust (240 titik), hapus 3 command IPC lama yang tidak terpakai, perbaikan urutan simpan `save_config`, dan perekaman proses pada mode `--once`.
- **`v0.2.1`** — Perbaikan 13 temuan audit (sinkronisasi *auto-start* instan, 1 koneksi SQLite per refresh snapshot, *single-instance mutex* dashboard, validasi integer ketat, suffix rentang pada file CSV, dan proteksi draft saat ganti bahasa).
- **`v0.2.0`** — Toggle **Batalkan Jeda Notifikasi**, opsi **auto-start Windows** (`HKCU\...\Run`), **Ekspor CSV**, dan auto-publish GitHub Release via GitHub Actions.
- **`v0.1.0`** — Rilis V1 inti: `cif-daemon` (*system tray* + sensor Win32/IOCTL + Toast + SQLite WAL 30 hari) dan `cif-dashboard` (Tauri v2 + React, dwibahasa ID/EN).

## Batasan yang Diketahui

- Tidak melakukan *hard-cap* / pemutusan arus charger otomatis lewat BIOS/EC HP (HP seri consumer tidak membuka API resmi di Windows).
- Sensor `cycle_count` atau `rate_mw` yang tidak diekspos firmware akan tampil sebagai `N/A` tanpa crash.
- Skor beban aplikasi adalah estimasi non-Admin (CPU + disk I/O + RAM), bukan pengukuran Watt per-aplikasi tingkat kernel/ETW.
- Jika file audio lokal pilihan pengguna dipindahkan atau dihapus, alarm otomatis jatuh balik ke nada dering bawaan Windows (`Alarm01.wav` / `SystemExclamation`).

## Dokumentasi

- [Statement of Intent](docs/intent/windows-battery-manager.md)
- [Spesifikasi V1](SPEC.md)
- [Implementation Plan](tasks/plan.md) & [Task List](tasks/todo.md)
