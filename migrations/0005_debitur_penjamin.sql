CREATE TABLE debitur (
    cif                       CHAR(16) PRIMARY KEY,
    legacy_cif                VARCHAR(20),
    nama_sesuai_id            TEXT NOT NULL,
    nama_lengkap              TEXT,
    nama_panggilan            TEXT,
    jenis_id                  TEXT,
    jenis_kelamin             TEXT,
    tempat_lahir              TEXT NOT NULL,
    tanggal_lahir             DATE NOT NULL,
    umur                      SMALLINT,
    status_perkawinan         TEXT,
    agama                     TEXT,
    pendidikan                TEXT,
    gelar                     TEXT,
    npwp                      VARCHAR(32),
    email                     VARCHAR(254),
    hobi                      TEXT,
    hubungan_dengan_bank      TEXT,
    golongan_debitur          TEXT,
    jumlah_anak               SMALLINT,
    jumlah_tanggungan         SMALLINT,
    alamat                    TEXT,
    rt                        VARCHAR(3) NOT NULL,
    rw                        VARCHAR(3) NOT NULL,
    kode_provinsi             TEXT NOT NULL REFERENCES ref_provinsi(kode) ON DELETE RESTRICT,
    kode_kabupaten            TEXT NOT NULL REFERENCES ref_kabupaten(kode) ON DELETE RESTRICT,
    kode_kecamatan            TEXT NOT NULL REFERENCES ref_kecamatan(kode) ON DELETE RESTRICT,
    kode_desa                 TEXT NOT NULL REFERENCES ref_desa(kode) ON DELETE RESTRICT,
    nomor_hp                  VARCHAR(20),
    nomor_telepon             VARCHAR(20),
    kode_pos                  VARCHAR(5),
    alamat_tempat_tinggal     TEXT,
    latitude                  NUMERIC(10,7),
    longitude                 NUMERIC(10,7),
    tahun_tinggal             SMALLINT,
    status_tempat_tinggal     TEXT,
    alamat_sebelumnya         TEXT,
    nama_ibu_kandung          TEXT,
    kode_sektor_ekonomi       TEXT REFERENCES ref_sektor_ekonomi(kode) ON DELETE RESTRICT,
    pekerjaan                 TEXT,
    detail_pekerjaan          TEXT,
    lama_bekerja_tahun        SMALLINT,
    tempat_bekerja            TEXT,
    alamat_tempat_bekerja     TEXT,
    sumber_penghasilan        TEXT,
    penghasilan_kotor         NUMERIC(18,2),
    penghasilan_bersih        NUMERIC(18,2),
    cara_pembelian            TEXT,
    cara_pemasaran            TEXT,
    pelanggan                 TEXT,
    pisah_harta               CHAR(1) NOT NULL DEFAULT 'n',
    created_at                TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by                UUID,
    CONSTRAINT debitur_cif_nik CHECK (cif ~ '^[0-9]{16}$'),
    CONSTRAINT debitur_rt_format CHECK (rt ~ '^[0-9]{3}$'),
    CONSTRAINT debitur_rw_format CHECK (rw ~ '^[0-9]{3}$'),
    CONSTRAINT debitur_kode_pos_format CHECK (kode_pos IS NULL OR kode_pos ~ '^[0-9]{5}$'),
    CONSTRAINT debitur_pisah_harta_enum CHECK (pisah_harta IN ('y','n')),
    CONSTRAINT debitur_umur_range CHECK (umur IS NULL OR umur BETWEEN 0 AND 150),
    CONSTRAINT debitur_penghasilan_nonneg CHECK (
        (penghasilan_kotor IS NULL OR penghasilan_kotor >= 0) AND
        (penghasilan_bersih IS NULL OR penghasilan_bersih >= 0)
    )
);
CREATE UNIQUE INDEX debitur_legacy_cif_uniq ON debitur(legacy_cif)
    WHERE legacy_cif IS NOT NULL;
CREATE INDEX debitur_nama_trgm
    ON debitur USING gin (lower(f_unaccent(nama_sesuai_id)) gin_trgm_ops);
CREATE INDEX debitur_kabupaten_idx ON debitur(kode_kabupaten);
CREATE TRIGGER trg_debitur_updated_at
    BEFORE UPDATE ON debitur FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE debitur_pasangan (
    debitur_cif             CHAR(16) NOT NULL REFERENCES debitur(cif) ON DELETE CASCADE,
    pasangan_cif            CHAR(16) NOT NULL REFERENCES debitur(cif) ON DELETE RESTRICT,
    jenis_relasi            TEXT NOT NULL DEFAULT 'PASANGAN',
    status_pasangan         TEXT NOT NULL,
    nomor_akta_perkawinan   TEXT NOT NULL,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (debitur_cif, pasangan_cif),
    CONSTRAINT debitur_pasangan_bukan_diri_sendiri CHECK (debitur_cif <> pasangan_cif),
    CONSTRAINT debitur_pasangan_jenis CHECK (jenis_relasi IN ('PASANGAN','PENDAMPING'))
);
CREATE INDEX debitur_pasangan_pasangan_idx ON debitur_pasangan(pasangan_cif);
CREATE TRIGGER trg_debitur_pasangan_updated_at
    BEFORE UPDATE ON debitur_pasangan FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE penjamin (
    id_penjamin        CHAR(16) PRIMARY KEY,
    nama_sesuai_id     TEXT NOT NULL,
    tempat_lahir       TEXT NOT NULL,
    tanggal_lahir      DATE NOT NULL,
    status_perkawinan  TEXT NOT NULL,
    jenis_kelamin      TEXT NOT NULL,
    pekerjaan          TEXT NOT NULL,
    detail_pekerjaan   TEXT NOT NULL,
    alamat             TEXT NOT NULL,
    rt                 VARCHAR(3) NOT NULL,
    rw                 VARCHAR(3) NOT NULL,
    kode_provinsi      TEXT NOT NULL REFERENCES ref_provinsi(kode) ON DELETE RESTRICT,
    kode_kabupaten     TEXT NOT NULL REFERENCES ref_kabupaten(kode) ON DELETE RESTRICT,
    kode_kecamatan     TEXT NOT NULL REFERENCES ref_kecamatan(kode) ON DELETE RESTRICT,
    kode_desa          TEXT NOT NULL REFERENCES ref_desa(kode) ON DELETE RESTRICT,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by         UUID,
    CONSTRAINT penjamin_nik_16 CHECK (id_penjamin ~ '^[0-9]{16}$'),
    CONSTRAINT penjamin_rt_3  CHECK (rt ~ '^[0-9]{3}$'),
    CONSTRAINT penjamin_rw_3  CHECK (rw ~ '^[0-9]{3}$')
);
CREATE INDEX penjamin_nama_trgm
    ON penjamin USING gin (lower(f_unaccent(nama_sesuai_id)) gin_trgm_ops);
CREATE TRIGGER trg_penjamin_updated_at
    BEFORE UPDATE ON penjamin FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE penjamin_pasangan (
    id_penjamin           CHAR(16) NOT NULL REFERENCES penjamin(id_penjamin) ON DELETE CASCADE,
    id_pasangan           CHAR(16) NOT NULL,
    nama_sesuai_id        TEXT NOT NULL,
    tempat_lahir          TEXT NOT NULL,
    tanggal_lahir         DATE NOT NULL,
    status_pasangan       TEXT NOT NULL,
    pekerjaan             TEXT NOT NULL,
    detail_pekerjaan      TEXT NOT NULL,
    alamat                TEXT NOT NULL,
    rt                    VARCHAR(3) NOT NULL,
    rw                    VARCHAR(3) NOT NULL,
    kode_provinsi         TEXT NOT NULL REFERENCES ref_provinsi(kode) ON DELETE RESTRICT,
    kode_kabupaten        TEXT NOT NULL REFERENCES ref_kabupaten(kode) ON DELETE RESTRICT,
    kode_kecamatan        TEXT NOT NULL REFERENCES ref_kecamatan(kode) ON DELETE RESTRICT,
    kode_desa             TEXT NOT NULL REFERENCES ref_desa(kode) ON DELETE RESTRICT,
    nomor_akta_perkawinan TEXT NOT NULL,
    created_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by            UUID,
    PRIMARY KEY (id_penjamin, id_pasangan),
    CONSTRAINT penjamin_pasangan_nik_16 CHECK (id_pasangan ~ '^[0-9]{16}$'),
    CONSTRAINT penjamin_pasangan_bukan_diri CHECK (id_penjamin <> id_pasangan),
    CONSTRAINT penjamin_pasangan_rt_3 CHECK (rt ~ '^[0-9]{3}$'),
    CONSTRAINT penjamin_pasangan_rw_3 CHECK (rw ~ '^[0-9]{3}$')
);
CREATE INDEX penjamin_pasangan_pasangan_idx ON penjamin_pasangan(id_pasangan);
CREATE TRIGGER trg_penjamin_pasangan_updated_at
    BEFORE UPDATE ON penjamin_pasangan FOR EACH ROW EXECUTE FUNCTION set_updated_at();
