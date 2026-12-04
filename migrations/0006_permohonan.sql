CREATE TABLE permohonan_kredit (
    id_kredit                  TEXT PRIMARY KEY CHECK (id_kredit ~ '^[0-9]{17,18}$'),
    cif                        CHAR(16) NOT NULL REFERENCES debitur(cif) ON DELETE RESTRICT,
    kode_kantor                TEXT NOT NULL REFERENCES ref_kantor(kode) ON DELETE RESTRICT,
    nomor_urut_legacy          INTEGER,

    status_pinjaman            SMALLINT NOT NULL CHECK (status_pinjaman IN (1,2,3,5)),
    kredit_ke                  SMALLINT NOT NULL CHECK (kredit_ke >= 1),
    fasilitas_ke               SMALLINT NOT NULL CHECK (fasilitas_ke >= 1),
    tanggal_ajuan              DATE NOT NULL,

    sistem_angsuran            TEXT NOT NULL
                               CHECK (sistem_angsuran IN ('anuitas','bt','efektif','flat','rc')),
    nominal_ajuan              NUMERIC(18,2) NOT NULL CHECK (nominal_ajuan > 0),
    tipe_kredit                SMALLINT NOT NULL CHECK (tipe_kredit BETWEEN 1 AND 9),
    harga_pertanggungan        NUMERIC(18,2) CHECK (harga_pertanggungan >= 0),
    jenis_penggunaan           SMALLINT NOT NULL CHECK (jenis_penggunaan IN (10,20,35,39)),
    tujuan_penggunaan          TEXT NOT NULL CHECK (length(btrim(tujuan_penggunaan)) > 0),

    plafon                     NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (plafon >= 0),
    jangka_waktu               SMALLINT NOT NULL CHECK (jangka_waktu BETWEEN 1 AND 600),
    suku_bunga                 NUMERIC(6,4) NOT NULL CHECK (suku_bunga BETWEEN 0 AND 100),
    provisi                    NUMERIC(6,4) NOT NULL CHECK (provisi BETWEEN 0 AND 100),
    nominal_provisi            NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (nominal_provisi >= 0),
    realisasi                  DATE,
    jatuh_tempo                DATE,
    biaya_administrasi         NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (biaya_administrasi >= 0),
    angsuran_bunga             NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (angsuran_bunga >= 0),
    angsuran_pokok             NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (angsuran_pokok >= 0),
    jumlah_angsuran            NUMERIC(18,2)
                               GENERATED ALWAYS AS (angsuran_bunga + angsuran_pokok) STORED,

    ao                         TEXT NOT NULL,
    angsuran_via               SMALLINT NOT NULL CHECK (angsuran_via IN (1,2,3,4)),
    nomor_rekening             TEXT,
    nomor_unit                 TEXT,
    tanggal_pensiun            DATE,
    kode_linkage               TEXT,
    kode_obligor               TEXT,
    agunan_ltv                 SMALLINT CHECK (agunan_ltv IN (1,2,3,4)),
    sumber_dana_pelunasan      TEXT,
    asuransi_jiwa              SMALLINT NOT NULL DEFAULT 0 CHECK (asuransi_jiwa >= 0),
    pengadilan_negeri          TEXT,
    kewenangan                 SMALLINT NOT NULL CHECK (kewenangan IN (10,20,40,50)),
    nomor_persetujuan_kredit   TEXT,
    tanggal_persetujuan_kredit DATE,

    status                     TEXT NOT NULL DEFAULT 'DRAFT'
                               CHECK (status IN ('DRAFT','DIAJUKAN','PERSETUJUAN_KOMITE',
                                                 'REALISASI','DITOLAK','BATAL')),
    created_by                 UUID REFERENCES pengguna(id),
    created_at                 TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                 TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at                 TIMESTAMPTZ,

    CONSTRAINT permohonan_kantor_prefix CHECK (left(id_kredit, 4) = kode_kantor),
    CONSTRAINT permohonan_plafon_ajuan    CHECK (plafon = 0 OR plafon <= nominal_ajuan),
    CONSTRAINT permohonan_hp_wajib CHECK (tipe_kredit NOT IN (4,5) OR harga_pertanggungan IS NOT NULL),
    CONSTRAINT permohonan_hp_kosong CHECK (tipe_kredit NOT IN (1,2,3,6) OR harga_pertanggungan IS NULL),
    CONSTRAINT permohonan_hp_karyawan_baru CHECK
           (tipe_kredit <> 7 OR status_pinjaman NOT IN (1,5) OR harga_pertanggungan IS NULL),
    CONSTRAINT permohonan_rek_wajib CHECK (angsuran_via <> 2 OR nomor_rekening IS NOT NULL),
    CONSTRAINT permohonan_dinas_wajib CHECK (angsuran_via <> 3 OR
           (nomor_unit IS NOT NULL AND tanggal_pensiun IS NOT NULL)),
    CONSTRAINT permohonan_sdp_bt_rc CHECK (sistem_angsuran NOT IN ('bt','rc') OR
           (sumber_dana_pelunasan IS NOT NULL AND length(btrim(sumber_dana_pelunasan)) > 0)),
    CONSTRAINT permohonan_sdp_kosong CHECK (sistem_angsuran NOT IN ('flat','anuitas','efektif') OR
           sumber_dana_pelunasan IS NULL),
    CONSTRAINT permohonan_ltv_pegawai_negeri CHECK
           (agunan_ltv IS NULL OR tipe_kredit <> 2 OR agunan_ltv NOT IN (3,4)),
    CONSTRAINT permohonan_ltv_pegawai_swasta CHECK
           (agunan_ltv IS NULL OR tipe_kredit <> 3 OR agunan_ltv NOT IN (1,2,4)),
    CONSTRAINT permohonan_ltv_karyawan CHECK
           (agunan_ltv IS NULL OR tipe_kredit <> 7 OR agunan_ltv NOT IN (1,2,3)),
    CONSTRAINT permohonan_realisasi_lengkap CHECK
           (status <> 'REALISASI' OR (realisasi IS NOT NULL AND jatuh_tempo IS NOT NULL
                                      AND nomor_persetujuan_kredit IS NOT NULL))
);
CREATE INDEX permohonan_debitur_idx ON permohonan_kredit(cif, tanggal_ajuan DESC)
       WHERE deleted_at IS NULL;
CREATE INDEX permohonan_kantor_status_idx ON permohonan_kredit(kode_kantor, status)
       WHERE deleted_at IS NULL;
CREATE INDEX permohonan_antrian_idx ON permohonan_kredit(kewenangan, tanggal_ajuan)
       WHERE status = 'DIAJUKAN' AND deleted_at IS NULL;
CREATE INDEX permohonan_tanggal_idx ON permohonan_kredit(tanggal_ajuan DESC)
       WHERE deleted_at IS NULL;
CREATE INDEX permohonan_obligor_idx ON permohonan_kredit(kode_obligor)
       WHERE kode_obligor IS NOT NULL;
CREATE INDEX permohonan_keyset_idx ON permohonan_kredit(created_at DESC, id_kredit DESC)
       WHERE deleted_at IS NULL;

CREATE TRIGGER trg_permohonan_updated_at BEFORE UPDATE ON permohonan_kredit
  FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE deviasi_kebijakan (
  id                BIGSERIAL PRIMARY KEY,
  id_kredit         TEXT NOT NULL REFERENCES permohonan_kredit(id_kredit) ON DELETE CASCADE,
  penyimpangan      TEXT NOT NULL CHECK (length(btrim(penyimpangan)) > 0),
  ketentuan         TEXT NOT NULL CHECK (length(btrim(ketentuan)) > 0),
  dasar_pertimbangan TEXT NOT NULL CHECK (length(btrim(dasar_pertimbangan)) > 0),
  urut              SMALLINT NOT NULL DEFAULT 0,
  created_by        UUID REFERENCES pengguna(id),
  created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
  deleted_at        TIMESTAMPTZ
);
CREATE INDEX deviasi_kredit_idx ON deviasi_kebijakan(id_kredit, urut)
       WHERE deleted_at IS NULL;
CREATE TRIGGER trg_deviasi_updated_at BEFORE UPDATE ON deviasi_kebijakan
  FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE permohonan_penjamin (
  id_kredit      TEXT NOT NULL REFERENCES permohonan_kredit(id_kredit) ON DELETE CASCADE,
  id_penjamin    CHAR(16) NOT NULL REFERENCES penjamin(id_penjamin) ON DELETE RESTRICT,
  peran          TEXT NOT NULL DEFAULT 'PENJAMIN'
                 CHECK (peran IN ('PENJAMIN', 'PASANGAN_PENJAMIN')),
  nilai_jaminan  NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (nilai_jaminan >= 0),
  created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
  created_by     UUID,
  PRIMARY KEY (id_kredit, id_penjamin)
);
CREATE INDEX permohonan_penjamin_penjamin_idx ON permohonan_penjamin(id_penjamin);
