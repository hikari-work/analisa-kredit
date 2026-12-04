//! LCM-8 download berkas.

use super::*;

pub(super) async fn get_document(
    State(st): State<AppState>,
    user: AuthUser,
    Path((credit_id, id)): Path<(String, String)>,
) -> ApiResult<Response> {
    let id = Uuid::parse_str(&id).map_err(|_| ApiError::not_found("Berkas tidak ditemukan."))?;

    let row: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT b.path, b.mime, b.nama_asli, pk.kode_kantor
           FROM komite_berkas b
           JOIN komite_putusan kp ON kp.id_kredit = b.id_kredit
           JOIN permohonan_kredit pk ON pk.id_kredit = b.id_kredit
          WHERE b.id = $1 AND b.id_kredit = $2 AND b.deleted_at IS NULL",
    )
    .bind(id)
    .bind(&credit_id)
    .fetch_optional(&st.pool)
    .await?;
    let Some((stored, mime, original_name, office_code)) = row else {
        return Err(ApiError::not_found("Berkas tidak ditemukan."));
    };
    if !can_see(&user, &office_code) {
        return Err(ApiError::forbidden("Di luar scope kantor Anda."));
    }

    let bytes = st.storage.get(&stored).await?;

    let ctype =
        HeaderValue::from_str(&mime).map_err(|_| ApiError::internal("Tipe berkas tidak valid."))?;
    let mut resp = bytes.into_response();
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, ctype);
    h.insert(
        header::CONTENT_DISPOSITION,
        content_disposition(&original_name),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=300"),
    );
    Ok(resp)
}
