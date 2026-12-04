//! AGN-8: link an agunan to a kredit.

use super::*;

pub(super) async fn ensure_credit(
    tx: &mut Transaction<'_, Postgres>,
    credit_id: &str,
) -> ApiResult<()> {
    let found: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM permohonan_kredit WHERE id_kredit = $1 AND deleted_at IS NULL",
    )
    .bind(credit_id)
    .fetch_optional(&mut **tx)
    .await?;
    if found.is_none() {
        return Err(ApiError::not_found("Kredit tidak ditemukan."));
    }
    Ok(())
}

pub(super) async fn ensure_collateral(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
) -> ApiResult<()> {
    let found: Option<i32> =
        sqlx::query_scalar("SELECT 1 FROM agunan WHERE id_agunan = $1 AND deleted_at IS NULL")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?;
    if found.is_none() {
        return Err(ApiError::not_found("Agunan tidak ditemukan."));
    }
    Ok(())
}

pub(super) async fn create_relation(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path((credit_id, collateral_id)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    user.require_role(&["AO"])?;
    let relation = parse_relation(body)?;
    validate_relation(&relation)?;

    let ip = crate::shared::audit::client_ip(&headers);
    let mut tx = st.pool.begin().await?;
    ensure_credit(&mut tx, &credit_id).await?;
    ensure_collateral(&mut tx, &collateral_id).await?;
    ensure_guarantor(&mut tx, &relation).await?;
    insert_relation(&mut tx, &collateral_id, &credit_id, &relation, user.id).await?;
    crate::shared::audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "CREATE",
        "agunan_kredit",
        Some(&collateral_id),
        Some(json!({ "id_kredit": credit_id, "relasi": relation_payload(&relation) })),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id_agunan": collateral_id,
            "id_kredit": credit_id,
            "relasi": relation_payload(&relation),
        })),
    ))
}
