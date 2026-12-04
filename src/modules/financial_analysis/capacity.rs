//! AKU-13: repayment capacity.

use super::*;

#[derive(Deserialize)]
pub(super) struct CapacityQuery {
    pub(super) angsuran_bulanan: Option<String>,
}

pub(super) async fn capacity(
    State(st): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
    Query(q): Query<CapacityQuery>,
) -> ApiResult<Json<CapacityView>> {
    let mut tx = st.pool.begin().await?;
    let exists: Option<(i64,)> = sqlx::query_as(
        "SELECT id FROM analisa_keuangan WHERE id=$1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    if exists.is_none() {
        return Err(ApiError::not_found("Analisa keuangan tidak ditemukan."));
    }

    let depreciation: Option<Decimal> =
        sqlx::query_scalar("SELECT aktiva_aset_tetap_penyusutan FROM neraca WHERE analisa_id=$1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let agg: AggRow = sqlx::query_as(AGG_SQL).bind(id).fetch_one(&mut *tx).await?;
    let existing: Option<Decimal> = sqlx::query_scalar(
        "SELECT total_angsuran_bulanan FROM repayment_capacity WHERE analisa_id=$1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;

    let monthly = match q
        .angsuran_bulanan
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        None => existing.unwrap_or_default(),
        Some(s) => {
            let v: Decimal = s.parse().map_err(|_| {
                ApiError::validation("angsuran_bulanan harus angka.")
                    .field("angsuran_bulanan", "harus angka")
            })?;
            if v < Decimal::ZERO {
                return Err(
                    ApiError::validation("angsuran_bulanan tidak boleh negatif.")
                        .field("angsuran_bulanan", "tidak boleh negatif"),
                );
            }
            v.round_dp(2)
        }
    };

    let calc = compute_capacity(net_profit(&agg), depreciation.unwrap_or_default(), monthly);
    let view = sqlx::query_as::<_, CapacityView>(
        "INSERT INTO repayment_capacity
             (analisa_id, total_angsuran_bulanan, angsuran_tahunan, laba_bersih,
              penyusutan, kapasitas_tahunan, rasio, status, dihitung_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,now())
         ON CONFLICT (analisa_id) DO UPDATE SET
             total_angsuran_bulanan=EXCLUDED.total_angsuran_bulanan,
             angsuran_tahunan=EXCLUDED.angsuran_tahunan,
             laba_bersih=EXCLUDED.laba_bersih,
             penyusutan=EXCLUDED.penyusutan,
             kapasitas_tahunan=EXCLUDED.kapasitas_tahunan,
             rasio=EXCLUDED.rasio,
             status=EXCLUDED.status,
             dihitung_at=now()
         RETURNING analisa_id, total_angsuran_bulanan, angsuran_tahunan, laba_bersih,
                   penyusutan, kapasitas_tahunan, rasio, status, dihitung_at",
    )
    .bind(id)
    .bind(calc.total_angsuran_bulanan)
    .bind(calc.angsuran_tahunan)
    .bind(calc.laba_bersih)
    .bind(calc.penyusutan)
    .bind(calc.kapasitas_tahunan)
    .bind(calc.rasio)
    .bind(calc.status)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(view))
}
