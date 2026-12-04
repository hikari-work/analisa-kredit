//! Row types, the opsi domain whitelist, the hourly cache wrapper, and the bootstrap payload.

use super::*;

pub(super) const DOMAINS: [&str; 39] = [
    "jenis_id",
    "jenis_kelamin",
    "status_perkawinan",
    "agama",
    "pendidikan",
    "hubungan_dengan_bank",
    "golongan_debitur",
    "status_tempat_tinggal",
    "pekerjaan",
    "sumber_penghasilan",
    "pisah_harta",
    "status_pasangan",
    "status_pinjaman",
    "sistem_angsuran",
    "tipe_kredit",
    "jenis_penggunaan",
    "angsuran_via",
    "kewenangan",
    "kode_linkage",
    "agunan_ltv",
    "jenis_repayment",
    "periode_laporan",
    "status_milik",
    "kualitas",
    "status_permohonan_slik",
    "digabung_dgn_debitur",
    "divisi_komite",
    "keputusan_komite",
    "hi_penggunaan",
    "hi_kawasan",
    "hi_kondisi_tanah",
    "hi_kondisi_jalan",
    "hi_jalan_akses",
    "hi_posisi_tanah",
    "hi_jenis_bangunan",
    "hi_fasilitas",
    "asuransi",
    "hi_bangunan",
    "jenis_laporan",
];

pub(super) fn is_domain(d: &str) -> bool {
    DOMAINS.contains(&d)
}

pub(super) struct Cached<T>(pub(super) T);

impl<T: Serialize> IntoResponse for Cached<T> {
    fn into_response(self) -> Response {
        let mut resp = Json(self.0).into_response();
        resp.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-cache"),
        );
        resp
    }
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct RefRow {
    pub(super) kode: String,
    pub(super) nama: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct IdName {
    pub(super) id: String,
    pub(super) nama: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct SearchRow {
    pub(super) kode: String,
    pub(super) nama: String,
    pub(super) jenis: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct ReportRow {
    pub(super) kode: String,
    pub(super) jenis: i16,
    pub(super) nama: String,
    pub(super) template_key: Option<String>,
    pub(super) page_breaks: serde_json::Value,
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct CollateralKindRow {
    pub(super) kode: String,
    pub(super) nama: String,
    pub(super) kelompok: String,
}

#[derive(sqlx::FromRow)]
pub(super) struct OptionRow {
    pub(super) domain: String,
    pub(super) kode: String,
    pub(super) nama: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct AuditRow {
    pub(super) id: i64,
    pub(super) aktor: String,
    pub(super) aksi: String,
    pub(super) entitas: String,
    pub(super) entitas_id: Option<String>,
    pub(super) perubahan: Option<serde_json::Value>,
    pub(super) created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub(super) struct Bootstrap {
    pub(super) kantor: Vec<RefRow>,
    pub(super) ljk: Vec<RefRow>,
    pub(super) sektor_ekonomi: Vec<RefRow>,
    pub(super) lokasi_proyek: Vec<RefRow>,
    pub(super) jenis_agunan: Vec<CollateralKindRow>,
    pub(super) laporan: Vec<ReportRow>,
    pub(super) opsi: BTreeMap<String, Vec<RefRow>>,
}
