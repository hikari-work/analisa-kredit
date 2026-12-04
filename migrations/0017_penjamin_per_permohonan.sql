
CREATE TABLE debitur_pendamping (
    debitur_cif     CHAR(16) NOT NULL REFERENCES debitur(cif) ON DELETE CASCADE,
    pendamping_cif  CHAR(16) NOT NULL REFERENCES debitur(cif) ON DELETE RESTRICT,
    created_by      UUID,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (debitur_cif, pendamping_cif),
    CONSTRAINT debitur_pendamping_bukan_diri CHECK (debitur_cif <> pendamping_cif)
);
CREATE INDEX debitur_pendamping_cif_idx ON debitur_pendamping(pendamping_cif);
CREATE TRIGGER trg_debitur_pendamping_updated_at
    BEFORE UPDATE ON debitur_pendamping FOR EACH ROW EXECUTE FUNCTION set_updated_at();

INSERT INTO debitur_pendamping (debitur_cif, pendamping_cif, created_by, created_at)
SELECT debitur_cif, relasi_cif, created_by, created_at
  FROM debitur_relasi
 WHERE jenis_relasi = 'PENDAMPING'
ON CONFLICT (debitur_cif, pendamping_cif) DO NOTHING;

CREATE TABLE permohonan_penjamin (
    id_kredit      TEXT NOT NULL REFERENCES permohonan_kredit(id_kredit) ON DELETE CASCADE,
    cif_penjamin   CHAR(16) NOT NULL REFERENCES debitur(cif) ON DELETE RESTRICT,
    nilai_jaminan  NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (nilai_jaminan >= 0),
    created_by     UUID,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (id_kredit, cif_penjamin)
);
CREATE INDEX permohonan_penjamin_cif_idx ON permohonan_penjamin(cif_penjamin);
CREATE TRIGGER trg_permohonan_penjamin_updated_at
    BEFORE UPDATE ON permohonan_penjamin FOR EACH ROW EXECUTE FUNCTION set_updated_at();

INSERT INTO permohonan_penjamin (
    id_kredit, cif_penjamin, nilai_jaminan, created_by, created_at
)
SELECT k.id_kredit, r.relasi_cif, r.nilai_jaminan, r.created_by, r.created_at
  FROM debitur_relasi r
  JOIN permohonan_kredit k ON k.cif = r.debitur_cif AND k.deleted_at IS NULL
 WHERE r.jenis_relasi = 'PENJAMIN'
   AND k.cif <> r.relasi_cif
ON CONFLICT (id_kredit, cif_penjamin) DO NOTHING;

DROP TABLE debitur_relasi;
