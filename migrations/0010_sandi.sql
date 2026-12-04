CREATE TABLE ref_kategori_debitur (kode TEXT PRIMARY KEY, nama TEXT NOT NULL);
CREATE TABLE ref_jenis_kredit         (kode TEXT PRIMARY KEY, nama TEXT NOT NULL);
CREATE TABLE ref_sifat_kredit         (kode TEXT PRIMARY KEY, nama TEXT NOT NULL);
CREATE TABLE ref_jenis_penggunaan     (kode TEXT PRIMARY KEY, nama TEXT NOT NULL);
CREATE TABLE ref_orientasi_penggunaan (kode TEXT PRIMARY KEY, nama TEXT NOT NULL);
CREATE TABLE ref_jenis_suku_bunga     (kode TEXT PRIMARY KEY, nama TEXT NOT NULL);
CREATE TABLE ref_jenis_laporan_agunan (kode TEXT PRIMARY KEY, nama TEXT NOT NULL);
CREATE TABLE ref_skim_akad            (kode TEXT PRIMARY KEY, nama TEXT NOT NULL);
CREATE TABLE ref_kredit_program       (kode TEXT PRIMARY KEY, nama TEXT NOT NULL);
CREATE TABLE ref_golongan_penjamin    (kode TEXT PRIMARY KEY, nama TEXT NOT NULL);
CREATE TABLE ref_bmpk                 (kode TEXT PRIMARY KEY, nama TEXT NOT NULL);
CREATE TABLE ref_golongan_nasabah     (kode TEXT PRIMARY KEY, nama TEXT NOT NULL);
CREATE TABLE ref_cara_restruk         (kode TEXT PRIMARY KEY, nama TEXT NOT NULL);

INSERT INTO ref_kategori_debitur (kode, nama) VALUES
  ('1','Perorangan'),('2','Perusahaan'),('3','Lainnya'),
  ('99','Konsumen'),('10','Koperasi'),('11','BUMN'),('12','BUMD')
ON CONFLICT DO NOTHING;
INSERT INTO ref_jenis_kredit (kode, nama) VALUES
  ('1','Nominal'),('2','Rekening Koran'),('3','Lainnya'),('4','Kredit Konsumsi')
ON CONFLICT DO NOTHING;
INSERT INTO ref_sifat_kredit (kode, nama) VALUES
  ('1','Baru'),('2','Perpanjangan'),('3','Restrukturisasi')
ON CONFLICT DO NOTHING;
INSERT INTO ref_jenis_penggunaan (kode, nama) VALUES
  ('10','Modal Kerja'),('20','Investasi'),('35','Konsumsi Kendaraan'),('39','Konsumsi Lainnya')
ON CONFLICT DO NOTHING;
INSERT INTO ref_orientasi_penggunaan (kode, nama) VALUES
  ('1','Produktif'),('2','Konsumtif'),('9','Lainnya')
ON CONFLICT DO NOTHING;
INSERT INTO ref_jenis_suku_bunga (kode, nama) VALUES ('1','Suku Bunga Tetap') ON CONFLICT DO NOTHING;
INSERT INTO ref_jenis_laporan_agunan (kode, nama) VALUES
  ('19','Laporan Agunan'),('9','Laporan Agunan (lama)')
ON CONFLICT DO NOTHING;
INSERT INTO ref_skim_akad (kode, nama) VALUES ('1','Akad Murabahah') ON CONFLICT DO NOTHING;
INSERT INTO ref_kredit_program (kode, nama) VALUES ('1','Non Program') ON CONFLICT DO NOTHING;
INSERT INTO ref_golongan_penjamin (kode, nama) VALUES
  ('1','Perorangan'),('2','Perusahaan'),('3','Pemerintah')
ON CONFLICT DO NOTHING;
INSERT INTO ref_bmpk (kode, nama) VALUES
  ('1','Perdagangan'),('2','Pertanian'),('3','Industri'),('4','Jasa'),
  ('5','Konstruksi'),('6','Pertambangan'),('7','Lainnya')
ON CONFLICT DO NOTHING;
INSERT INTO ref_golongan_nasabah (kode, nama) VALUES
  ('1','Perorangan'),('2','Perusahaan'),('3','Koperasi'),('4','BUMN'),
  ('5','BUMD'),('6','Pemerintah'),('7','Lainnya'),('8','Perbankan'),
  ('9','Lembaga Keuangan'),('10','Asuransi'),('11','Yayasan'),('12','Lain-Lain')
ON CONFLICT DO NOTHING;
INSERT INTO ref_cara_restruk (kode, nama) VALUES
  ('1','Penjadwalan Ulang'),('2','Persyaratan Ulang'),('3','Restrukturisasi'),
  ('4','Penundaan'),('5','Rescheduling'),('6','Reconditioning'),
  ('7','Restructuring'),('8','Penyertaan Modal'),('9','Konversi'),('10','Lainnya')
ON CONFLICT DO NOTHING;

CREATE TABLE sandi_kredit (
    id_kredit            TEXT PRIMARY KEY
                         REFERENCES permohonan_kredit (id_kredit) ON DELETE CASCADE,
    kategori_debitur     TEXT NOT NULL REFERENCES ref_kategori_debitur (kode),
    jenis_kredit         TEXT NOT NULL REFERENCES ref_jenis_kredit (kode),
    sifat_kredit         TEXT NOT NULL REFERENCES ref_sifat_kredit (kode),
    jenis_penggunaan     TEXT NOT NULL DEFAULT '10' REFERENCES ref_jenis_penggunaan (kode),
    orientasi_penggunaan TEXT NOT NULL REFERENCES ref_orientasi_penggunaan (kode),
    sektor_ekonomi       TEXT NOT NULL REFERENCES ref_sektor_ekonomi (kode),
    lokasi_proyek        TEXT NOT NULL REFERENCES ref_kabupaten (kode) ON DELETE RESTRICT,
    nilai_proyek         NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (nilai_proyek >= 0),
    jenis_suku_bunga     TEXT NOT NULL REFERENCES ref_jenis_suku_bunga (kode),
    jenis_laporan_agunan TEXT NOT NULL REFERENCES ref_jenis_laporan_agunan (kode),
    skim_akad_kredit     TEXT NOT NULL REFERENCES ref_skim_akad (kode),
    kredit_program       TEXT NOT NULL REFERENCES ref_kredit_program (kode),
    golongan_penjamin    TEXT NOT NULL REFERENCES ref_golongan_penjamin (kode),
    bmpk                 TEXT NOT NULL REFERENCES ref_bmpk (kode),
    golongan_nasabah     TEXT NOT NULL REFERENCES ref_golongan_nasabah (kode),
    cara_restruk         TEXT REFERENCES ref_cara_restruk (kode),
    frekuensi_restruk    SMALLINT,
    awal_restruk         DATE,
    akhir_restruk        DATE,
    updated_by           UUID REFERENCES pengguna (id),
    created_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT now(),

    CONSTRAINT sandi_kredit_restruk_lengkap CHECK (
        (cara_restruk IS NULL) = (frekuensi_restruk IS NULL)
        AND (cara_restruk IS NULL) = (awal_restruk IS NULL)
        AND (cara_restruk IS NULL) = (akhir_restruk IS NULL)
    ),
    CONSTRAINT sandi_kredit_frekuensi_nonneg CHECK (
        frekuensi_restruk IS NULL OR frekuensi_restruk >= 0
    ),
    CONSTRAINT sandi_kredit_restruk_urutan CHECK (
        awal_restruk IS NULL OR akhir_restruk IS NULL
        OR awal_restruk <= akhir_restruk
    )
);
CREATE TRIGGER trg_sandi_kredit_updated_at BEFORE UPDATE ON sandi_kredit
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
