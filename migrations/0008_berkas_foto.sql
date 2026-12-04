CREATE TABLE berkas (
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  entitas     TEXT NOT NULL,
  entitas_id  TEXT NOT NULL,
  kategori    TEXT NOT NULL CHECK (kategori IN ('DOKUMEN','FOTO','LAINNYA')),
  keterangan  TEXT,
  nama_asli   TEXT NOT NULL,
  path        TEXT NOT NULL,
  mime        TEXT NOT NULL,
  ukuran      BIGINT NOT NULL CHECK (ukuran > 0 AND ukuran <= 10485760),
  sha256      TEXT NOT NULL,
  diunggah_oleh UUID REFERENCES pengguna(id) ON DELETE SET NULL,
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
  deleted_at  TIMESTAMPTZ
);
CREATE INDEX berkas_entitas_idx ON berkas(entitas, entitas_id) WHERE deleted_at IS NULL;
CREATE INDEX berkas_sha256_idx  ON berkas(sha256);

CREATE TABLE foto (
    id              BIGSERIAL PRIMARY KEY,
    entitas         TEXT NOT NULL CHECK (entitas IN ('DEBITUR','KREDIT','AGUNAN')),
    entitas_id      TEXT NOT NULL,
    kategori        TEXT NOT NULL CHECK (kategori IN ('RUMAH','USAHA','SURVEI','REALISASI','AGUNAN')),
    jenis_usaha     SMALLINT,
    id_kredit       TEXT,
    path            TEXT NOT NULL,
    mime            TEXT NOT NULL,
    size_bytes      BIGINT NOT NULL,
    keterangan      TEXT NOT NULL,
    kesimpulan      TEXT,
    lokasi          TEXT,
    latitude        NUMERIC(10,7),
    longitude       NUMERIC(10,7),
    urutan          INTEGER NOT NULL DEFAULT 1,
    legacy_id       BIGINT,
    legacy_path     TEXT,
    created_by      UUID NOT NULL REFERENCES pengguna(id),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at      TIMESTAMPTZ,
    deleted_by      UUID REFERENCES pengguna(id),

    CONSTRAINT foto_entitas_id_len CHECK (char_length(entitas_id) BETWEEN 1 AND 64),
    CONSTRAINT foto_path_prefix    CHECK (path LIKE '/data/uploads/%'),
    CONSTRAINT foto_mime_allowed   CHECK (mime IN ('image/jpeg','image/png','application/pdf')),
    CONSTRAINT foto_size_limit     CHECK (size_bytes > 0 AND size_bytes <= 10485760),
    CONSTRAINT foto_keterangan_len CHECK (char_length(keterangan) BETWEEN 1 AND 255),
    CONSTRAINT foto_jenis_usaha_range CHECK (jenis_usaha IS NULL OR jenis_usaha BETWEEN 1 AND 10),
    CONSTRAINT foto_lat_range      CHECK (latitude  IS NULL OR latitude  BETWEEN -90  AND 90),
    CONSTRAINT foto_lng_range      CHECK (longitude IS NULL OR longitude BETWEEN -180 AND 180),
    CONSTRAINT foto_kategori_shape CHECK (
        (kategori = 'RUMAH'
            AND entitas = 'DEBITUR' AND jenis_usaha IS NULL AND id_kredit IS NULL)
     OR (kategori = 'USAHA'
            AND entitas = 'DEBITUR' AND jenis_usaha IS NOT NULL AND id_kredit IS NULL)
     OR (kategori IN ('SURVEI','REALISASI')
            AND entitas = 'KREDIT' AND jenis_usaha IS NULL
            AND id_kredit IS NOT NULL AND entitas_id = id_kredit)
     OR (kategori = 'AGUNAN'
            AND entitas = 'AGUNAN' AND jenis_usaha IS NULL AND id_kredit IS NULL)
    )
);
CREATE UNIQUE INDEX uq_foto_path ON foto (path);
CREATE UNIQUE INDEX uq_foto_legacy_id ON foto (legacy_id) WHERE legacy_id IS NOT NULL;
CREATE UNIQUE INDEX uq_foto_legacy_path ON foto (legacy_path) WHERE legacy_path IS NOT NULL;
CREATE INDEX ix_foto_group_alive
    ON foto (entitas, entitas_id, kategori, jenis_usaha, id_kredit, urutan, id)
    WHERE deleted_at IS NULL;
CREATE INDEX ix_foto_id_kredit ON foto (id_kredit) WHERE id_kredit IS NOT NULL;
CREATE TRIGGER trg_foto_updated_at BEFORE UPDATE ON foto
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
