//! Row types, the opsi domain whitelist, the hourly cache wrapper, and the bootstrap payload.

use super::*;

pub const DOMAINS: [&str; 39] = [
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

pub fn is_domain(d: &str) -> bool {
    DOMAINS.contains(&d)
}

pub struct Cached<T>(pub T);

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
pub struct RefRow {
    pub kode: String,
    pub nama: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct IdName {
    pub id: String,
    pub nama: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct SearchRow {
    pub kode: String,
    pub nama: String,
    pub jenis: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ReportRow {
    pub kode: String,
    pub jenis: i16,
    pub nama: String,
    pub template_key: Option<String>,
    pub page_breaks: serde_json::Value,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct CollateralKindRow {
    pub kode: String,
    pub nama: String,
    pub kelompok: String,
}

#[derive(sqlx::FromRow)]
pub(super) struct OptionRow {
    pub(super) domain: String,
    pub(super) kode: String,
    pub(super) nama: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct AuditRow {
    pub id: i64,
    pub aktor: String,
    pub aksi: String,
    pub entitas: String,
    pub entitas_id: Option<String>,
    pub perubahan: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct Bootstrap {
    pub kantor: Vec<RefRow>,
    pub ljk: Vec<RefRow>,
    pub sektor_ekonomi: Vec<RefRow>,
    pub lokasi_proyek: Vec<RefRow>,
    pub jenis_agunan: Vec<CollateralKindRow>,
    pub laporan: Vec<ReportRow>,
    pub opsi: BTreeMap<String, Vec<RefRow>>,
}
