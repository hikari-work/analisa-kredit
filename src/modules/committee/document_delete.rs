//! LCM-7 delete berkas.

use super::*;

pub(super) fn can_delete_document(user: &AuthUser, uploader: Uuid) -> bool {
    user.id == uploader
        || matches!(
            user.role.as_str(),
            "ADMIN" | "KEPALA_CABANG" | "KEPALA_WILAYAH" | "DIREKTUR_BISNIS" | "DIREKTUR_UTAMA"
        )
}

pub(super) async fn delete_document(
    State(st): State<AppState>,
    user: AuthUser,
    Path((credit_id, id)): Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult<StatusCode> {
    let id = Uuid::parse_str(&id).map_err(|_| ApiError::not_found("Berkas tidak ditemukan."))?;

    let row: Option<(Uuid, String, String, String)> = sqlx::query_as(
        "SELECT b.diunggah_oleh, b.nama_asli, kp.status, pk.kode_kantor
           FROM komite_berkas b
           JOIN komite_putusan kp ON kp.id_kredit = b.id_kredit
           JOIN permohonan_kredit pk ON pk.id_kredit = b.id_kredit
          WHERE b.id = $1 AND b.id_kredit = $2 AND b.deleted_at IS NULL",
    )
    .bind(id)
    .bind(&credit_id)
    .fetch_optional(&st.pool)
    .await?;
    let Some((uploader, original_name, status, office_code)) = row else {
        return Err(ApiError::not_found("Berkas tidak ditemukan."));
    };
    if !can_see(&user, &office_code) {
        return Err(ApiError::forbidden("Di luar scope kantor Anda."));
    }
    if !can_delete_document(&user, uploader) {
        return Err(ApiError::forbidden(
            "Anda tidak berhak menghapus berkas ini.",
        ));
    }
    if status == "REALIZED" {
        return Err(ApiError::conflict("Kredit sudah direalisasikan."));
    }

    let mut tx = st.pool.begin().await?;
    let res = sqlx::query(
        "UPDATE komite_berkas SET deleted_at = now()
          WHERE id = $1 AND id_kredit = $2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(&credit_id)
    .execute(&mut *tx)
    .await?;
    if res.rows_affected() == 0 {
        return Err(ApiError::not_found("Berkas tidak ditemukan."));
    }
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "DELETE",
        "komite_berkas",
        Some(&id.to_string()),
        Some(json!({"nama_asli": original_name})),
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
