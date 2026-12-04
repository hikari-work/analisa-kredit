//! AKU-5: patch an analisa header.

use super::*;

#[derive(Deserialize)]
pub(super) struct PatchBody {
    pub(super) jenis_repayment: Option<String>,
    pub(super) periode_laporan: Option<String>,
    pub(super) tahun: Option<i16>,
    pub(super) catatan: Option<String>,
}

pub(super) async fn patch_header(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<PatchBody>,
) -> ApiResult<Json<AnalysisView>> {
    user.require_role(&["ADMIN", "ANALIS"])?;

    type Cur = (String, String, String, Option<i16>, Option<String>);
    let mut tx = st.pool.begin().await?;
    let cur: Option<Cur> = sqlx::query_as(
        "SELECT status, jenis_repayment, periode_laporan, tahun, catatan
           FROM analisa_keuangan WHERE id=$1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((status, old_kind, old_period, old_year, old_note)) = cur else {
        return Err(ApiError::not_found("Analisa keuangan tidak ditemukan."));
    };
    ensure_draft(&status)?;

    let kind = match body.jenis_repayment {
        None => None,
        Some(s) => Some(
            kind_label(&s)
                .ok_or_else(|| {
                    ApiError::validation("jenis_repayment tidak valid.")
                        .field("jenis_repayment", "harus 1..4")
                })?
                .to_string(),
        ),
    };
    let period = match body.periode_laporan {
        None => None,
        Some(s) => Some(
            period_label(&s)
                .ok_or_else(|| {
                    ApiError::validation("periode_laporan tidak valid.")
                        .field("periode_laporan", "harus 1")
                })?
                .to_string(),
        ),
    };
    if let Some(t) = body.tahun
        && !(2000..=2100).contains(&t)
    {
        return Err(
            ApiError::validation("tahun harus 2000..2100.").field("tahun", "harus 2000..2100")
        );
    }

    sqlx::query(
        "UPDATE analisa_keuangan
            SET jenis_repayment = COALESCE($2, jenis_repayment),
                periode_laporan = COALESCE($3, periode_laporan),
                tahun           = COALESCE($4, tahun),
                catatan         = COALESCE($5, catatan),
                updated_by      = $6
          WHERE id = $1",
    )
    .bind(id)
    .bind(&kind)
    .bind(&period)
    .bind(body.tahun)
    .bind(&body.catatan)
    .bind(user.id)
    .execute(&mut *tx)
    .await?;

    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "analisa_keuangan",
        Some(&id.to_string()),
        Some(json!({
            "before": {"jenis_repayment": old_kind, "periode_laporan": old_period,
                       "tahun": old_year, "catatan": old_note},
            "after": {"jenis_repayment": kind.unwrap_or(old_kind),
                      "periode_laporan": period.unwrap_or(old_period),
                      "tahun": body.tahun.or(old_year), "catatan": body.catatan.or(old_note)}
        })),
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(fetch(&st.pool, id).await?))
}
