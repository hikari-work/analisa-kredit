//! AGN-10: unlink an agunan from a kredit.

use super::*;

pub(super) async fn delete_relation(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path((credit_id, collateral_id)): Path<(String, String)>,
) -> ApiResult<StatusCode> {
    user.require_role(&["AO"])?;
    let ip = crate::shared::audit::client_ip(&headers);
    let mut tx = st.pool.begin().await?;
    let rows = sqlx::query("DELETE FROM agunan_kredit WHERE id_agunan = $1 AND id_kredit = $2")
        .bind(&collateral_id)
        .bind(&credit_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if rows == 0 {
        return Err(ApiError::not_found("Relasi agunan tidak ditemukan."));
    }
    crate::shared::audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "DELETE",
        "agunan_kredit",
        Some(&collateral_id),
        Some(json!({ "id_kredit": credit_id })),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
