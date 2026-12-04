//! AGN-2: form schema.

use super::*;

#[derive(Serialize)]
pub(super) struct OptionItem {
    pub(super) kode: &'static str,
    pub(super) nama: &'static str,
}

#[derive(Serialize)]
pub(super) struct Field {
    pub(super) name: &'static str,
    pub(super) label: &'static str,
    pub(super) tipe: &'static str,
    pub(super) wajib: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) sumber: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) opsi_domain: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) opsi: Option<&'static [OptionItem]>,
}

#[derive(Serialize)]
pub(super) struct Section {
    pub(super) judul: &'static str,
    pub(super) fields: Vec<Field>,
}

#[derive(Serialize)]
pub(super) struct SchemaOut {
    pub(super) kode: String,
    pub(super) nama: String,
    pub(super) bentuk: &'static str,
    pub(super) sections: Vec<Section>,
}

pub(super) fn f(
    name: &'static str,
    label: &'static str,
    field_type: &'static str,
    required: bool,
) -> Field {
    Field {
        name,
        label,
        tipe: field_type,
        wajib: required,
        min: None,
        max: None,
        sumber: None,
        opsi_domain: None,
        opsi: None,
    }
}

pub(super) fn with_min(mut f: Field, min: f64) -> Field {
    f.min = Some(min);
    f
}

pub(super) fn with_max(mut f: Field, max: f64) -> Field {
    f.max = Some(max);
    f
}

pub(super) fn with_domain(mut f: Field, domain: &'static str) -> Field {
    f.opsi_domain = Some(domain);
    f
}

pub(super) fn with_source(mut f: Field, source: &'static str) -> Field {
    f.sumber = Some(source);
    f
}

pub(super) fn with_options(mut f: Field, options: &'static [OptionItem]) -> Field {
    f.opsi = Some(options);
    f
}

pub(super) static CC_ACCOUNT_KINDS: [OptionItem; 8] = [
    OptionItem {
        kode: "211",
        nama: "211",
    },
    OptionItem {
        kode: "212",
        nama: "212",
    },
    OptionItem {
        kode: "213",
        nama: "213",
    },
    OptionItem {
        kode: "214",
        nama: "214",
    },
    OptionItem {
        kode: "215",
        nama: "215",
    },
    OptionItem {
        kode: "216",
        nama: "216",
    },
    OptionItem {
        kode: "217",
        nama: "217",
    },
    OptionItem {
        kode: "999",
        nama: "999",
    },
];

pub(super) fn sections_for(shape: &str) -> Vec<Section> {
    let mut sections = match shape {
        "TANAH_BANGUNAN" => vec![
            Section {
                judul: "Identitas Sertifikat",
                fields: vec![
                    f("nib", "NIB", "checkbox", false),
                    f("nomor_sertifikat", "Nomor SHM/SHGB/NIB", "text", true),
                    f("tanggal_sertifikat", "Tgl. Sertifikat", "date", false),
                    with_min(f("luas_tanah", "Luas Tanah (M2)", "number", true), 0.01),
                    f("luas_tanah_toleransi", "±", "checkbox", false),
                    f("asal_tanah", "Asal Tanah", "text", false),
                    f("atas_nama", "Atas Nama", "text", true),
                    f("nama_pemilik", "Nama Pemilik", "text", false),
                ],
            },
            Section {
                judul: "Karakteristik Tanah",
                fields: vec![
                    with_domain(
                        f("penggunaan", "Penggunaan Lahan", "select", false),
                        "hi_penggunaan",
                    ),
                    with_domain(f("kawasan", "Kawasan", "select", false), "hi_kawasan"),
                    with_domain(
                        f("kondisi_tanah", "Kondisi Tanah", "select", false),
                        "hi_kondisi_tanah",
                    ),
                    with_domain(
                        f("kondisi_jalan", "Kondisi Jalan", "select", false),
                        "hi_kondisi_jalan",
                    ),
                    with_domain(
                        f("jalan_akses", "Jalan Akses", "select", false),
                        "hi_jalan_akses",
                    ),
                    with_min(
                        f(
                            "jarak_jalan_raya_m",
                            "Jarak Dari Jalan Raya (Meter)",
                            "number",
                            false,
                        ),
                        0.0,
                    ),
                    with_domain(
                        f("posisi_tanah", "Posisi/Bentuk Tanah", "select", false),
                        "hi_posisi_tanah",
                    ),
                    with_domain(
                        f("fasilitas", "Fasilitas Umum", "select", false),
                        "hi_fasilitas",
                    ),
                    f("nomor_surat_ukur", "Nomor Surat Ukur", "text", false),
                    f("tanggal_ukur", "Tgl. Ukur", "date", false),
                ],
            },
            Section {
                judul: "Lokasi Agunan",
                fields: vec![
                    f("alamat", "Alamat", "text", false),
                    f("rt", "RT", "text", true),
                    f("rw", "RW", "text", true),
                    f("kode_pos", "Kode Pos", "text", false),
                    with_source(
                        f("kode_provinsi", "Propinsi", "wilayah", true),
                        "/ref/wilayah/provinsi",
                    ),
                    with_source(
                        f("kode_kabupaten", "Kabupaten/Kota", "wilayah", true),
                        "/ref/wilayah/kabupaten",
                    ),
                    with_source(
                        f("kode_kecamatan", "Kecamatan", "wilayah", true),
                        "/ref/wilayah/kecamatan",
                    ),
                    with_source(
                        f("kode_desa", "Desa/Kelurahan", "wilayah", true),
                        "/ref/wilayah/desa",
                    ),
                ],
            },
            Section {
                judul: "Nilai Tanah",
                fields: vec![
                    with_min(
                        f("nilai_pasar_tanah", "Nilai Pasar Tanah", "money", false),
                        0.0,
                    ),
                    with_min(
                        f("nilai_bank_tanah", "Nilai Bank Tanah", "money", false),
                        0.0,
                    ),
                    with_min(
                        f(
                            "nilai_appraisal_pasar_tanah",
                            "Appraisal Pasar Tanah",
                            "money",
                            false,
                        ),
                        0.0,
                    ),
                    with_min(
                        f(
                            "nilai_appraisal_likuidasi_tanah",
                            "Appraisal Likuidasi Tanah",
                            "money",
                            false,
                        ),
                        0.0,
                    ),
                ],
            },
            Section {
                judul: "Bangunan",
                fields: vec![
                    f("ada_bangunan", "Ada Bangunan", "checkbox", false),
                    f("nomor_imb", "Nomor IMB", "text", false),
                    with_domain(
                        f("jenis_bangunan", "Jenis Bangunan", "select", false),
                        "hi_jenis_bangunan",
                    ),
                    with_min(
                        f("usia_bangunan", "Usia Bangunan (Tahun)", "number", false),
                        0.0,
                    ),
                    with_min(
                        f("luas_bangunan", "Luas Bangunan (M2)", "number", false),
                        0.01,
                    ),
                    f("luas_bangunan_toleransi", "±", "checkbox", false),
                    f("penghuni_bangunan", "Penghuni Bangunan", "text", false),
                    with_min(f("jml_lantai", "Jumlah Lantai", "number", false), 0.0),
                    with_min(
                        f("jml_ruang_tidur", "Jumlah Ruang Tidur", "number", false),
                        0.0,
                    ),
                    with_min(
                        f(
                            "jml_ruang_keluarga",
                            "Jumlah Ruang Keluarga",
                            "number",
                            false,
                        ),
                        0.0,
                    ),
                    with_min(
                        f("jml_ruang_makan", "Jumlah Ruang Makan", "number", false),
                        0.0,
                    ),
                    with_min(f("jml_dapur", "Jumlah Dapur", "number", false), 0.0),
                    with_min(
                        f("jml_kamar_mandi", "Jumlah Kamar Mandi", "number", false),
                        0.0,
                    ),
                    with_min(f("jml_garasi", "Jumlah Garasi", "number", false), 0.0),
                    with_min(f("jml_teras", "Jumlah Teras", "number", false), 0.0),
                    with_min(
                        f(
                            "nilai_pasar_bangunan",
                            "Nilai Pasar Bangunan",
                            "money",
                            false,
                        ),
                        0.0,
                    ),
                    with_min(
                        f("nilai_bank_bangunan", "Nilai Bank Bangunan", "money", false),
                        0.0,
                    ),
                    with_min(
                        f(
                            "nilai_appraisal_pasar_bangunan",
                            "Appraisal Pasar Bangunan",
                            "money",
                            false,
                        ),
                        0.0,
                    ),
                    with_min(
                        f(
                            "nilai_appraisal_likuidasi_bangunan",
                            "Appraisal Likuidasi Bangunan",
                            "money",
                            false,
                        ),
                        0.0,
                    ),
                ],
            },
            Section {
                judul: "Penilaian & Asuransi",
                fields: vec![
                    f("kjpp", "KJPP", "text", false),
                    f(
                        "tanggal_penilaian_kjpp",
                        "Tgl. Penilaian KJPP",
                        "date",
                        false,
                    ),
                    with_min(f("nilai_njop", "Nilai NJOP", "money", false), 0.0),
                    with_min(f("nilai_model_a", "Nilai Model A", "money", false), 0.0),
                    f("nop_sppt", "NOP/SPPT", "text", false),
                    f("diasuransikan", "Diasuransikan", "checkbox", false),
                    f("kelebihan", "Kelebihan", "textarea", false),
                    f("kekurangan", "Kekurangan", "textarea", false),
                ],
            },
        ],
        "KENDARAAN" => vec![
            Section {
                judul: "Identitas Kendaraan",
                fields: vec![
                    f("nomor_polisi", "Nomor Polisi", "text", true),
                    f("merk", "Merk", "text", true),
                    f("tipe", "Tipe", "text", true),
                    f("model", "Model", "text", false),
                    with_min(
                        with_max(
                            f("tahun_pembuatan", "Tahun Pembuatan", "number", true),
                            2100.0,
                        ),
                        1900.0,
                    ),
                    f("warna_tnbk", "Warna TNBK", "text", false),
                    f("warna", "Warna", "text", false),
                    with_min(f("umur", "Umur (Tahun)", "number", false), 0.0),
                    with_min(f("roda", "Jumlah Roda", "number", false), 1.0),
                    f("atas_nama", "Atas Nama", "text", true),
                    f("alamat", "Alamat", "text", false),
                    with_min(f("isi_silinder", "Isi Silinder (CC)", "number", false), 1.0),
                    f("bahan_bakar", "Bahan Bakar", "text", false),
                    with_min(f("odometer", "Odometer (KM)", "number", false), 0.0),
                ],
            },
            Section {
                judul: "Dokumen & Mesin",
                fields: vec![
                    f("nomor_rangka", "Nomor Rangka", "text", false),
                    f("nomor_mesin", "Nomor Mesin", "text", true),
                    f("dikeluarkan_di", "Dikeluarkan Di", "text", false),
                    f("masa_berlaku_stnk", "Masa Berlaku STNK", "date", false),
                    f("keadaan_mesin", "Keadaan Mesin", "text", false),
                    with_min(
                        with_max(
                            f(
                                "prosentase_penyusutan",
                                "Prosentase Penyusutan (%)",
                                "number",
                                false,
                            ),
                            100.0,
                        ),
                        0.0,
                    ),
                ],
            },
        ],
        "KIOS" => vec![Section {
            judul: "Identitas Kios",
            fields: vec![
                f("nomor", "Nomor", "text", true),
                f("lokasi", "Lokasi", "text", true),
                f("atas_nama", "Atas Nama", "text", true),
            ],
        }],
        "TABUNGAN_DEPOSITO" => vec![Section {
            judul: "Rekening",
            fields: vec![
                with_options(
                    f("jenis_rekening", "Jenis Rekening", "select", true),
                    &CC_ACCOUNT_KINDS,
                ),
                f("nomor_rekening", "Nomor Rekening", "text", true),
                f("atas_nama", "Atas Nama", "text", true),
                with_min(
                    with_max(f("suku_bunga", "Suku Bunga (%)", "number", false), 100.0),
                    0.0,
                ),
                f("jatuh_tempo", "Jatuh Tempo", "date", false),
                f("pembayaran_bunga", "Pembayaran Bunga", "text", false),
                f(
                    "rekening_penerima_bunga",
                    "Rekening Penerima Bunga",
                    "text",
                    false,
                ),
                with_min(
                    f("jangka_waktu", "Jangka Waktu (Bulan)", "number", false),
                    1.0,
                ),
                f("tanggal_terbit", "Tanggal Terbit", "date", false),
                f("tanggal_blokir", "Tanggal Blokir", "date", false),
                with_min(f("nominal_blokir", "Nominal Blokir", "money", true), 0.01),
            ],
        }],
        "IJAZAH" => vec![Section {
            judul: "Identitas Ijazah",
            fields: vec![
                f("nomor", "Nomor", "text", true),
                f("tanggal", "Tanggal", "date", true),
                f("kelulusan", "Kelulusan", "text", true),
                f("atas_nama", "Atas Nama", "text", true),
                f("dikeluarkan_oleh", "Dikeluarkan Oleh", "text", true),
                f("disahkan_oleh", "Disahkan Oleh", "text", true),
            ],
        }],
        _ => vec![
            Section {
                judul: "Identitas SK",
                fields: vec![
                    f("nomor", "Nomor", "text", true),
                    f("tanggal", "Tanggal", "date", true),
                    f("judul", "Judul / Nama SK", "text", false),
                    f("golongan_jabatan", "Golongan/Jabatan", "text", false),
                    f("atas_nama", "Atas Nama", "text", true),
                    f("kelulusan", "Kelulusan", "text", false),
                    f("dikeluarkan_oleh", "Dikeluarkan Oleh", "text", false),
                    f("disahkan_oleh", "Disahkan Oleh", "text", false),
                ],
            },
            Section {
                judul: "Detail",
                fields: vec![
                    f("jenis_surat", "Jenis Surat", "text", false),
                    f("kantor_dinas", "Kantor Dinas", "text", false),
                    f("pimpinan", "Pimpinan", "text", false),
                    f("bendahara", "Bendahara", "text", false),
                    f("nip", "NIP", "text", false),
                    f("nomor_kartu", "Nomor Kartu", "text", false),
                    with_min(f("saldo", "Saldo", "money", false), 0.0),
                ],
            },
        ],
    };
    if shape != "TANAH_BANGUNAN" {
        sections.push(Section {
            judul: "Nilai Agunan",
            fields: vec![
                with_min(f("nilai_pasar", "Nilai Pasar", "money", true), 0.0),
                with_min(f("nilai_bank", "Nilai Bank", "money", true), 0.0),
                with_min(
                    f("nilai_appraisal_pasar", "Appraisal Pasar", "money", false),
                    0.0,
                ),
                with_min(
                    f(
                        "nilai_appraisal_likuidasi",
                        "Appraisal Likuidasi",
                        "money",
                        false,
                    ),
                    0.0,
                ),
            ],
        });
    }
    sections
}

pub(super) async fn form_schema(
    State(st): State<AppState>,
    _user: AuthUser,
    Path(code): Path<String>,
) -> ApiResult<Json<SchemaOut>> {
    let (name, group) = kind_info(&st.pool, &code).await?;
    let shape = shape_of(&group, &code);
    Ok(Json(SchemaOut {
        kode: code,
        nama: name,
        bentuk: shape,
        sections: sections_for(shape),
    }))
}

pub(super) async fn kind_info(pool: &PgPool, code: &str) -> ApiResult<(String, String)> {
    sqlx::query_as::<_, (String, String)>(
        "SELECT nama, kelompok FROM ref_jenis_agunan WHERE kode = $1 AND aktif",
    )
    .bind(code)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| ApiError::not_found("Jenis agunan tidak ditemukan."))
}
