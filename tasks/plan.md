# Implementation Plan: CiF Battery — V1

Source spec: [SPEC.md](../SPEC.md)

## Overview

Membangun **CiF Battery V1** sebagai aplikasi Windows 11 dua-proses untuk menjaga kesehatan baterai **HP AI 14-hc0191TU** (41 Wh, RAM 8 GB DDR5) sekaligus portofolio:
1. **`cif-daemon`** — binary Rust native ringan di *system tray* (polling default 60 detik, tanpa Admin/UAC, notifikasi toast hysteresis 20%–90%, logging ke SQLite lokal).
2. **`cif-dashboard`** — aplikasi Tauri v2 + React + TypeScript *on-demand* yang membaca SQLite & `config.toml`, mendukung **2 bahasa (ID & EN)**, dan benar-benar keluar dari memori saat ditutup.

## Architecture Decisions

- **Workspace Rust modular (`cif-core` + `cif-daemon`):** Logika murni (state machine alert, kalkulasi *wear level*, skor beban proses, konfigurasi, SQLite storage) dipisah di `cif-core` lewat trait (`BatteryProvider`, `ProcessProvider`, `Notifier`) agar bisa di-unit-test di Linux maupun Windows.
- **SQLite lokal (`rusqlite` bundled):** Satu file `%LOCALAPPDATA%\CiFBattery\data.db` dengan pruning otomatis 30 hari. Daemon menulis (read-write, WAL mode agar aman dibaca bersamaan); dashboard membuka read-only.
- **Konfigurasi TOML tunggal:** `%LOCALAPPDATA%\CiFBattery\config.toml` menyimpan `min_percent` (20), `max_percent` (90), `poll_interval_secs` (60), dan `language` (`"id"` | `"en"`).
- **Zero-resident dashboard:** `cif-daemon` memicu `cif-dashboard.exe` sebagai child process terpisah; tombol close jendela dashboard mengakhiri proses Tauri/WebView2 sepenuhnya.

## Dependency Graph

```text
Task 1: Cargo workspace & model/traits (cif-core)
  ├── Task 2: Config & i18n messages (cif-core)
  ├── Task 3: Alert hysteresis state machine (cif-core)
  ├── Task 4: Health & ETA calculator (cif-core)
  ├── Task 5: App load scoring (cif-core)
  └── Task 6: SQLite storage & 30-day pruning (cif-core)
        │
        ▼
  Task 7: Daemon polling loop & mock platform (cif-daemon)
  Task 8: Windows platform adapters (Win32 battery, sysinfo, toast)
  Task 9: System tray menu & dashboard launcher (cif-daemon)
        │
        ▼
  Task 10: Tauri v2 dashboard scaffold + IPC commands (read SQLite / config)
  Task 11: Dashboard UI (HealthCard, HistoryChart, TopAppsTable, Settings + ID/EN toggle)
  Task 12: Integration checklist, README update & Windows release build config
```

## Task List

### Phase 1: Foundation (`cif-core`)
- Task 1: Scaffold Cargo workspace, `model.rs`, and platform `traits.rs`
- Task 2: Implement `config.rs` (defaults 20%/90%/60s/`id|en`, validation, safe fallback)
- Task 3: Implement `alert.rs` (hysteresis state machine + snooze + localized messages)
- Task 4: Implement `health.rs` (wear level, capacity formatting, ETA calculation)
- Task 5: Implement `scoring.rs` (deterministic CPU/RAM/disk load ranking without Admin)
- Task 6: Implement `storage.rs` (SQLite WAL schema, insert/query, 30-day pruning)

### Checkpoint: Foundation
- `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check` lulus semua.

### Phase 2: Daemon (`cif-daemon`)
- Task 7: Implement polling loop, logging (`tracing`), & mock platform (testable on Linux)
- Task 8: Implement Windows platform adapters (`#[cfg(windows)]`: Win32 battery API, toast notification, `sysinfo` snapshot)
- Task 9: Implement system tray menu (ringkasan %, snooze, buka dashboard, keluar)

### Checkpoint: Daemon
- Daemon berjalan dengan mock di Linux (dry-run) dan siap di-build & diverifikasi di Windows 11.

### Phase 3: On-Demand Dashboard (`dashboard/`) & Packaging
- Task 10: Scaffold Tauri v2 + React + TypeScript app & Rust IPC commands (read-only SQLite + config read/write)
- Task 11: Build dashboard UI components (`HealthCard`, `HistoryChart`, `TopAppsTable`, `Settings`) dengan toggle bahasa ID/EN
- Task 12: Update `README.md`, panduan uji Windows 11 (`powercfg /batteryreport`), dan konfigurasi release build

### Checkpoint: Complete
- Seluruh unit test Rust & build frontend lulus, semua *acceptance criteria* di [SPEC.md](../SPEC.md) terpenuhi.

## Risks and Mitigations

| Risk | Impact | Mitigation |
|------|--------|------------|
| Firmware HP 14-hc0191TU tidak mengekspos `cycle_count` atau `rate_mw` | Med | Field bertipe `Option<_>`, UI menampilkan `N/A` tanpa crash |
| WebView2 tertinggal di RAM 8 GB saat dashboard ditutup | High | Pisahkan proses `cif-dashboard.exe` & pastikan close handler memanggil exit penuh |
| SQLite lock saat daemon menulis & dashboard membaca bersamaan | Med | Aktifkan `PRAGMA journal_mode=WAL;` dan `busy_timeout`, dashboard buka read-only |
| Pengembangan di Linux tidak bisa langsung menguji Win32 API / toast | Med | Trait abstraction + mock provider di Linux; verifikasi akhir checklist manual di HP 14-hc0191TU Windows 11 |

## Open Questions

Tidak ada. Siap direview sebelum memulai Task 1.
