CREATE TABLE komite_putusan (
    id_kredit   TEXT PRIMARY KEY
                REFERENCES permohonan_kredit(id_kredit) ON DELETE CASCADE,
    kewenangan  SMALLINT NOT NULL CHECK (kewenangan IN (10, 20, 40, 50)),
    status      TEXT NOT NULL DEFAULT 'SUBMITTED' CHECK (status IN
                ('SUBMITTED', 'IN_REVIEW', 'DECIDED', 'COVENANT', 'REALIZED', 'REJECTED')),
    decided_at  TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT komite_putusan_decided_at CHECK (
        (status IN ('DECIDED', 'COVENANT', 'REALIZED', 'REJECTED')) = (decided_at IS NOT NULL)
    )
);
CREATE INDEX komite_putusan_status_idx    ON komite_putusan (status);
CREATE INDEX komite_putusan_kewenangan_idx ON komite_putusan (kewenangan);
CREATE TRIGGER trg_komite_putusan_updated_at BEFORE UPDATE ON komite_putusan
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE komite_disposisi (
    id                BIGSERIAL PRIMARY KEY,
    id_kredit         TEXT NOT NULL REFERENCES komite_putusan(id_kredit) ON DELETE CASCADE,
    divisi            SMALLINT NOT NULL CHECK (divisi IN (1, 2, 3, 4, 9)),
    keputusan         SMALLINT NOT NULL CHECK (keputusan IN (1, 2, 3, 4)),
    catatan           TEXT NOT NULL CHECK (length(btrim(catatan)) BETWEEN 1 AND 10000),
    syarat_covenant   TEXT CHECK (syarat_covenant IS NULL OR length(syarat_covenant) <= 10000),
    pemutus_id        UUID NOT NULL REFERENCES pengguna(id),
    pemutus_nama      TEXT NOT NULL,
    pemutus_jabatan   TEXT,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT komite_disposisi_keputusan_divisi CHECK (
        (divisi = 9 AND keputusan IN (3, 4)) OR
        (divisi <> 9 AND keputusan IN (1, 2))
    ),
    CONSTRAINT komite_disposisi_covenant_divisi CHECK (
        syarat_covenant IS NULL OR divisi = 9
    )
);
CREATE INDEX komite_disposisi_kredit_idx ON komite_disposisi (id_kredit, created_at);
CREATE UNIQUE INDEX komite_disposisi_final_uniq
    ON komite_disposisi (id_kredit) WHERE divisi = 9;

CREATE TABLE komite_berkas (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    id_kredit      TEXT NOT NULL REFERENCES komite_putusan(id_kredit) ON DELETE CASCADE,
    kategori       TEXT NOT NULL CHECK (kategori IN ('DOKUMEN', 'FOTO')),
    nama_asli      TEXT NOT NULL CHECK (length(nama_asli) BETWEEN 1 AND 255),
    path           TEXT NOT NULL UNIQUE,
    mime           TEXT NOT NULL,
    ukuran         BIGINT NOT NULL CHECK (ukuran > 0 AND ukuran <= 10485760),
    sha256         TEXT NOT NULL,
    keterangan     TEXT CHECK (keterangan IS NULL OR length(keterangan) <= 500),
    diunggah_oleh  UUID NOT NULL REFERENCES pengguna(id),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at     TIMESTAMPTZ
);
CREATE INDEX komite_berkas_kredit_idx
    ON komite_berkas (id_kredit, kategori) WHERE deleted_at IS NULL;

CREATE VIEW v_komite_status_catatan AS
SELECT id_kredit,
       count(*) FILTER (WHERE divisi = 1)::int AS bisnis,
       count(*) FILTER (WHERE divisi = 2)::int AS analis,
       count(*) FILTER (WHERE divisi = 3)::int AS risiko,
       count(*) FILTER (WHERE divisi = 4)::int AS legal,
       count(*) FILTER (WHERE divisi = 9)::int AS pemutus
FROM komite_disposisi
GROUP BY id_kredit;
