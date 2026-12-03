# Tutorial: Menjalankan Layanan Personal SDLC Tracker

**Scope:** panduan operasional untuk menjalankan, memverifikasi, dan menghentikan layanan Phase 1 (backend Rust + frontend React) di macOS. Bukan desain — semua keputusan teknis ada di dokumen lain.
**Related:** `README.md` (how to run ringkas), `RUST_BEGINNER_GUIDE.md` (apa artinya kodenya), `SECURITY_AND_RISK.md` (perilaku DB/lock).

## Ringkasan cepat

| Komponen | Alamat | Perintah |
|---|---|---|
| Backend (Rust/Axum) | `http://127.0.0.1:3000` | `cd backend && cargo run` |
| Frontend (Vite dev) | `http://localhost:5173` | `cd frontend && npm run dev` |
| Database | `backend/data/sdlc-tracker.sqlite` | dibuat + di-migrate otomatis saat backend start |
| Frontend production build | `http://localhost:4173` | `cd frontend && npm run preview` |

---

## 1. Persiapan (satu kali)

```bash
# dari folder proyek (~/Desktop/Projects/Personal SDLC Tracker)
rustc --version   # butuh Rust stable (termasuk cargo)
node --version    # butuh Node.js + npm
```

Instal dependensi frontend sekali:

```bash
cd frontend
npm install       # membuat node_modules/ + memverifikasi package-lock.json
```

Tidak ada langkah setup backend — `cargo run` otomatis mendownload/kompilasi dependensi di percobaan pertama (butuh beberapa menit, normal).

## 2. Menjalankan backend

Buka **Terminal 1**:

```bash
cd backend
cargo run
```

Baris yang harus kamu lihat (artinya semua sukses):

```
  2026-... INFO starting Personal SDLC Tracker backend
  2026-... INFO database ready at data/sdlc-tracker.sqlite (migrations applied)
  2026-... INFO listening on http://127.0.0.1:3000
```

Catatan:
- Jalankan **dari folder `backend/`** — migration dibaca dari direktori kerja (lihat Troubleshooting T-04 kalau lupa).
- Startup pertama membuat `backend/data/` + file SQLite (termasuk `*-wal`/`*-shm` — itu normal, bagian dari WAL mode).
- Hentikan dengan `Ctrl+C` (drain graceful + WAL checkpoint, SRS NFR-014).
- Logging verbose: `RUST_LOG=debug cargo run`.

Verifikasi tanpa browser:

```bash
curl http://127.0.0.1:3000/api/health
# {"success":true,"message":"Personal SDLC Tracker API is running"}
curl http://127.0.0.1:3000/api/config
# {"app_version":"0.1.0","bind":"127.0.0.1:3000",...}
```

## 3. Menjalankan frontend

Buka **Terminal 2** (biarkan backend tetap jalan):

```bash
cd frontend
npm run dev
```

Vite menampilkan URL dev. Buka **http://localhost:5173** di browser (browser apa pun; Firefox sesuai kebiasaan gw).

Yang harus terlihat di halaman Dashboard:

- Sidebar: Dashboard / Projects / Tasks / Settings.
- Kartu **Backend connection**: badge hijau **Connected** + pesan backend.
  - Kalau badge merah **Disconnected** → backend belum jalan, port salah, atau CORS (lihat T-02).
- Halaman Settings: tabel *Storage information* berisi path DB & limit upload (data live dari backend).

Frontend membaca base URL backend dari `frontend/.env` → `VITE_API_BASE=http://127.0.0.1:3000`. Kalau ganti port backend, ubah `.env` **lalu restart `npm run dev`** (variabel env dibaca saat build/dev server start, tidak hot-reload).

## 4. Alur kerja harian (dua terminal)

1. `cd backend && cargo run` → tunggu `listening on http://127.0.0.1:3000`.
2. `cd frontend && npm run dev` → buka http://localhost:5173.
3. Selesai kerja: `Ctrl+C` di Terminal 2, lalu `Ctrl+C` di Terminal 1 (urutan tidak kritis, tapi frontend lebih dulu membuat indikator Disconnected terlihat sejenak sebelum backend mati).

## 5. Mode produksi (tanpa Vite)

```bash
cd frontend
npm run build      # type-check + bundle ke dist/
npm run preview    # serve hasil build di http://localhost:4173
```

Backend tetap jalan seperti biasa; CORS sudah mengizinkan origin `localhost:4173` juga.

## 6. Cek kesehatan cepat

```bash
# satu perintah: backend up?
curl -s http://127.0.0.1:3000/api/health | grep -o '"success":true' && echo OK
```

Dashboard punya indikator sendiri (poll tiap 15 detik + tombol Retry) — kalau backend start ulang, badge hijau kembali tanpa reload.

## 7. Troubleshooting

**T-01 · `address already in use` saat `cargo run`**
Port 3000 dipakai proses lain (atau backend lama belum mati). Cari & hentikan:
```bash
lsof -i :3000            # lihat PID
kill <PID>               # atau: pkill -f sdlc-tracker
```
Lalu ulangi `cargo run`. (Pilihan port 3000 = deviasi D-01 dari dokumen beku.)

**T-02 · Dashboard badge Disconnected**
Urut dari yang paling sering:
1. Backend belum jalan → Terminal 1 harus ada baris `listening on`.
2. Salah port di `.env` → cek `VITE_API_BASE`, restart dev server.
3. Uji langsung: `curl http://127.0.0.1:3000/api/health`. Kalau curl OK tapi browser tetap merah → CORS/origin (buka DevTools → Network, lihat error CORS).

**T-03 · Vite tidak mau start di :5173**
```bash
lsof -i :5173            # siapa yang menduduki port
```
Bunuh prosesnya, atau set port lain di `vite.config.ts` (`server.port`) — tapi kalau pindah, ingat CORS backend hanya mengizinkan `5173`/`4173` (perlu ubah konstanta di `backend/src/routes.rs`).

**T-04 · Backend error `cannot read ./migrations` / `Configuration` error**
`Migrator` membaca folder `migrations/` relatif dari **direktori kerja**. Pastikan start dari `backend/`:
```bash
cd backend && cargo run
```

**T-05 · Error `database is locked` saat backend start**
Ada handle lain membuka DB (mis. kamu buka file `.sqlite` di SQLite GUI/editor). Tutup aplikasi tersebut. Backend juga sudah set `busy_timeout=5000` — lock sesaat (≤5 dtk) akan lewat otomatis; yang bermasalah hanya handle yang dibiarkan terbuka (SRS E-12).

**T-06 · Mau reset data (development only!)**
Berhenti dulu, lalu:
```bash
cd backend
rm -f data/sdlc-tracker.sqlite data/sdlc-tracker.sqlite-wal data/sdlc-tracker.sqlite-shm
cargo run               # schema dibuat ulang dari migration
```
File backup/restoration resmi menunggu Phase 6 (SRS FR-013); sampai saat itu, hapus manual seperti di atas hanya untuk data dev.

**T-07 · Frontend berubah tapi tidak muncul di browser**
Biasanya cuma cache: hard-refresh (⌘⇧R). Kalau error compile, baca Terminal 2 — Vite menampilkan pesan TS/Rollup langsung.

---

## 8. Ceklis "satu baris"

| Simptom | Solusi |
|---|---|
| Port 3000 sibuk | `lsof -i :3000` → kill → `cargo run` |
| Badge Disconnected | cek `curl /api/health`, `.env`, CORS |
| Error migrations | run dari `backend/` |
| `database is locked` | tutup app lain yang buka DB |
| Reset data dev | stop → hapus 3 file sqlite → start |
| Env tak ter-apply | restart `npm run dev` |
