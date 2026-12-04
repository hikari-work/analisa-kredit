//! Foto rows and response shapes.

use super::*;

#[derive(Debug, sqlx::FromRow)]
pub(super) struct PhotoRow {
    pub(super) id: i64,
    pub(super) entitas: String,
    pub(super) entitas_id: String,
    pub(super) kategori: String,
    pub(super) jenis_usaha: Option<i16>,
    pub(super) id_kredit: Option<String>,
    pub(super) mime: String,
    pub(super) size_bytes: i64,
    pub(super) keterangan: String,
    pub(super) kesimpulan: Option<String>,
    pub(super) lokasi: Option<String>,
    pub(super) latitude: Option<f64>,
    pub(super) longitude: Option<f64>,
    pub(super) urutan: i32,
    pub(super) created_by: Uuid,
    pub(super) created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub(super) struct PhotoItem {
    pub(super) id: i64,
    pub(super) entitas: String,
    pub(super) entitas_id: String,
    pub(super) kategori: String,
    pub(super) jenis_usaha: Option<i16>,
    pub(super) id_kredit: Option<String>,
    pub(super) url: String,
    pub(super) mime: String,
    pub(super) size_bytes: i64,
    pub(super) keterangan: String,
    pub(super) kesimpulan: Option<String>,
    pub(super) lokasi: Option<String>,
    pub(super) latitude: Option<f64>,
    pub(super) longitude: Option<f64>,
    pub(super) urutan: i32,
    pub(super) created_by: Uuid,
    pub(super) created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub(super) struct ConclusionResponse {
    pub(super) entitas: String,
    pub(super) entitas_id: String,
    pub(super) kategori: String,
    pub(super) jenis_usaha: Option<i16>,
    pub(super) id_kredit: Option<String>,
    pub(super) kesimpulan: Option<String>,
    pub(super) lokasi: Option<String>,
    pub(super) latitude: Option<f64>,
    pub(super) longitude: Option<f64>,
    pub(super) jumlah_foto: i64,
}

#[derive(sqlx::FromRow)]
pub(super) struct SummaryRow {
    pub(super) jumlah_foto: i64,
    pub(super) kesimpulan: Option<String>,
    pub(super) lokasi: Option<String>,
    pub(super) latitude: Option<f64>,
    pub(super) longitude: Option<f64>,
}
