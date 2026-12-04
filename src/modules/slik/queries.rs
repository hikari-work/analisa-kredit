//! Shared SLIK read queries and the audit payload.

use super::*;

pub(super) const ITEM_COLS: &str = "s.id, s.cif, s.id_kredit, s.status_milik, s.nama_pemilik,
    s.kode_ljk, l.nama AS ljk_nama, s.nomor_pinjaman, s.sistem_angsuran,
    s.jangka_waktu, s.kualitas, s.jenis_penggunaan, s.plafon, s.bakidebet,
    s.tunggakan_bunga, s.tunggakan_pokok, s.total_angsuran, s.status_permohonan,
    s.digabung, s.keterangan, s.created_at, s.updated_at
    FROM slik s JOIN ref_ljk l ON l.kode = s.kode_ljk";

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct SlikItem {
    pub(super) id: i64,
    pub(super) cif: String,
    pub(super) id_kredit: Option<String>,
    pub(super) status_milik: String,
    pub(super) nama_pemilik: String,
    pub(super) kode_ljk: String,
    pub(super) ljk_nama: String,
    pub(super) nomor_pinjaman: Option<String>,
    pub(super) sistem_angsuran: Option<String>,
    pub(super) jangka_waktu: Option<i16>,
    pub(super) kualitas: String,
    pub(super) jenis_penggunaan: Option<String>,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) plafon: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) bakidebet: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) tunggakan_bunga: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) tunggakan_pokok: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) total_angsuran: Decimal,
    pub(super) status_permohonan: String,
    pub(super) digabung: bool,
    pub(super) keterangan: Option<String>,
    pub(super) created_at: DateTime<Utc>,
    pub(super) updated_at: DateTime<Utc>,
}

pub(super) async fn fetch_item(pool: &sqlx::PgPool, id: i64) -> ApiResult<SlikItem> {
    let sql = format!("SELECT {ITEM_COLS} WHERE s.id=$1 AND s.deleted_at IS NULL");
    sqlx::query_as::<_, SlikItem>(&sql)
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| ApiError::not_found("SLIK tidak ditemukan."))
}

pub(super) async fn credit_ctx(
    pool: &sqlx::PgPool,
    credit_id: &str,
) -> ApiResult<(String, String)> {
    sqlx::query_as::<_, (String, String)>(
        "SELECT cif, kode_kantor FROM permohonan_kredit
          WHERE id_kredit=$1 AND deleted_at IS NULL",
    )
    .bind(credit_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| ApiError::not_found("Kredit tidak ditemukan."))
}

pub(super) async fn ljk_exists(pool: &sqlx::PgPool, code: &str) -> ApiResult<bool> {
    Ok(
        sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM ref_ljk WHERE kode=$1)")
            .bind(code)
            .fetch_one(pool)
            .await?,
    )
}

pub(super) fn audit_payload(i: &SlikInput) -> Value {
    json!({
        "status_milik": i.status_milik,
        "nama_pemilik": i.nama_pemilik,
        "kode_ljk": i.kode_ljk,
        "nomor_pinjaman": i.nomor_pinjaman,
        "sistem_angsuran": i.sistem_angsuran,
        "jangka_waktu": i.jangka_waktu,
        "kualitas": i.kualitas,
        "jenis_penggunaan": i.jenis_penggunaan,
        "plafon": i.plafon,
        "bakidebet": i.bakidebet,
        "tunggakan_bunga": i.tunggakan_bunga,
        "tunggakan_pokok": i.tunggakan_pokok,
        "total_angsuran": i.total_angsuran,
        "status_permohonan": i.status_permohonan,
        "digabung": i.digabung,
        "keterangan": i.keterangan,
    })
}
