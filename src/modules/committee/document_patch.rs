//! LCM-6 patch berkas.

use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PatchDocumentBody {
    pub(super) keterangan: String,
}

pub(super) async fn patch_document(
    State(st): State<AppState>,
    user: AuthUser,
    Path((credit_id, id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult<Json<Value>> {
    let id = Uuid::parse_str(&id).map_err(|_| ApiError::not_found("Berkas tidak ditemukan."))?;
    let body: PatchDocumentBody = parse_body(body)?;
    if body.keterangan.chars().count() > 500 {
        return Err(ApiError::validation("keterangan maksimal 500 karakter.")
            .field("keterangan", "maksimal 500 karakter"));
    }

    let owner: Option<(Uuid, Option<String>)> = sqlx::query_as(
        "SELECT diunggah_oleh, keterangan
           FROM komite_berkas
          WHERE id = $1 AND id_kredit = $2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(&credit_id)
    .fetch_optional(&st.pool)
    .await?;
    let Some((uploader, before)) = owner else {
        return Err(ApiError::not_found("Berkas tidak ditemukan."));
    };
    if uploader != user.id {
        return Err(ApiError::forbidden(
            "Hanya pengunggah yang boleh mengubah berkas ini.",
        ));
    }

    let mut tx = st.pool.begin().await?;
    sqlx::query(
        "UPDATE komite_berkas SET keterangan = $3
          WHERE id = $1 AND id_kredit = $2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(&credit_id)
    .bind(&body.keterangan)
    .execute(&mut *tx)
    .await?;
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "komite_berkas",
        Some(&id.to_string()),
        Some(json!({"before": {"keterangan": before}, "after": {"keterangan": &body.keterangan}})),
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;

    let row: DocumentRow = sqlx::query_as(
        "SELECT b.id, b.kategori, b.nama_asli, b.ukuran, b.mime, b.keterangan,
                u.nama AS petugas, b.created_at
           FROM komite_berkas b
           LEFT JOIN pengguna u ON u.id = b.diunggah_oleh
          WHERE b.id = $1 AND b.id_kredit = $2 AND b.deleted_at IS NULL",
    )
    .bind(id)
    .bind(&credit_id)
    .fetch_one(&st.pool)
    .await?;

    Ok(Json(json!({
        "id": row.id,
        "kategori": row.kategori,
        "nama_asli": row.nama_asli,
        "ukuran": row.ukuran,
        "mime": row.mime,
        "keterangan": row.keterangan,
        "petugas": row.petugas,
        "created_at": row.created_at,
    })))
}
