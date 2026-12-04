# Analisa Kredit

Rust + Axum + SQLx + PostgreSQL backend, SPA Vue 3 + Bun frontend. Implementasi
`SPEC/API.md` (117 endpoint), `SPEC/DB-DESIGN.md` (13 migrasi, 66 tabel), `SPEC/UI-LAYOUT.md`.

## Jalankan

```bash
docker compose up -d db minio    # Postgres :5433, MinIO S3 :9000 (console :9001)
cp .env.example .env             # isi JWT_SECRET >= 32 byte + BOOTSTRAP_ADMIN_PASSWORD
cargo run                        # migrasi + seed otomatis, API di :8080

cd web && bun install && bun run dev   # SPA di :5173, proxy /api ke :8080
```

Dev memakai MinIO sebagai S3: console di http://localhost:9001, kredensial dev dari
`S3_ACCESS_KEY`/`S3_SECRET_KEY` (default `minioadmin`/`minioadmin123`). Semua berkas biner
(foto, berkas komite) disimpan sebagai objek S3; `S3_ENDPOINT`, `S3_REGION`, `S3_BUCKET`
mengatur tujuan. Bucket dibuat otomatis saat API start.

Produksi: `bun run build` lalu `docker compose up --build` (API menyajikan `web/dist`).

## Verifikasi

```bash
cargo test                                  # unit test
SMOKE_PASS=<admin-password> scripts/auth-smoke.sh
SMOKE_PASS=<admin-password> scripts/e2e-smoke.sh   # siklus kredit penuh, E2E PASS
```

`e2e-smoke.sh` menghapus data transaksional dev sebelum jalan (`E2E_RESET=0` untuk melewati).
Butuh user `ao1`, `analis1`, `kacab1` (password sama dengan admin) — lihat seed di skrip.

## Struktur

```
src/modules/    satu folder per domain API (auth/, agunan/, ...; mod.rs = router + tests)
src/shared/     helper lintas domain (audit, money, pagination, pdf, storage)
src/            wiring + infrastruktur (app, config, error, lib, main, state)
migrations/     0001..0017, seed ref + opsi + 35 laporan
web/src/lib/    api.js (refresh single-flight), router, session, format
web/src/routes/ satu folder per modul layar
```

## Model penjamin / pendamping

Penjamin dan pendamping bukan entitas terpisah. Keduanya adalah debitur dengan CIF sendiri.
Pendamping disimpan sebagai relasi CIF ke CIF di `debitur_pendamping`. Penjamin disimpan
per permohonan di `permohonan_penjamin(id_kredit, cif_penjamin, nilai_jaminan)`, sehingga
penjamin bisa berbeda antar permohonan kredit.

## Penyimpangan yang diketahui

- PDF memakai writer internal (`src/shared/pdf.rs`), bukan Typst. Ganti saat template Typst ada.
- Wilayah (`ref_provinsi`..`ref_desa`) hanya berisi contoh; impor CSV wilayah lengkap belum ada.
- Rate limit in-memory satu instance; pindah ke Redis sebelum scale-out.
- `ref_sektor_ekonomi` hanya 1 baris yang terbukti dari SPEC.
