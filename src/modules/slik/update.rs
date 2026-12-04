//! SLK-4.

use super::*;

pub(super) async fn current(st: &AppState, id: i64) -> ApiResult<(Option<String>, Option<String>)> {
    sqlx::query_as::<_, (Option<String>, Option<String>)>(
        "SELECT s.id_kredit, p.kode_kantor
           FROM slik s
           LEFT JOIN permohonan_kredit p ON p.id_kredit = s.id_kredit
          WHERE s.id=$1 AND s.deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&st.pool)
    .await?
    .ok_or_else(|| ApiError::not_found("SLIK tidak ditemukan."))
}

pub(super) async fn update(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<Value>,
) -> ApiResult<Json<SlikItem>> {
    user.require_role(&["AO", "ANALIS"])?;
    let (credit_id, office_code) = current(&st, id).await?;
    if let Some(code) = office_code.as_deref()
        && !user.can_see_office(code)
    {
        return Err(ApiError::forbidden("Kredit di luar kantor Anda."));
    }
    let input = update_body(&body)?;
    validate(&input, credit_id.is_some())?;
    if !ljk_exists(&st.pool, &input.kode_ljk).await? {
        return Err(
            ApiError::not_found("LJK tidak ditemukan.").field("kode_ljk", "tidak ditemukan")
        );
    }

    let ip = audit::client_ip(&headers);
    let mut tx = st.pool.begin().await?;
    sqlx::query(
        "UPDATE slik SET
             status_milik=$2, nama_pemilik=$3, kode_ljk=$4, nomor_pinjaman=$5,
             sistem_angsuran=$6, jangka_waktu=$7, kualitas=$8, jenis_penggunaan=$9,
             plafon=$10, bakidebet=$11, tunggakan_bunga=$12, tunggakan_pokok=$13,
             total_angsuran=$14, status_permohonan=$15, digabung=$16, keterangan=$17
         WHERE id=$1 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(input.status_milik)
    .bind(&input.nama_pemilik)
    .bind(&input.kode_ljk)
    .bind(input.nomor_pinjaman.as_deref())
    .bind(input.sistem_angsuran)
    .bind(input.jangka_waktu)
    .bind(input.kualitas)
    .bind(input.jenis_penggunaan)
    .bind(input.plafon)
    .bind(input.bakidebet)
    .bind(input.tunggakan_bunga)
    .bind(input.tunggakan_pokok)
    .bind(input.total_angsuran)
    .bind(input.status_permohonan)
    .bind(input.digabung)
    .bind(input.keterangan.as_deref())
    .execute(&mut *tx)
    .await?;
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "slik",
        Some(&id.to_string()),
        Some(audit_payload(&input)),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(fetch_item(&st.pool, id).await?))
}
