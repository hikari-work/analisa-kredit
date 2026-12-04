//! AKU-7: set status DRAFT/FINAL.

use super::*;

#[derive(Deserialize)]
pub(super) struct StatusBody {
    pub(super) status: Option<String>,
}

pub(super) async fn set_status(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<StatusBody>,
) -> ApiResult<Json<AnalysisView>> {
    user.require_role(&["ADMIN", "ANALIS"])?;
    let status = required_text(body.status, "status")?.to_uppercase();
    if !matches!(status.as_str(), "DRAFT" | "FINAL") {
        return Err(
            ApiError::validation("status harus DRAFT atau FINAL.").field("status", "DRAFT|FINAL")
        );
    }

    let mut tx = st.pool.begin().await?;
    let cur = lock_header(&mut tx, id).await?;

    if status == "FINAL" {
        let balance_sheet: Option<BalanceSheetRow> = sqlx::query_as(BALANCE_SHEET_SQL)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
        let (items,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM laba_rugi_item WHERE analisa_id=$1")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
        let agg: AggRow = sqlx::query_as(AGG_SQL).bind(id).fetch_one(&mut *tx).await?;
        let balanced = balance_sheet
            .map(|n| {
                compute_balance_sheet(id, &n, net_profit(&agg))
                    .selisih
                    .is_zero()
            })
            .unwrap_or(false);
        if !balanced || items == 0 {
            return Err(ApiError::unprocessable(
                "Neraca harus seimbang dan laba rugi terisi sebelum FINAL.",
            )
            .field("selisih_aktiva_pasiva", "harus 0 dan laba rugi terisi"));
        }
    }

    sqlx::query(
        "UPDATE analisa_keuangan
            SET status=$2,
                finalized_at = CASE WHEN $2 = 'FINAL' THEN now() ELSE NULL END,
                updated_by=$3
          WHERE id=$1",
    )
    .bind(id)
    .bind(&status)
    .bind(user.id)
    .execute(&mut *tx)
    .await?;
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "STATUS_CHANGE",
        "analisa_keuangan",
        Some(&id.to_string()),
        Some(json!({"before": {"status": cur}, "after": {"status": status}})),
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(fetch(&st.pool, id).await?))
}
