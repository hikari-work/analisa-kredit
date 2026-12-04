CREATE TABLE ref_kantor (
  kode  TEXT PRIMARY KEY,
  nama  TEXT NOT NULL,
  aktif BOOLEAN NOT NULL DEFAULT true
);

CREATE TABLE ref_ljk (
  kode  TEXT PRIMARY KEY,
  nama  TEXT NOT NULL,
  aktif BOOLEAN NOT NULL DEFAULT true
);

CREATE TABLE ref_sektor_ekonomi (
  kode  TEXT PRIMARY KEY,
  nama  TEXT NOT NULL,
  aktif BOOLEAN NOT NULL DEFAULT true
);

CREATE TABLE ref_jenis_agunan (
  kode     TEXT PRIMARY KEY,
  nama     TEXT NOT NULL,
  kelompok TEXT NOT NULL CHECK (kelompok IN
             ('TABUNGAN','DEPOSITO','KENDARAAN','TANAH_BANGUNAN','KIOS','SK','SPH')),
  urut     SMALLINT NOT NULL DEFAULT 0,
  aktif    BOOLEAN NOT NULL DEFAULT true
);

CREATE TABLE ref_laporan (
  kode         TEXT PRIMARY KEY,
  jenis        SMALLINT NOT NULL CHECK (jenis IN (1, 2, 9)),
  nama         TEXT NOT NULL,
  template_key TEXT,
  page_breaks  JSONB NOT NULL DEFAULT '[]'::jsonb,
  urut         SMALLINT NOT NULL DEFAULT 0,
  aktif        BOOLEAN NOT NULL DEFAULT true,
  CONSTRAINT ref_laporan_template_key_uniq UNIQUE (template_key),
  CONSTRAINT ref_laporan_page_breaks_array CHECK (jsonb_typeof(page_breaks) = 'array')
);
CREATE INDEX ref_laporan_jenis_idx ON ref_laporan(jenis, urut) WHERE aktif;

CREATE TABLE ref_opsi (
  domain TEXT NOT NULL,
  kode   TEXT NOT NULL,
  nama   TEXT NOT NULL,
  urut   SMALLINT NOT NULL DEFAULT 0,
  aktif  BOOLEAN NOT NULL DEFAULT true,
  PRIMARY KEY (domain, kode)
);
CREATE INDEX ref_opsi_domain_idx ON ref_opsi(domain) WHERE aktif;


INSERT INTO ref_kantor (kode, nama) VALUES ('8099', 'Purbalingga')
ON CONFLICT DO NOTHING;

INSERT INTO ref_ljk (kode, nama) VALUES
  ('002', 'BANK RAKYAT INDONESIA'),
  ('014', 'BANK CENTRAL ASIA'),
  ('113', 'BPD JAWA TENGAH'),
  ('250330', 'Dipo Star Finance, PT.'),
  ('250460', 'BRI Multifinance Indonesia, PT.'),
  ('251230', 'BNI Multifinance, PT.'),
  ('260290', 'BCA Finance, PT.')
ON CONFLICT DO NOTHING;

INSERT INTO ref_jenis_agunan (kode, nama, kelompok, urut) VALUES
  ('201','Tabungan','TABUNGAN',1),
  ('202','Deposito','DEPOSITO',2),
  ('501','Sepeda Motor','KENDARAAN',3),
  ('502','Sedan','KENDARAAN',4),
  ('503','Minibus','KENDARAAN',5),
  ('504','Minibus MPV','KENDARAAN',6),
  ('505','Minibus SPV','KENDARAAN',7),
  ('506','Jeep','KENDARAAN',8),
  ('507','Angkutan Penumpang','KENDARAAN',9),
  ('508','Pick Up','KENDARAAN',10),
  ('509','Box','KENDARAAN',11),
  ('510','Mikro Bus','KENDARAAN',12),
  ('511','Bus','KENDARAAN',13),
  ('512','Truck','KENDARAAN',14),
  ('513','Truck Tangki','KENDARAAN',15),
  ('514','Trailer / Tronton','KENDARAAN',16),
  ('601','SHM Rumah','TANAH_BANGUNAN',17),
  ('602','SHM Bangunan','TANAH_BANGUNAN',18),
  ('603','SHM Pekarangan','TANAH_BANGUNAN',19),
  ('604','SHM Tegalan','TANAH_BANGUNAN',20),
  ('605','SHM Sawah','TANAH_BANGUNAN',21),
  ('606','SHM Kebun','TANAH_BANGUNAN',22),
  ('607','SHM Kolam','TANAH_BANGUNAN',23),
  ('608','Kios / Los / Ruko / Bangsal','KIOS',24),
  ('611','SHGB Rumah','TANAH_BANGUNAN',25),
  ('612','SHGB Bangunan','TANAH_BANGUNAN',26),
  ('621','Petuk / Girik / Letter C Rumah','TANAH_BANGUNAN',27),
  ('622','Petuk / Girik / Letter C Bangunan','TANAH_BANGUNAN',28),
  ('623','Petuk / Girik / Letter C Pekarangan','TANAH_BANGUNAN',29),
  ('624','Petuk / Girik / Letter C Tegalan','TANAH_BANGUNAN',30),
  ('625','Petuk / Girik / Letter C Sawah','TANAH_BANGUNAN',31),
  ('626','Petuk / Girik / Letter C Kebun','TANAH_BANGUNAN',32),
  ('627','Petuk / Girik / Letter C Kolam','TANAH_BANGUNAN',33),
  ('801','SK CPNS / Pertama','SK',34),
  ('802','SK PNS','SK',35),
  ('803','SK Berkala','SK',36),
  ('804','SK Terakhir','SK',37),
  ('805','TASPEN','SK',38),
  ('806','KARPEG','SK',39),
  ('807','SKEP Pertama','SK',40),
  ('808','SKEP Terakhir','SK',41),
  ('809','Kartu ASABRI','SK',42),
  ('810','SK PTT','SK',43),
  ('811','SK Lainnya','SK',44),
  ('812','Ijazah','SK',45),
  ('816','Potong Gaji','SK',46),
  ('817','Kartu Jaminan Sosial Tenaga Kerja','SK',47),
  ('819','SKEP Berkala','SK',48),
  ('821','Surat Pendaftaran Haji (SPH)','SPH',49)
ON CONFLICT DO NOTHING;


INSERT INTO ref_laporan (kode, jenis, nama, template_key, page_breaks, urut) VALUES
  ('10',1,'Analisa Keuangan','analisa_keuangan',
   '[{"field":"pb1","label":"Pendapatan Usaha","kind":"page_break"},{"field":"pb2","label":"Pendapatan Lainnya","kind":"page_break"},{"field":"pb3","label":"Biaya Usaha","kind":"page_break"},{"field":"pb4","label":"Biaya Rumah Tangga","kind":"page_break"},{"field":"pb5","label":"Pajak","kind":"page_break"},{"field":"pb8","label":"Gaji & Tunjangan","kind":"page_break"},{"field":"pb9","label":"Potongan & Biaya","kind":"page_break"},{"field":"pb6","label":"Kewajiban/Angsuran","kind":"page_break"},{"field":"pb7","label":"PROMA","kind":"page_break"}]'::jsonb,1),
  ('51',1,'Check List (new)','check_list_new',
   '[{"field":"pb1","label":"Lain-Lain","kind":"page_break"}]'::jsonb,2),
  ('38',1,'Checklist SPK thn 2025',NULL,'[]'::jsonb,3),
  ('6',1,'Daftar Agunan','resume_data_agunan','[]'::jsonb,4),
  ('4',1,'Data Agunan','data_agunan',
   '[{"field":"pb1","label":"Foto Agunan (SHM/SHGB)","kind":"page_break"},{"field":"pb2","label":"Foto Agunan (Kendaraan)","kind":"page_break"},{"field":"pb3","label":"Gesek Rangka & Mesin","kind":"page_break"}]'::jsonb,5),
  ('2',1,'Data Debitur','data_debitur',
   '[{"field":"pb1","label":"Informasi Pekerjaan","kind":"page_break"},{"field":"pb2","label":"Profil","kind":"page_break"},{"field":"pb3","label":"Analisa 6C","kind":"page_break"},{"field":"pb4","label":"Pendamping/Pemilik/Pengurus","kind":"page_break"},{"field":"pb5","label":"Foto Rumah","kind":"page_break"},{"field":"pb6","label":"Foto Usaha","kind":"page_break"}]'::jsonb,6),
  ('46',1,'Data Kredit & Persetujuan (new)',NULL,'[]'::jsonb,7),
  ('18',1,'Foto Realisasi',NULL,'[]'::jsonb,8),
  ('17',1,'Foto Survei',NULL,'[]'::jsonb,9),
  ('36',1,'Lembar Pertimbangan Komite Kredit (Online LC)','lembar_pertimbangan_komite_kredit_new','[]'::jsonb,10),
  ('34',1,'Permintaan iDeb',NULL,'[]'::jsonb,11),
  ('12',1,'Rekomendasi Dewan Komisaris',NULL,'[]'::jsonb,12),
  ('9',1,'Resume SLIK','resume_slik',
   '[{"field":"pb1","label":"Pendamping","kind":"page_break"},{"field":"pb2","label":"Penjamin","kind":"page_break"},{"field":"pb3","label":"Pemilik / Pengurus","kind":"page_break"},{"field":"pb4","label":"Kesimpulan","kind":"page_break"}]'::jsonb,13),
  ('32',1,'Sandi Kredit',NULL,'[]'::jsonb,14),
  ('8',1,'SWTO',NULL,'[]'::jsonb,15),
  ('1',2,'Permohonan Kredit','permohonan_kredit',
   '[{"field":"pb1","label":"Agunan","kind":"page_break"},{"field":"pb2","label":"Pinjaman","kind":"page_break"},{"field":"pb3","label":"Tanda Tangan","kind":"page_break"}]'::jsonb,1),
  ('48',2,'Ringkasan Informasi Produk dan Layanan (RIPLAY)','padk_personal',
   '[{"field":"pb1","label":"Simulasi Angsuran","kind":"page_break"},{"field":"pb2","label":"Informasi Tambahan","kind":"page_break"},{"field":"pb3","label":"Disclaimer & Tanda Tangan","kind":"page_break"}]'::jsonb,2),
  ('21',2,'Standing Instruction (SI)','standing_instruction','[]'::jsonb,3),
  ('24',2,'Surat Keterangan Sehat','surat_keterangan_sehat','[]'::jsonb,4),
  ('47',2,'Surat Pemberitahuan Persetujuan Pemberian Kredit (SP3K)','sp3k',
   '[{"field":"pb1","label":"Agunan","kind":"page_break"},{"field":"pb2","label":"Penandatanganan Perjanjian","kind":"page_break"},{"field":"pb3","label":"Penarikan Kredit","kind":"page_break"},{"field":"pb4","label":"Lain-lain","kind":"page_break"},{"field":"pb5","label":"Tanda Tangan","kind":"page_break"}]'::jsonb,5),
  ('45',2,'Surat Perjanjian Kredit (SPK) (new)','spk_2026_januari',
   '[{"field":"pb99","label":"Kredit CashCollateral (tanpa pendamping)","kind":"setting"},{"field":"pb1","label":"Pasal 1","kind":"page_break"},{"field":"pb2","label":"Pasal 2","kind":"page_break"},{"field":"pb3","label":"Pasal 3","kind":"page_break"},{"field":"pb4","label":"Pasal 4","kind":"page_break"},{"field":"pb5","label":"Pasal 5","kind":"page_break"},{"field":"pb6","label":"Pasal 6","kind":"page_break"},{"field":"pb7","label":"Pasal 7","kind":"page_break"},{"field":"pb8","label":"Pasal 8","kind":"page_break"},{"field":"pb9","label":"Pasal 9","kind":"page_break"},{"field":"pb10","label":"Pasal 10","kind":"page_break"},{"field":"pb11","label":"Pasal 11","kind":"page_break"},{"field":"pb12","label":"Pasal 12","kind":"page_break"},{"field":"pb13","label":"Pasal 13","kind":"page_break"},{"field":"pb14","label":"Pasal 14","kind":"page_break"},{"field":"pb15","label":"Pasal 15","kind":"page_break"},{"field":"pb16","label":"Pasal 16","kind":"page_break"},{"field":"pb17","label":"Pasal 17","kind":"page_break"},{"field":"pb18","label":"Pasal 18","kind":"page_break"},{"field":"pb19","label":"Pasal 19","kind":"page_break"},{"field":"pb20","label":"Pasal 20","kind":"page_break"},{"field":"pb21","label":"Pasal 21","kind":"page_break"},{"field":"pb22","label":"Pasal 22","kind":"page_break"},{"field":"pb23","label":"Pasal 23","kind":"page_break"},{"field":"pb24","label":"Pasal 24","kind":"page_break"},{"field":"pb25","label":"Pasal 25","kind":"page_break"},{"field":"pb26","label":"Pasal 26","kind":"page_break"},{"field":"pb27","label":"Pasal 27","kind":"page_break"},{"field":"pb28","label":"Tanda Tangan","kind":"page_break"}]'::jsonb,6),
  ('20',2,'Surat Permohonan Blokir Rekening (Tabungan/Deposito)',NULL,'[]'::jsonb,7),
  ('30',2,'Surat Permohonan Pengikatan (Order Notaris)','surat_permohonan_pengikatan',
   '[{"field":"pb2","label":"Tanda Tangan","kind":"page_break"},{"field":"pb3","label":"Agunan","kind":"page_break"}]'::jsonb,8),
  ('26',2,'Surat Pernyataan (Asuransi Agunan Kendaraan)',NULL,'[]'::jsonb,9),
  ('27',2,'Surat Pernyataan (Asuransi Agunan Tanah/Bangunan)',NULL,'[]'::jsonb,10),
  ('25',2,'Surat Pernyataan (Asuransi Jiwa)',NULL,'[]'::jsonb,11),
  ('29',2,'Surat Pernyataan (Penyerahan Agunan Fidusia - Kendaraan)',NULL,'[]'::jsonb,12),
  ('28',2,'Surat Pernyataan (Penyerahan Agunan Hipotik - SHM/SHGB/LOS)',NULL,'[]'::jsonb,13),
  ('31',2,'Surat Pernyataan & Surat Kuasa Membebankan Jaminan Fiducia (Kendaraan)',NULL,'[]'::jsonb,14),
  ('40',2,'Surat Pernyataan Memahami SPK',NULL,'[]'::jsonb,15),
  ('39',2,'Surat Persetujuan Blokir & Buka Blokir Tabungan',NULL,'[]'::jsonb,16),
  ('50',2,'Surat Persetujuan Pemberian Data Pribadi',NULL,'[]'::jsonb,17),
  ('23',2,'Tanda Terima Agunan',NULL,'[]'::jsonb,18),
  ('43',2,'Tanda Terima Dokumen',NULL,'[]'::jsonb,19),
  ('52',9,'Surat Kuasa Pencairan Deposito/Penarikan Tabungan (new)',NULL,'[]'::jsonb,1)
ON CONFLICT DO NOTHING;


INSERT INTO ref_opsi (domain, kode, nama) VALUES
  ('jenis_id','1','NIK / eKTP'), ('jenis_id','3','Tax Id'),
  ('jenis_kelamin','l','Laki-Laki'), ('jenis_kelamin','p','Perempuan'),
  ('status_perkawinan','1','Belum Menikah'), ('status_perkawinan','2','Menikah'),
  ('status_perkawinan','3','Cerai'),
  ('agama','1','Islam'), ('agama','2','Kristen'), ('agama','3','Katholik'),
  ('agama','4','Budha'), ('agama','5','Hindu'), ('agama','6','Lainnya'),
  ('pendidikan','0','Lainnya'), ('pendidikan','1','Tidak Sekolah'), ('pendidikan','2','SD'),
  ('pendidikan','3','SMP'), ('pendidikan','4','SMA'), ('pendidikan','5','Diploma 1'),
  ('pendidikan','6','Diploma 2'), ('pendidikan','7','Diploma 3'), ('pendidikan','8','S-1'),
  ('pendidikan','9','S-2'), ('pendidikan','10','S-3'),
  ('status_tempat_tinggal','1','Bebas Sewa (Gratis)'),
  ('status_tempat_tinggal','2','Milik Sendiri'),
  ('status_tempat_tinggal','3','Rumah Dinas'),
  ('status_tempat_tinggal','4','Sewa/Kontrak'),
  ('status_tempat_tinggal','5','Milik Keluarga/Orang Tua'),
  ('status_tempat_tinggal','9','Lainnya'),
  ('golongan_debitur','0119','Perorangan (Bukan Penduduk)'),
  ('golongan_debitur','0148','Perorangan (Penduduk)'),
  ('sumber_penghasilan','10','Gaji/Honor'),
  ('sumber_penghasilan','22','Usaha Non Subsidi'),
  ('pisah_harta','n','Tidak'), ('pisah_harta','y','Iya'),
  ('status_pasangan','1','Istri'), ('status_pasangan','2','Suami')
ON CONFLICT DO NOTHING;

INSERT INTO ref_opsi (domain, kode, nama) VALUES
  ('hubungan_dengan_bank','0001','Nasabah'),
  ('hubungan_dengan_bank','0002','Keluarga Pengendali (PSP)'),
  ('hubungan_dengan_bank','0003','Keluarga Komisaris'),
  ('hubungan_dengan_bank','0004','Keluarga Direksi'),
  ('hubungan_dengan_bank','0005','Keluarga Karyawan (Kadiv/Wil Kebawah)'),
  ('hubungan_dengan_bank','0006','Pemegang Saham Bukan Keluarga'),
  ('hubungan_dengan_bank','0007','Pengendali'),
  ('hubungan_dengan_bank','0008','Komisaris Dan Direksi'),
  ('hubungan_dengan_bank','0009','Pejabat Eksekutif (Kabag/Cab s.d Kadiv/Wil)'),
  ('hubungan_dengan_bank','0010','Karyawan (Wakabag/Cab Kebawah)'),
  ('hubungan_dengan_bank','0013','Pejabat Non Eksekutif (Kacab/Wakadiv)')
ON CONFLICT DO NOTHING;

INSERT INTO ref_opsi (domain, kode, nama) VALUES
  ('pekerjaan','001','Accounting/Finance Officer'),
  ('pekerjaan','002','Customer Service'),
  ('pekerjaan','003','Engineering'),
  ('pekerjaan','004','Eksekutif'),
  ('pekerjaan','005','Administrasi Umum'),
  ('pekerjaan','006','Teknologi Informasi'),
  ('pekerjaan','007','Konsultan/Analis'),
  ('pekerjaan','008','Marketing'),
  ('pekerjaan','009','Pengajar (Guru, Dosen)'),
  ('pekerjaan','010','Militer'),
  ('pekerjaan','011','Pensiunan'),
  ('pekerjaan','012','Pelajar/Mahasiswa'),
  ('pekerjaan','013','Wiraswasta'),
  ('pekerjaan','014','Polisi'),
  ('pekerjaan','015','Petani'),
  ('pekerjaan','016','Nelayan'),
  ('pekerjaan','017','Peternak'),
  ('pekerjaan','018','Dokter'),
  ('pekerjaan','019','Tenaga Medis (Perawat, Bidan, Dsb)'),
  ('pekerjaan','020','Hukum (Pengacara, Notaris)'),
  ('pekerjaan','021','Perhotelan & Restoran (Koki, Bartender, Dsb)'),
  ('pekerjaan','022','Peneliti'),
  ('pekerjaan','023','Desainer'),
  ('pekerjaan','024','Arsitek'),
  ('pekerjaan','025','Pekerja Seni (Artis, Musisi, Pelukis, Dsb)'),
  ('pekerjaan','026','Pengamanan'),
  ('pekerjaan','027','Pialang/Broker'),
  ('pekerjaan','028','Distributor'),
  ('pekerjaan','029','Transportasi Udara (Pilot, Pramugari)'),
  ('pekerjaan','030','Transportasi Laut (Nahkoda, Abk)'),
  ('pekerjaan','031','Transportasi Darat (Masinis, Sopir, Kondektur)'),
  ('pekerjaan','032','Buruh (Buruh Pabrik, Buruh Bangunan, Buruh Tani)'),
  ('pekerjaan','033','Pertukangan & Pengrajin (Tukang Kayu, Pengrajin Kulit, Dll)'),
  ('pekerjaan','034','Ibu Rumah Tangga'),
  ('pekerjaan','035','Pekerja Informal (Asisten Rumah Tangga, Asongan, Dll)'),
  ('pekerjaan','036','Pejabat Negara/Penyelenggara Negara'),
  ('pekerjaan','037','Pegawai Pemerintahan/Lembaga Negara (Selain Pejabat/Penyelenggara Negara)'),
  ('pekerjaan','099','Lain-Lain')
ON CONFLICT DO NOTHING;

INSERT INTO ref_opsi (domain, kode, nama) VALUES
  ('status_pinjaman','1','Baru'), ('status_pinjaman','2','Perpanjangan'),
  ('status_pinjaman','3','Top Up'), ('status_pinjaman','5','Fasilitas Baru'),
  ('sistem_angsuran','anuitas','Anuitas'), ('sistem_angsuran','bt','Bulanan Tetap (BT)'),
  ('sistem_angsuran','efektif','Efektif'), ('sistem_angsuran','flat','Flat'),
  ('sistem_angsuran','rc','Rekening Koran (RC)'),
  ('tipe_kredit','1','Umum'), ('tipe_kredit','2','Pegawai Negeri'),
  ('tipe_kredit','3','Pegawai Swasta'), ('tipe_kredit','4','Sepeda Motor'),
  ('tipe_kredit','5','Mobil'), ('tipe_kredit','6','Cash Collateral / Likuid'),
  ('tipe_kredit','7','Karyawan'), ('tipe_kredit','8','Porsi Haji (ONH)'),
  ('tipe_kredit','9','Umroh'),
  ('jenis_penggunaan','10','Modal Kerja'), ('jenis_penggunaan','20','Investasi'),
  ('jenis_penggunaan','35','Konsumsi (Kendaraan)'), ('jenis_penggunaan','39','Konsumsi (Lainnya)'),
  ('angsuran_via','1','Datang Sendiri'), ('angsuran_via','2','Auto Debet Rekening'),
  ('angsuran_via','3','Potong Gaji'), ('angsuran_via','4','Transfer'),
  ('kewenangan','10','Kepala Cabang / Bagian'), ('kewenangan','20','Kepala Wilayah / Divisi'),
  ('kewenangan','40','Direktur Bisnis'), ('kewenangan','50','Direktur Utama'),
  ('kode_linkage','UMKM','Kredit Bunga Khusus UMKM'),
  ('agunan_ltv','1','SK PNS (Asli)'), ('agunan_ltv','2','SK PNS (Fotokopi)'),
  ('agunan_ltv','3','SK PG Swasta'), ('agunan_ltv','4','SK PG BSY'),
  ('jenis_repayment','1','Usaha (Total Plafond > 100 juta)'),
  ('jenis_repayment','2','Potong Gaji'), ('jenis_repayment','3','Back to Back'),
  ('jenis_repayment','4','Usaha (Total Plafond <= 100 juta)'),
  ('periode_laporan','1','Laporan Keuangan (Terbaru)'),
  ('jenis_laporan','1','Analisa'), ('jenis_laporan','2','Legalitas'),
  ('jenis_laporan','9','Ujicoba'),
  ('divisi_komite','1','Bisnis'), ('divisi_komite','2','Analis'),
  ('divisi_komite','3','Risiko (MR)'), ('divisi_komite','4','Legal'),
  ('divisi_komite','9','Pemutus'),
  ('keputusan_komite','1','Merekomendasikan'), ('keputusan_komite','2','Tidak Merekomendasikan'),
  ('keputusan_komite','3','Menyetujui'), ('keputusan_komite','4','Tidak Menyetujui'),
  ('status_milik','DEBITUR','Debitur'), ('status_milik','PENDAMPING','Pendamping'),
  ('status_milik','PENJAMIN','Penjamin'), ('status_milik','PEMILIK_PENGURUS','Pemilik / Pengurus'),
  ('kualitas','LANCAR','Lancar'), ('kualitas','DPK','Dalam Perhatian Khusus'),
  ('kualitas','KURANG_LANCAR','Kurang Lancar'), ('kualitas','DIRAGUKAN','Diragukan'),
  ('kualitas','MACET','Macet'),
  ('status_permohonan_slik','TETAP_JALAN','Tetap Jalan'), ('status_permohonan_slik','DIGABUNG','Digabung'),
  ('status_permohonan_slik','DILUNASI','Dilunasi'), ('status_permohonan_slik','TAKE_OVER','Take Over'),
  ('digabung_dgn_debitur','n','Tidak'), ('digabung_dgn_debitur','y','Iya')
ON CONFLICT DO NOTHING;
