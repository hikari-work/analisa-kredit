//! AKU-6: soft delete an analisa header.

use super::*;

pub(super) async fn delete_header(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    user.require_role_exact(&["ADMIN"])?;

    let mut tx = st.pool.begin().await?;
    let done = sqlx::query(
        "UPDATE analisa_keuangan SET deleted_at=now(), updated_by=$2
          WHERE id=$1 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(user.id)
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::not_found("Analisa keuangan tidak ditemukan."));
    }
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "DELETE",
        "analisa_keuangan",
        Some(&id.to_string()),
        None,
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
