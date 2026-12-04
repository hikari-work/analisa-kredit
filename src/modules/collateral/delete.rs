//! AGN-7: soft delete agunan.

use super::*;

pub(super) async fn delete_collateral(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    user.require_role(&["AO"])?;
    let ip = crate::shared::audit::client_ip(&headers);
    let mut tx = st.pool.begin().await?;

    let found: Option<i32> =
        sqlx::query_scalar("SELECT 1 FROM agunan WHERE id_agunan = $1 AND deleted_at IS NULL")
            .bind(&id)
            .fetch_optional(&mut *tx)
            .await?;
    if found.is_none() {
        return Err(ApiError::not_found("Agunan tidak ditemukan."));
    }
    let linked: i64 = sqlx::query_scalar("SELECT count(*) FROM agunan_kredit WHERE id_agunan = $1")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    if linked > 0 {
        return Err(ApiError::conflict("Agunan masih terhubung ke kredit."));
    }

    sqlx::query("UPDATE agunan SET deleted_at = now(), deleted_by = $2 WHERE id_agunan = $1")
        .bind(&id)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    crate::shared::audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "DELETE",
        "agunan",
        Some(&id),
        None,
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
