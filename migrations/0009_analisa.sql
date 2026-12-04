CREATE TABLE analisa_keuangan (
    id              BIGSERIAL PRIMARY KEY,
    cif             CHAR(16) NOT NULL REFERENCES debitur(cif) ON DELETE CASCADE,
    id_kredit       TEXT NULL REFERENCES permohonan_kredit(id_kredit) ON DELETE SET NULL,

    jenis_repayment TEXT NOT NULL CHECK (jenis_repayment IN (
        'USAHA_GT_100JT','POTONG_GAJI','BACK_TO_BACK','USAHA_LTE_100JT')),
    periode_laporan TEXT NOT NULL CHECK (periode_laporan IN ('LAPORAN_KEUANGAN_TERBARU')),

    tahun           SMALLINT NULL CHECK (tahun BETWEEN 2000 AND 2100),
    catatan         TEXT NULL,

    status          TEXT NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT','FINAL')),
    finalized_at    TIMESTAMPTZ NULL,

    created_by      UUID NOT NULL REFERENCES pengguna(id),
    updated_by      UUID NOT NULL REFERENCES pengguna(id),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at      TIMESTAMPTZ,

    CONSTRAINT analisa_keuangan_final_check
        CHECK (status = 'DRAFT' OR finalized_at IS NOT NULL)
);
CREATE UNIQUE INDEX analisa_keuangan_key_uniq
  ON analisa_keuangan(cif,jenis_repayment,periode_laporan)
  WHERE deleted_at IS NULL;
CREATE INDEX analisa_keuangan_debitur_idx
  ON analisa_keuangan(cif) WHERE deleted_at IS NULL;
CREATE INDEX analisa_keuangan_kredit_idx
  ON analisa_keuangan(id_kredit) WHERE id_kredit IS NOT NULL;
CREATE TRIGGER trg_analisa_keuangan_updated_at BEFORE UPDATE ON analisa_keuangan
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE neraca (
    analisa_id BIGINT PRIMARY KEY REFERENCES analisa_keuangan(id) ON DELETE CASCADE,

    aktiva_kas                    NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (aktiva_kas >= 0),
    aktiva_simpanan_di_bank       NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (aktiva_simpanan_di_bank >= 0),
    aktiva_piutang                NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (aktiva_piutang >= 0),
    aktiva_persediaan             NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (aktiva_persediaan >= 0),
    aktiva_lainnya                NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (aktiva_lainnya >= 0),
    aktiva_aset_tetap             NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (aktiva_aset_tetap >= 0),
    aktiva_aset_tetap_penyusutan  NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (aktiva_aset_tetap_penyusutan >= 0),

    pasiva_hutang_usaha           NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (pasiva_hutang_usaha >= 0),
    pasiva_hutang_bank            NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (pasiva_hutang_bank >= 0),
    pasiva_modal                  NUMERIC(18,2) NOT NULL DEFAULT 0,
    pasiva_rugi_laba_tahun_sebelumnya NUMERIC(18,2) NOT NULL DEFAULT 0,

    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),

    CONSTRAINT neraca_penyusutan_wajar
        CHECK (aktiva_aset_tetap_penyusutan <= aktiva_aset_tetap)
);
CREATE TRIGGER trg_neraca_updated_at BEFORE UPDATE ON neraca
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE laba_rugi (
    analisa_id BIGINT PRIMARY KEY REFERENCES analisa_keuangan(id) ON DELETE CASCADE,
    pajak      NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (pajak >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TRIGGER trg_laba_rugi_updated_at BEFORE UPDATE ON laba_rugi
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE laba_rugi_item (
    id          BIGSERIAL PRIMARY KEY,
    analisa_id  BIGINT NOT NULL REFERENCES analisa_keuangan(id) ON DELETE CASCADE,
    jenis       TEXT NOT NULL CHECK (jenis IN ('PENDAPATAN','BIAYA')),
    kelompok    TEXT NOT NULL CHECK (kelompok IN ('USAHA','LAINNYA','RUMAH_TANGGA')),
    coa1        TEXT NOT NULL,
    keterangan  TEXT NOT NULL,
    nominal     NUMERIC(18,2) NOT NULL CHECK (nominal >= 0),
    created_by  UUID NOT NULL REFERENCES pengguna(id),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),

    CONSTRAINT laba_rugi_item_kelompok_jenis CHECK (
        (jenis = 'PENDAPATAN' AND kelompok IN ('USAHA','LAINNYA')) OR
        (jenis = 'BIAYA'      AND kelompok IN ('USAHA','RUMAH_TANGGA'))
    )
);
CREATE INDEX laba_rugi_item_analisa_idx
  ON laba_rugi_item(analisa_id,jenis,kelompok);
CREATE TRIGGER trg_laba_rugi_item_updated_at BEFORE UPDATE ON laba_rugi_item
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE repayment_capacity (
    analisa_id             BIGINT PRIMARY KEY REFERENCES analisa_keuangan(id) ON DELETE CASCADE,
    total_angsuran_bulanan NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (total_angsuran_bulanan >= 0),
    angsuran_tahunan       NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (angsuran_tahunan >= 0),
    laba_bersih            NUMERIC(18,2) NOT NULL,
    penyusutan             NUMERIC(18,2) NOT NULL,
    kapasitas_tahunan      NUMERIC(18,2) NOT NULL,
    rasio                  NUMERIC(10,4) NULL CHECK (rasio >= 0),
    status                 TEXT NOT NULL CHECK (status IN ('MEMADAI','TIDAK_MEMADAI','TIDAK_DIHITUNG')),
    dihitung_at            TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE analisa_5c (
    id               BIGSERIAL PRIMARY KEY,
    cif              CHAR(16) NOT NULL REFERENCES debitur(cif) ON DELETE CASCADE,
    id_kredit        TEXT NULL REFERENCES permohonan_kredit(id_kredit) ON DELETE SET NULL,

    profile          TEXT NOT NULL,
    watak            TEXT NOT NULL,
    kemampuan        TEXT NOT NULL,
    modal            TEXT NOT NULL,
    agunan           TEXT NOT NULL,
    kondisi_keuangan TEXT NOT NULL,

    skor_watak       SMALLINT,
    skor_kemampuan   SMALLINT,
    skor_modal       SMALLINT,
    skor_agunan      SMALLINT,
    skor_kondisi     SMALLINT,
    skor_total       NUMERIC(4,2),

    rekomendasi      TEXT,
    syarat           TEXT,
    catatan          TEXT,

    created_by       UUID NOT NULL REFERENCES pengguna(id),
    updated_by       UUID NOT NULL REFERENCES pengguna(id),
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at       TIMESTAMPTZ NULL,

    CONSTRAINT analisa_5c_debitur_uniq UNIQUE (cif),
    CONSTRAINT analisa_5c_narasi_len CHECK (
        length(btrim(profile))          BETWEEN 1 AND 10000 AND
        length(btrim(watak))            BETWEEN 1 AND 10000 AND
        length(btrim(kemampuan))        BETWEEN 1 AND 10000 AND
        length(btrim(modal))            BETWEEN 1 AND 10000 AND
        length(btrim(agunan))           BETWEEN 1 AND 10000 AND
        length(btrim(kondisi_keuangan)) BETWEEN 1 AND 10000
    ),
    CONSTRAINT analisa_5c_skor_range CHECK (
        (skor_watak     IS NULL OR skor_watak     BETWEEN 1 AND 5) AND
        (skor_kemampuan IS NULL OR skor_kemampuan BETWEEN 1 AND 5) AND
        (skor_modal     IS NULL OR skor_modal     BETWEEN 1 AND 5) AND
        (skor_agunan    IS NULL OR skor_agunan    BETWEEN 1 AND 5) AND
        (skor_kondisi   IS NULL OR skor_kondisi   BETWEEN 1 AND 5) AND
        (skor_total     IS NULL OR skor_total     BETWEEN 1 AND 5)
    ),
    CONSTRAINT analisa_5c_rekomendasi_enum CHECK (
        rekomendasi IS NULL OR rekomendasi IN ('LAYAK','LAYAK_DENGAN_SYARAT','TIDAK_LAYAK')
    ),
    CONSTRAINT analisa_5c_skor_total_lengkap CHECK (
        skor_total IS NULL OR (
            skor_watak IS NOT NULL AND skor_kemampuan IS NOT NULL AND
            skor_modal IS NOT NULL AND skor_agunan IS NOT NULL AND
            skor_kondisi IS NOT NULL
        )
    )
);
CREATE INDEX analisa_5c_id_kredit_idx ON analisa_5c (id_kredit)
    WHERE id_kredit IS NOT NULL AND deleted_at IS NULL;
CREATE TRIGGER trg_analisa_5c_updated_at BEFORE UPDATE ON analisa_5c
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE slik (
    id                BIGSERIAL PRIMARY KEY,
    cif               CHAR(16) NOT NULL REFERENCES debitur(cif) ON DELETE CASCADE,
    id_kredit         TEXT NULL REFERENCES permohonan_kredit(id_kredit) ON DELETE CASCADE,

    status_milik      TEXT NOT NULL CHECK (status_milik IN
                        ('DEBITUR','PENDAMPING','PENJAMIN','PEMILIK_PENGURUS')),
    nama_pemilik      TEXT NOT NULL CHECK (btrim(nama_pemilik) <> ''),
    kode_ljk          TEXT NOT NULL REFERENCES ref_ljk(kode)
                        ON UPDATE CASCADE ON DELETE RESTRICT,
    nomor_pinjaman    TEXT,
    sistem_angsuran   TEXT CHECK (sistem_angsuran IN
                        ('ANUITAS','BT','EFEKTIF','FLAT','RC')),
    jangka_waktu      SMALLINT CHECK (jangka_waktu IS NULL OR jangka_waktu >= 0),
    kualitas          TEXT NOT NULL CHECK (kualitas IN
                        ('LANCAR','DPK','KURANG_LANCAR','DIRAGUKAN','MACET')),
    jenis_penggunaan  TEXT CHECK (jenis_penggunaan IN
                        ('MODAL_KERJA','INVESTASI','KONSUMSI_KENDARAAN','KONSUMSI_LAINNYA')),

    plafon            NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (plafon >= 0),
    bakidebet         NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (bakidebet >= 0),
    tunggakan_bunga   NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (tunggakan_bunga >= 0),
    tunggakan_pokok   NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (tunggakan_pokok >= 0),
    total_angsuran    NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (total_angsuran >= 0),

    status_permohonan TEXT NOT NULL CHECK (status_permohonan IN
                        ('TETAP_JALAN','DIGABUNG','DILUNASI','TAKE_OVER')),
    digabung          BOOLEAN NOT NULL DEFAULT false,
    keterangan        TEXT,

    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at        TIMESTAMPTZ,

    CONSTRAINT slik_digabung_ref CHECK (NOT digabung OR id_kredit IS NOT NULL)
);
CREATE INDEX slik_kredit_idx ON slik(id_kredit) WHERE deleted_at IS NULL;
CREATE INDEX slik_debitur_idx ON slik(cif) WHERE deleted_at IS NULL;
CREATE INDEX slik_ljk_idx ON slik(kode_ljk);
CREATE UNIQUE INDEX slik_nomor_uniq
  ON slik(id_kredit,kode_ljk,nomor_pinjaman)
  WHERE nomor_pinjaman IS NOT NULL AND btrim(nomor_pinjaman) <> ''
    AND deleted_at IS NULL;
CREATE TRIGGER trg_slik_updated_at BEFORE UPDATE ON slik
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
