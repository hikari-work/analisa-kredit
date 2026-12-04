//! AKU-9: upsert the laba rugi header (pajak).

use super::*;

#[derive(Deserialize)]
pub(super) struct IncomeStatementBody {
    pub(super) pajak: Option<Decimal>,
}

pub(super) async fn put_income_statement(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<IncomeStatementBody>,
) -> ApiResult<Json<IncomeStatementView>> {
    user.require_role(&["ADMIN", "ANALIS"])?;
    let tax = required_money(body.pajak, "pajak")?;
    reject_negative(tax, "pajak")?;

    let mut tx = st.pool.begin().await?;
    let status = lock_header(&mut tx, id).await?;
    ensure_draft(&status)?;

    sqlx::query(
        "INSERT INTO laba_rugi (analisa_id, pajak) VALUES ($1,$2)
         ON CONFLICT (analisa_id) DO UPDATE SET pajak=EXCLUDED.pajak, updated_at=now()",
    )
    .bind(id)
    .bind(tax)
    .execute(&mut *tx)
    .await?;

    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "laba_rugi",
        Some(&id.to_string()),
        Some(json!({"after": {"pajak": tax}})),
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;

    let agg = aggregate(&st.pool, id).await?;
    let items = sqlx::query_as::<_, ItemRow>(
        "SELECT id, jenis, kelompok, coa1, keterangan, nominal
           FROM laba_rugi_item WHERE analisa_id=$1 ORDER BY jenis, kelompok, id",
    )
    .bind(id)
    .fetch_all(&st.pool)
    .await?;
    Ok(Json(build_income_statement(id, &agg, items)))
}
