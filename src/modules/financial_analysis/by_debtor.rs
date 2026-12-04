//! AKU-2: by debitur + key.
use super::*;

#[derive(Deserialize)]
pub(super) struct ByDebtorQuery {
    pub(super) jenis_repayment: Option<String>,
    pub(super) periode_laporan: Option<String>,
}

pub(super) async fn by_debtor(
    State(st): State<AppState>,
    _user: AuthUser,
    Path(debtor_id): Path<String>,
    Query(q): Query<ByDebtorQuery>,
) -> ApiResult<Json<AnalysisView>> {
    if !cif_valid(&debtor_id) {
        return Err(ApiError::validation("id_debitur harus 16 digit.")
            .field("id_debitur", "harus 16 digit"));
    }
    let kind = required_text(q.jenis_repayment, "jenis_repayment")?;
    let kind = kind_label(&kind)
        .ok_or_else(|| {
            ApiError::validation("jenis_repayment tidak valid.")
                .field("jenis_repayment", "harus 1..4")
        })?
        .to_string();
    let period = required_text(q.periode_laporan, "periode_laporan")?;
    let period = period_label(&period)
        .ok_or_else(|| {
            ApiError::validation("periode_laporan tidak valid.").field("periode_laporan", "harus 1")
        })?
        .to_string();

    let row: Option<(i64,)> = sqlx::query_as(
        "SELECT id FROM analisa_keuangan
          WHERE cif=$1 AND jenis_repayment=$2 AND periode_laporan=$3 AND deleted_at IS NULL",
    )
    .bind(&debtor_id)
    .bind(&kind)
    .bind(&period)
    .fetch_optional(&st.pool)
    .await?;

    let Some((id,)) = row else {
        return Err(ApiError::not_found("Analisa keuangan belum dibuat.").field("key", "belum ada"));
    };
    Ok(Json(fetch(&st.pool, id).await?))
}
