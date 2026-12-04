//! SLK-2: ringkasan.

use super::*;

#[derive(Deserialize)]
pub(super) struct IdQuery {
    pub(super) id_kredit: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Summary {
    pub(super) jumlah_fasilitas: i64,
    pub(super) jumlah_aktif: i64,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) total_plafon: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) total_bakidebet: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) total_tunggakan: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) total_angsuran: Decimal,
    pub(super) kualitas_terburuk: Option<String>,
}

pub(super) async fn summary(
    State(st): State<AppState>,
    _user: AuthUser,
    Query(q): Query<IdQuery>,
) -> ApiResult<Json<Summary>> {
    let credit_id = non_empty(q.id_kredit).ok_or_else(|| bad("id_kredit", "wajib diisi"))?;
    let row: (i64, i64, Decimal, Decimal, Decimal, Decimal, Option<String>) = sqlx::query_as(
        "SELECT count(*),
                count(*) FILTER (WHERE status_permohonan = 'TETAP_JALAN'),
                coalesce(sum(plafon), 0),
                coalesce(sum(bakidebet), 0),
                coalesce(sum(tunggakan_bunga + tunggakan_pokok), 0),
                coalesce(sum(total_angsuran), 0),
                (array_agg(kualitas ORDER BY array_position(
                    ARRAY['LANCAR','DPK','KURANG_LANCAR','DIRAGUKAN','MACET'], kualitas) DESC))[1]
           FROM slik WHERE id_kredit=$1 AND deleted_at IS NULL",
    )
    .bind(&credit_id)
    .fetch_one(&st.pool)
    .await?;
    Ok(Json(Summary {
        jumlah_fasilitas: row.0,
        jumlah_aktif: row.1,
        total_plafon: row.2,
        total_bakidebet: row.3,
        total_tunggakan: row.4,
        total_angsuran: row.5,
        kualitas_terburuk: row.6,
    }))
}
