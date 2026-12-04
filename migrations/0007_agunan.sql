CREATE TABLE agunan (
    id_agunan                 TEXT PRIMARY KEY,
    legacy_id_agunan          TEXT,
    kode_jenis                TEXT NOT NULL REFERENCES ref_jenis_agunan(kode) ON DELETE RESTRICT,
    kode_kantor               TEXT NOT NULL REFERENCES ref_kantor(kode) ON DELETE RESTRICT,

    nilai_pasar               NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (nilai_pasar >= 0),
    nilai_bank                NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (nilai_bank >= 0),
    nilai_appraisal_pasar     NUMERIC(18,2) NOT NULL DEFAULT 0
                              CHECK (nilai_appraisal_pasar >= 0),
    nilai_appraisal_likuidasi NUMERIC(18,2) NOT NULL DEFAULT 0
                              CHECK (nilai_appraisal_likuidasi >= 0),

    created_by  UUID        NOT NULL REFERENCES pengguna(id),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at  TIMESTAMPTZ,
    deleted_by  UUID        REFERENCES pengguna(id),

    CONSTRAINT agunan_id_format CHECK (id_agunan LIKE 'AGN-%'),
    CONSTRAINT agunan_legacy_format
        CHECK (legacy_id_agunan IS NULL OR legacy_id_agunan LIKE 'A%')
);
CREATE UNIQUE INDEX uq_agunan_legacy
    ON agunan (legacy_id_agunan) WHERE legacy_id_agunan IS NOT NULL;
CREATE INDEX ix_agunan_jenis  ON agunan (kode_jenis)  WHERE deleted_at IS NULL;
CREATE INDEX ix_agunan_kantor ON agunan (kode_kantor) WHERE deleted_at IS NULL;
CREATE TRIGGER trg_agunan_updated_at BEFORE UPDATE ON agunan
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE agunan_kredit (
    id_agunan       TEXT NOT NULL REFERENCES agunan(id_agunan) ON DELETE RESTRICT,
    id_kredit       TEXT NOT NULL REFERENCES permohonan_kredit(id_kredit) ON DELETE RESTRICT,
    nilai_diagunkan NUMERIC(18,2) NOT NULL CHECK (nilai_diagunkan > 0),
    pengikatan      TEXT NOT NULL,
    peringkat       SMALLINT CHECK (peringkat > 0),
    nilai_pengikatan NUMERIC(18,2) CHECK (nilai_pengikatan >= 0),
    notaris         TEXT,
    id_penjamin     CHAR(16) REFERENCES penjamin(id_penjamin) ON DELETE RESTRICT,

    created_by UUID        NOT NULL REFERENCES pengguna(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),

    PRIMARY KEY (id_agunan, id_kredit),

    CONSTRAINT agunan_kredit_peringkat
        CHECK ((pengikatan = '01') = (peringkat IS NOT NULL)),
    CONSTRAINT agunan_kredit_pengikatan_lengkap
        CHECK (pengikatan NOT IN ('01','03','04','05')
               OR (nilai_pengikatan IS NOT NULL AND notaris IS NOT NULL))
);
CREATE INDEX agunan_kredit_kredit_idx ON agunan_kredit(id_kredit);
CREATE INDEX agunan_kredit_agunan_idx ON agunan_kredit(id_agunan);
CREATE TRIGGER trg_agunan_kredit_updated_at BEFORE UPDATE ON agunan_kredit
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE VIEW v_agunan_kredit AS
SELECT ak.*,
       (count(*) OVER (PARTITION BY ak.id_agunan)) > 1 AS paripasu
FROM agunan_kredit ak;

CREATE TABLE agunan_tanah (
    id_agunan TEXT PRIMARY KEY REFERENCES agunan(id_agunan) ON DELETE CASCADE,

    nib                   BOOLEAN NOT NULL DEFAULT false,
    nomor_sertifikat      TEXT NOT NULL,
    tanggal_sertifikat    DATE,
    luas_tanah            NUMERIC(12,2) NOT NULL CHECK (luas_tanah > 0),
    luas_tanah_toleransi  BOOLEAN NOT NULL DEFAULT false,
    asal_tanah            TEXT,
    atas_nama             TEXT NOT NULL,
    nama_pemilik          TEXT,

    penggunaan            TEXT,
    kawasan               TEXT,
    kondisi_tanah         TEXT,
    kondisi_jalan         TEXT,
    jalan_akses           TEXT,
    jarak_jalan_raya_m    INTEGER CHECK (jarak_jalan_raya_m >= 0),
    posisi_tanah          TEXT,
    fasilitas             TEXT[] NOT NULL DEFAULT '{}',
    nomor_surat_ukur      TEXT,
    tanggal_ukur          DATE,

    alamat                TEXT,
    rt                    TEXT,
    rw                    TEXT,
    kode_pos              TEXT,
    kode_provinsi         TEXT REFERENCES ref_provinsi(kode) ON DELETE RESTRICT,
    kode_kabupaten        TEXT REFERENCES ref_kabupaten(kode) ON DELETE RESTRICT,
    kode_kecamatan        TEXT REFERENCES ref_kecamatan(kode) ON DELETE RESTRICT,
    kode_desa             TEXT REFERENCES ref_desa(kode) ON DELETE RESTRICT,

    nilai_pasar_tanah               NUMERIC(18,2) NOT NULL DEFAULT 0
                                    CHECK (nilai_pasar_tanah >= 0),
    nilai_bank_tanah                NUMERIC(18,2) NOT NULL DEFAULT 0
                                    CHECK (nilai_bank_tanah >= 0),
    nilai_appraisal_pasar_tanah     NUMERIC(18,2) CHECK (nilai_appraisal_pasar_tanah >= 0),
    nilai_appraisal_likuidasi_tanah NUMERIC(18,2) CHECK (nilai_appraisal_likuidasi_tanah >= 0),

    ada_bangunan              BOOLEAN NOT NULL DEFAULT false,
    nomor_imb                 TEXT,
    jenis_bangunan            TEXT,
    usia_bangunan             SMALLINT CHECK (usia_bangunan >= 0),
    luas_bangunan             NUMERIC(12,2) CHECK (luas_bangunan > 0),
    luas_bangunan_toleransi   BOOLEAN NOT NULL DEFAULT false,
    penghuni_bangunan         TEXT,
    jml_lantai                SMALLINT CHECK (jml_lantai >= 0),
    jml_ruang_tidur           SMALLINT CHECK (jml_ruang_tidur >= 0),
    jml_ruang_keluarga        SMALLINT CHECK (jml_ruang_keluarga >= 0),
    jml_ruang_makan           SMALLINT CHECK (jml_ruang_makan >= 0),
    jml_dapur                 SMALLINT CHECK (jml_dapur >= 0),
    jml_kamar_mandi           SMALLINT CHECK (jml_kamar_mandi >= 0),
    jml_garasi                SMALLINT CHECK (jml_garasi >= 0),
    jml_teras                 SMALLINT CHECK (jml_teras >= 0),

    nilai_pasar_bangunan               NUMERIC(18,2) CHECK (nilai_pasar_bangunan >= 0),
    nilai_bank_bangunan                NUMERIC(18,2) CHECK (nilai_bank_bangunan >= 0),
    nilai_appraisal_pasar_bangunan     NUMERIC(18,2) CHECK (nilai_appraisal_pasar_bangunan >= 0),
    nilai_appraisal_likuidasi_bangunan NUMERIC(18,2) CHECK (nilai_appraisal_likuidasi_bangunan >= 0),

    kjpp                  TEXT,
    tanggal_penilaian_kjpp DATE,
    nilai_njop            NUMERIC(18,2) CHECK (nilai_njop >= 0),
    nilai_model_a         NUMERIC(18,2) CHECK (nilai_model_a >= 0),
    nop_sppt              TEXT,
    diasuransikan         BOOLEAN,
    kelebihan             TEXT,
    kekurangan            TEXT
);

CREATE TABLE agunan_kendaraan (
    id_agunan TEXT PRIMARY KEY REFERENCES agunan(id_agunan) ON DELETE CASCADE,

    nomor_polisi   TEXT NOT NULL,
    merk           TEXT NOT NULL,
    tipe           TEXT NOT NULL,
    model          TEXT,
    tahun_pembuatan SMALLINT NOT NULL
                   CHECK (tahun_pembuatan BETWEEN 1900 AND 2100),
    warna_tnbk     TEXT,
    warna          TEXT,
    umur           SMALLINT CHECK (umur >= 0),
    roda           SMALLINT CHECK (roda > 0),
    atas_nama      TEXT NOT NULL,
    alamat         TEXT,
    isi_silinder   SMALLINT CHECK (isi_silinder > 0),
    bahan_bakar    TEXT,
    odometer       INTEGER CHECK (odometer >= 0),
    nomor_rangka   TEXT,
    nomor_mesin    TEXT NOT NULL,
    dikeluarkan_di TEXT,
    masa_berlaku_stnk DATE,
    keadaan_mesin  TEXT,
    prosentase_penyusutan NUMERIC(5,2)
                   CHECK (prosentase_penyusutan BETWEEN 0 AND 100)
);

CREATE TABLE agunan_kios (
    id_agunan TEXT PRIMARY KEY REFERENCES agunan(id_agunan) ON DELETE CASCADE,
    nomor     TEXT NOT NULL,
    lokasi    TEXT NOT NULL,
    atas_nama TEXT NOT NULL
);

CREATE TABLE agunan_sk (
    id_agunan     TEXT PRIMARY KEY REFERENCES agunan(id_agunan) ON DELETE CASCADE,
    judul         TEXT,
    nomor         TEXT NOT NULL,
    tanggal       DATE NOT NULL,
    golongan_jabatan TEXT,
    atas_nama     TEXT NOT NULL,

    kelulusan     TEXT,
    dikeluarkan_oleh TEXT,
    disahkan_oleh TEXT,

    jenis_surat   TEXT,
    kantor_dinas  TEXT,
    pimpinan      TEXT,
    bendahara     TEXT,

    nip           TEXT,
    nomor_kartu   TEXT,
    saldo         NUMERIC(18,2) CHECK (saldo >= 0)
);

CREATE TABLE agunan_cash_collateral (
    id_agunan     TEXT PRIMARY KEY REFERENCES agunan(id_agunan) ON DELETE CASCADE,
    jenis_rekening TEXT NOT NULL,
    nomor_rekening TEXT NOT NULL,
    atas_nama      TEXT NOT NULL,
    suku_bunga     NUMERIC(6,4) CHECK (suku_bunga >= 0),
    jatuh_tempo    DATE,
    pembayaran_bunga TEXT,
    rekening_penerima_bunga TEXT,
    jangka_waktu   SMALLINT CHECK (jangka_waktu > 0),
    tanggal_terbit DATE,
    tanggal_blokir DATE,
    nominal_blokir NUMERIC(18,2) NOT NULL CHECK (nominal_blokir > 0)
);
