# Statement of Intent: Windows Battery Manager

- **Status:** Confirmed
- **Tanggal:** 2026-12-28
- **Target Perangkat:** HP AI 14-hc0191TU (Windows 11 Home, Intel Core Ultra 5 225U, baterai 41 Wh, RAM 8 GB DDR5)

## Intent yang Terkonfirmasi

- **Outcome:** Aplikasi Windows 11 dengan arsitektur *hybrid* (**daemon Rust ringan di *system tray*** + **dashboard UI *on-demand*** yang prosesnya benar-benar keluar saat ditutup) untuk mengingatkan batas baterai **min 20% / maks 90%**, memantau kesehatan baterai (*wear level*, kapasitas desain vs penuh, status daya/watt), dan menampilkan peringkat aplikasi paling boros daya.
- **User:** Pengguna pribadi untuk pemakaian harian di **HP AI 14-hc0191TU**, sekaligus sebagai proyek **portofolio**.
- **Why now:** Laptop HP seri consumer tidak menyediakan kontrol *charge limit* bawaan yang mudah diakses di Windows 11, sementara baterai 41 Wh perlu dijaga agar awet tanpa mengorbankan RAM 8 GB.
- **Success:** Daemon berjalan senyap di *system tray* (tanpa hak Administrator, hemat RAM/CPU), notifikasi muncul konsisten di **20%** (colok charger) & **90%** (cabut charger), serta dashboard *on-demand* menyajikan riwayat kesehatan baterai dan peringkat beban aplikasi secara rapi.
- **Constraint:** Ringan di **RAM 8 GB DDR5**, berjalan tanpa UAC/Administrator, UI benar-benar *exit* dari memori saat ditutup (bukan sekadar *hide*), dan ambang 20%–90% bisa disesuaikan di pengaturan nanti.
- **Out of scope:** *Hard-cap* / pemutusan arus charging otomatis lewat BIOS/EC/driver khusus HP, pengukuran Watt per-aplikasi berbasis ETW/kernel (yang butuh Admin), dukungan khusus semua merek laptop di V1, serta fitur cloud/login online.

## Langkah Berikutnya

- Lanjut ke `spec-driven-development` untuk menyusun spesifikasi teknis V1 lengkap (pilihan stack UI pendamping Rust, struktur data riwayat, API Windows yang digunakan, dan *acceptance criteria*).
- Setelah spesifikasi selesai, lanjut ke `planning-and-task-breakdown` untuk memecahnya menjadi tugas-tugas kecil yang dapat diverifikasi.
