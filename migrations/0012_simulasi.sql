CREATE TABLE simulasi (
  id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  cif               CHAR(16) NULL REFERENCES debitur(cif) ON DELETE SET NULL,
  jumlah_kredit     NUMERIC(18,2) NOT NULL CHECK (jumlah_kredit > 0),
  jangka_waktu      SMALLINT NOT NULL CHECK (jangka_waktu BETWEEN 1 AND 600),
  suku_bunga        NUMERIC(6,4) NOT NULL CHECK (suku_bunga >= 0 AND suku_bunga < 100),
  sistem_angsuran   TEXT NOT NULL CHECK (sistem_angsuran IN
                      ('anuitas','bt','efektif','flat','rc')),
  tanggal_realisasi DATE NOT NULL,
  dibuat_oleh       UUID NOT NULL REFERENCES pengguna(id),
  hasil             JSONB CHECK (hasil IS NULL OR jsonb_typeof(hasil) = 'array'),
  created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
  deleted_at        TIMESTAMPTZ
);
CREATE INDEX simulasi_dibuat_oleh_idx ON simulasi (dibuat_oleh, created_at DESC)
    WHERE deleted_at IS NULL;
CREATE INDEX simulasi_created_idx     ON simulasi (created_at DESC)
    WHERE deleted_at IS NULL;
CREATE TRIGGER trg_simulasi_updated_at
BEFORE UPDATE ON simulasi
FOR EACH ROW EXECUTE FUNCTION set_updated_at();
