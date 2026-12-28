# CiF Battery

Aplikasi Windows 11 berbasis Rust untuk membantu menjaga kesehatan dan penggunaan baterai laptop — dirancang pertama untuk **HP AI 14-hc0191TU** (Intel Core Ultra 5 225U, baterai 41 Wh, RAM 8 GB DDR5), sekaligus proyek portofolio.

## Arsitektur

CiF Battery memakai arsitektur **dua proses terpisah** agar RAM tetap ringan:

1. **`cif-daemon.exe`** (`crates/cif-daemon`) — *system tray daemon* Rust native tanpa WebView, tanpa hak Administrator/UAC.
   - Polling hemat daya (default **60 detik**, tidur via `MsgWaitForMultipleObjectsEx`).
   - Notifikasi Windows Toast anti-spam dengan *hysteresis* 3% di batas default **min 20% / maks 90%**, lengkap dengan toggle **Jeda 1 Jam / Batalkan Jeda**.
   - Peringkat beban aplikasi estimasi berbasis CPU%, RAM, dan disk I/O delta (`sysinfo`).
   - Menyimpan riwayat ke `%LOCALAPPDATA%\CiFBattery\data.db` (SQLite WAL, *pruning* otomatis 30 hari) dan log harian ke `%LOCALAPPDATA%\CiFBattery\logs\`.
   - Dukungan **auto-start Windows** opsional (default mati, lewat `HKCU\...\Run` tanpa Admin).
2. **`cif-dashboard.exe`** (`dashboard/`) — dashboard **Tauri v2 + React + TypeScript** yang dibuka *on-demand* dari *system tray*.
   - Menampilkan kartu kesehatan baterai (*wear level*, kapasitas desain vs penuh, daya Watt, siklus, ETA).
   - Grafik riwayat baterai SVG ringan (24 jam / 7 hari) dengan garis batas min/maks & tombol **Ekspor CSV**.
   - Tabel Top 10 aplikasi paling membebani daya.
   - Pengaturan ambang min/maks, interval polling, auto-start Windows, dan toggle **2 bahasa (Indonesia / Inggris)**.
   - Saat jendela ditutup, proses `cif-dashboard.exe` & WebView2 **keluar sepenuhnya** dari memori (bukan *hide*).

```text
CiF-Battery/
├── crates/cif-core/     # Logika murni (config, alert, health, scoring, SQLite)
├── crates/cif-daemon/   # Daemon system tray + adaptor Win32/Toast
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

Letakkan `cif-daemon.exe` dan `cif-dashboard.exe` di **folder yang sama** agar menu *"Buka Dashboard"* di *system tray* langsung menemukannya.

> Untuk uji cepat tanpa GUI di terminal: `target\release\cif-daemon.exe --once`

## Screenshot

Tampilan asli dari **HP AI 14-hc0191TU (Windows 11)**:

![CiF Battery — Status Kesehatan & Riwayat](docs/screenshots/dashboard-overview.png)

![CiF Battery — Top 10 Aplikasi & Pengaturan](docs/screenshots/dashboard-apps-settings.png)

## Checklist Verifikasi Manual (Windows 11 — HP AI 14-hc0191TU)

- [x] Jalankan `cif-daemon.exe` → tidak ada prompt UAC / Administrator.
- [x] Cek Task Manager → RAM idle `cif-daemon.exe` **≤ 15 MB** dan CPU idle **< 0.5%**.
- [x] Bandingkan kapasitas desain, kapasitas penuh, dan *wear level* terhadap `powercfg /batteryreport` (toleransi ±1–2%).
- [x] Uji sementara ambang notifikasi (mis. set `max_percent` ke persen saat ini) → toast muncul **1 kali** tanpa spam.
- [x] Uji menu *system tray*: **Buka Dashboard**, **Jeda Notifikasi 1 Jam**, ganti bahasa **ID ↔ EN**, dan **Keluar**.
- [x] Tutup jendela dashboard → pastikan `cif-dashboard.exe` dan proses WebView2 hilang sepenuhnya dari Task Manager.

## Batasan yang Diketahui

- Tidak melakukan *hard-cap* / pemutusan arus charger otomatis lewat BIOS/EC HP (HP seri consumer tidak membuka API resmi di Windows).
- Sensor `cycle_count` atau `rate_mw` yang tidak diekspos firmware akan tampil sebagai `N/A` tanpa crash.
- Skor beban aplikasi adalah estimasi non-Admin (CPU + disk I/O + RAM), bukan pengukuran Watt per-aplikasi tingkat kernel/ETW.

## Dokumentasi

- [Statement of Intent](docs/intent/windows-battery-manager.md)
- [Spesifikasi V1](SPEC.md)
- [Implementation Plan](tasks/plan.md) & [Task List](tasks/todo.md)
