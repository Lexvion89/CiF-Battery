# CiF Battery

Aplikasi Windows 11 berbasis Rust untuk membantu menjaga kesehatan dan penggunaan baterai laptop (dirancang pertama untuk **HP AI 14-hc0191TU**, Intel Core Ultra 5 225U, baterai 41 Wh, RAM 8 GB DDR5).

## Arsitektur Singkat

- **Daemon Rust ringan di system tray** — memantau status baterai, mengirim notifikasi batas pengisian **min 20% / maks 90%**, dan mencatat riwayat secara lokal tanpa hak Administrator.
- **Dashboard UI on-demand** — dibuka saat diperlukan untuk melihat *wear level*, kapasitas desain vs penuh, status daya/watt, serta peringkat aplikasi paling boros daya; proses UI benar-benar keluar saat ditutup agar RAM tetap hemat.

## Dokumentasi

- [Statement of Intent](docs/intent/windows-battery-manager.md)

## Status

Tahap awal: **Intent terkonfirmasi**. Langkah berikutnya adalah menyusun spesifikasi teknis V1 (`spec-driven-development`).
