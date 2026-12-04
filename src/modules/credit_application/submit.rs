//! PRM-6: submit.

use super::*;

pub(super) async fn submit(
    State(st): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> ApiResult<Json<CreditApplication>> {
    user.require_role(&["AO", "KEPALA_CABANG"])?;
    let mut p = load(&st, &id).await?;
    ensure_scope(&user, &p.kode_kantor)?;
    if p.status != "DRAFT" {
        return Err(ApiError::conflict("Permohonan bukan DRAFT."));
    }
    validate(&p, true)?;

    p.status = "DIAJUKAN".into();
    let ip = audit::client_ip(&headers);
    let mut tx = st.pool.begin().await?;
    write_update(&mut tx, &p).await?;
    sqlx::query(
        "INSERT INTO komite_putusan (id_kredit, kewenangan, status)
         VALUES ($1,$2,'SUBMITTED') ON CONFLICT DO NOTHING",
    )
    .bind(&p.id_kredit)
    .bind(p.kewenangan)
    .execute(&mut *tx)
    .await?;
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "STATUS_CHANGE",
        "PERMOHONAN_KREDIT",
        Some(&p.id_kredit),
        Some(json!({"dari": "DRAFT", "ke": "DIAJUKAN", "alasan": null})),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(load(&st, &id).await?))
}
