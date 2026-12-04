CREATE TABLE debitur_relasi (
    debitur_cif    CHAR(16) NOT NULL REFERENCES debitur(cif) ON DELETE CASCADE,
    relasi_cif     CHAR(16) NOT NULL REFERENCES debitur(cif) ON DELETE RESTRICT,
    jenis_relasi   TEXT NOT NULL CHECK (jenis_relasi IN ('PENJAMIN', 'PENDAMPING')),
    nilai_jaminan  NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (nilai_jaminan >= 0),
    created_by     UUID,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (debitur_cif, relasi_cif),
    CONSTRAINT debitur_relasi_bukan_diri CHECK (debitur_cif <> relasi_cif),
    CONSTRAINT debitur_relasi_pendamping_tanpa_nilai CHECK
        (jenis_relasi <> 'PENDAMPING' OR nilai_jaminan = 0)
);
CREATE INDEX debitur_relasi_relasi_idx ON debitur_relasi(relasi_cif, jenis_relasi);
CREATE TRIGGER trg_debitur_relasi_updated_at
    BEFORE UPDATE ON debitur_relasi FOR EACH ROW EXECUTE FUNCTION set_updated_at();

INSERT INTO debitur (
    cif, nama_sesuai_id, tempat_lahir, tanggal_lahir, umur, jenis_kelamin,
    status_perkawinan, pekerjaan, detail_pekerjaan, alamat, rt, rw,
    kode_provinsi, kode_kabupaten, kode_kecamatan, kode_desa, updated_by
)
SELECT p.id_penjamin, p.nama_sesuai_id, p.tempat_lahir, p.tanggal_lahir,
       GREATEST(0, floor((CURRENT_DATE - p.tanggal_lahir) / 365.25))::smallint,
       p.jenis_kelamin, p.status_perkawinan, p.pekerjaan, p.detail_pekerjaan,
       p.alamat, p.rt, p.rw, p.kode_provinsi, p.kode_kabupaten,
       p.kode_kecamatan, p.kode_desa, p.updated_by
  FROM penjamin p
ON CONFLICT (cif) DO NOTHING;

INSERT INTO debitur (
    cif, nama_sesuai_id, tempat_lahir, tanggal_lahir, umur,
    pekerjaan, detail_pekerjaan, alamat, rt, rw,
    kode_provinsi, kode_kabupaten, kode_kecamatan, kode_desa, updated_by
)
SELECT pp.id_pasangan, pp.nama_sesuai_id, pp.tempat_lahir, pp.tanggal_lahir,
       GREATEST(0, floor((CURRENT_DATE - pp.tanggal_lahir) / 365.25))::smallint,
       pp.pekerjaan, pp.detail_pekerjaan, pp.alamat, pp.rt, pp.rw,
       pp.kode_provinsi, pp.kode_kabupaten, pp.kode_kecamatan, pp.kode_desa,
       pp.updated_by
  FROM penjamin_pasangan pp
 WHERE pp.id_penjamin <> pp.id_pasangan
ON CONFLICT (cif) DO NOTHING;

INSERT INTO debitur_relasi (
    debitur_cif, relasi_cif, jenis_relasi, nilai_jaminan, created_by, created_at
)
SELECT k.cif, pp.id_penjamin,
       CASE pp.peran WHEN 'PASANGAN_PENJAMIN' THEN 'PENDAMPING' ELSE 'PENJAMIN' END,
       CASE pp.peran WHEN 'PASANGAN_PENJAMIN' THEN 0 ELSE pp.nilai_jaminan END,
       pp.created_by, pp.created_at
  FROM permohonan_penjamin pp
  JOIN permohonan_kredit k ON k.id_kredit = pp.id_kredit
 WHERE k.cif <> pp.id_penjamin
ON CONFLICT (debitur_cif, relasi_cif) DO NOTHING;

INSERT INTO debitur_pasangan (
    debitur_cif, pasangan_cif, status_pasangan, nomor_akta_perkawinan,
    created_at, updated_at
)
SELECT pp.id_penjamin, pp.id_pasangan, pp.status_pasangan,
       pp.nomor_akta_perkawinan, pp.created_at, pp.updated_at
  FROM penjamin_pasangan pp
 WHERE pp.id_penjamin <> pp.id_pasangan
ON CONFLICT (debitur_cif, pasangan_cif) DO NOTHING;

ALTER TABLE agunan_kredit
    DROP CONSTRAINT IF EXISTS agunan_kredit_id_penjamin_fkey;
ALTER TABLE agunan_kredit
    ADD CONSTRAINT agunan_kredit_id_penjamin_fkey
    FOREIGN KEY (id_penjamin) REFERENCES debitur(cif) ON DELETE RESTRICT;

DROP TABLE permohonan_penjamin;
DROP TABLE penjamin_pasangan;
DROP TABLE penjamin;

ALTER TABLE debitur_pasangan DROP CONSTRAINT IF EXISTS debitur_pasangan_jenis;
ALTER TABLE debitur_pasangan DROP COLUMN IF EXISTS jenis_relasi;
