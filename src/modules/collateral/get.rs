//! AGN-5: get one agunan.

use super::*;

#[derive(sqlx::FromRow)]
pub(super) struct CollateralBase {
    pub(super) id_agunan: String,
    pub(super) legacy_id_agunan: Option<String>,
    pub(super) kode_jenis: String,
    pub(super) nama_jenis: String,
    pub(super) kelompok: String,
    pub(super) kode_kantor: String,
    pub(super) nilai_pasar: Decimal,
    pub(super) nilai_bank: Decimal,
    pub(super) nilai_appraisal_pasar: Decimal,
    pub(super) nilai_appraisal_likuidasi: Decimal,
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct RelationOut {
    pub(super) id_kredit: String,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) nilai_diagunkan: Decimal,
    pub(super) pengikatan: String,
    pub(super) peringkat: Option<i16>,
    #[serde(serialize_with = "dec_ser::serialize_option")]
    pub(super) nilai_pengikatan: Option<Decimal>,
    pub(super) notaris: Option<String>,
    pub(super) id_penjamin: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct PhotoOut {
    pub(super) id: i64,
    pub(super) entitas: String,
    pub(super) entitas_id: String,
    pub(super) kategori: String,
    pub(super) keterangan: String,
    pub(super) mime: String,
    pub(super) size_bytes: i64,
    pub(super) urutan: i32,
    pub(super) created_at: DateTime<Utc>,
}

pub(super) async fn get_collateral(
    State(st): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let base = sqlx::query_as::<_, CollateralBase>(
        "SELECT a.id_agunan, a.legacy_id_agunan, a.kode_jenis,
                j.nama AS nama_jenis, j.kelompok, a.kode_kantor,
                a.nilai_pasar, a.nilai_bank,
                a.nilai_appraisal_pasar, a.nilai_appraisal_likuidasi
           FROM agunan a
           JOIN ref_jenis_agunan j ON j.kode = a.kode_jenis
          WHERE a.id_agunan = $1 AND a.deleted_at IS NULL",
    )
    .bind(&id)
    .fetch_optional(&st.pool)
    .await?
    .ok_or_else(|| ApiError::not_found("Agunan tidak ditemukan."))?;

    let relations = sqlx::query_as::<_, RelationOut>(
        "SELECT id_kredit, nilai_diagunkan, pengikatan, peringkat,
                nilai_pengikatan, notaris, id_penjamin
           FROM agunan_kredit WHERE id_agunan = $1
          ORDER BY id_kredit",
    )
    .bind(&id)
    .fetch_all(&st.pool)
    .await?;

    let photos = sqlx::query_as::<_, PhotoOut>(
        "SELECT id, entitas, entitas_id, kategori, keterangan, mime,
                size_bytes, urutan, created_at
           FROM foto
          WHERE entitas = 'AGUNAN' AND entitas_id = $1 AND deleted_at IS NULL
          ORDER BY urutan, id",
    )
    .bind(&id)
    .fetch_all(&st.pool)
    .await?;

    let shape = shape_of(&base.kelompok, &base.kode_jenis);
    let table = child_table(shape);
    let sql = format!("SELECT to_jsonb(t) - 'id_agunan' FROM {table} t WHERE t.id_agunan = $1");
    let detail: Option<Value> = sqlx::query_scalar(&sql)
        .bind(&id)
        .fetch_optional(&st.pool)
        .await?;

    let status = if relations.is_empty() {
        "AKTIF"
    } else {
        "DIAGUNKAN"
    };
    Ok(Json(json!({
        "id_agunan": base.id_agunan,
        "legacy_id_agunan": base.legacy_id_agunan,
        "kode_jenis": base.kode_jenis,
        "nama_jenis": base.nama_jenis,
        "bentuk": shape,
        "kode_kantor": base.kode_kantor,
        "nilai_pasar": f64v(base.nilai_pasar),
        "nilai_bank": f64v(base.nilai_bank),
        "nilai_appraisal_pasar": f64v(base.nilai_appraisal_pasar),
        "nilai_appraisal_likuidasi": f64v(base.nilai_appraisal_likuidasi),
        "status": status,
        "detail": detail.unwrap_or(Value::Null),
        "relasi": relations,
        "foto": photos,
    })))
}
