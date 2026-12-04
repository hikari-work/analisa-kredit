//! SLK-5: soft delete.

use super::*;

pub(super) async fn delete(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    user.require_role(&["AO", "ANALIS"])?;
    let (_, office_code) = current(&st, id).await?;
    if let Some(code) = office_code.as_deref()
        && !user.can_see_office(code)
    {
        return Err(ApiError::forbidden("Kredit di luar kantor Anda."));
    }
    let ip = audit::client_ip(&headers);
    let mut tx = st.pool.begin().await?;
    let rows = sqlx::query("UPDATE slik SET deleted_at=now() WHERE id=$1 AND deleted_at IS NULL")
        .bind(id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if rows == 0 {
        return Err(ApiError::not_found("SLIK tidak ditemukan."));
    }
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "DELETE",
        "slik",
        Some(&id.to_string()),
        None,
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
