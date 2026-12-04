//! Foto rows and response shapes.

use super::*;

#[derive(Debug, sqlx::FromRow)]
pub struct PhotoRow {
    pub id: i64,
    pub entitas: String,
    pub entitas_id: String,
    pub kategori: String,
    pub jenis_usaha: Option<i16>,
    pub id_kredit: Option<String>,
    pub mime: String,
    pub size_bytes: i64,
    pub keterangan: String,
    pub kesimpulan: Option<String>,
    pub lokasi: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub urutan: i32,
    pub created_by: Uuid,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct PhotoItem {
    pub id: i64,
    pub entitas: String,
    pub entitas_id: String,
    pub kategori: String,
    pub jenis_usaha: Option<i16>,
    pub id_kredit: Option<String>,
    pub url: String,
    pub mime: String,
    pub size_bytes: i64,
    pub keterangan: String,
    pub kesimpulan: Option<String>,
    pub lokasi: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub urutan: i32,
    pub created_by: Uuid,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct ConclusionResponse {
    pub entitas: String,
    pub entitas_id: String,
    pub kategori: String,
    pub jenis_usaha: Option<i16>,
    pub id_kredit: Option<String>,
    pub kesimpulan: Option<String>,
    pub lokasi: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub jumlah_foto: i64,
}

#[derive(sqlx::FromRow)]
pub struct SummaryRow {
    pub jumlah_foto: i64,
    pub kesimpulan: Option<String>,
    pub lokasi: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}
