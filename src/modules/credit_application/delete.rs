//! PRM-5: delete draft.

use super::*;

pub(super) async fn delete_application(
    State(st): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> ApiResult<StatusCode> {
    user.require_role_exact(&["ADMIN"])?;
    let p = load(&st, &id).await?;
    ensure_scope(&user, &p.kode_kantor)?;
    if p.status != "DRAFT" {
        return Err(ApiError::conflict(
            "Hanya permohonan DRAFT yang dapat dihapus.",
        ));
    }
    let mut tx = st.pool.begin().await?;
    sqlx::query("UPDATE permohonan_kredit SET deleted_at=now() WHERE id_kredit=$1")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "DELETE",
        "PERMOHONAN_KREDIT",
        Some(&id),
        None,
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
