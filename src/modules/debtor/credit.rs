//! DEB-14.

use super::*;

#[derive(Deserialize)]
pub(super) struct CreditQuery {
    pub(super) q: Option<String>,
    pub(super) limit: Option<i64>,
}

#[derive(Serialize)]
pub(super) struct CreditItem {
    pub(super) id_kredit: String,
    pub(super) label: String,
}

pub(super) async fn debtor_credits(
    State(st): State<AppState>,
    user: AuthUser,
    Path(debtor_id): Path<String>,
    Query(q): Query<CreditQuery>,
) -> ApiResult<Json<Vec<CreditItem>>> {
    if !valid_cif(&debtor_id) {
        return Err(bad("id_debitur", "harus 16 digit"));
    }
    ensure_debtor(&st, &debtor_id).await?;
    let limit = LimitParams { limit: q.limit }.resolve(50)?;
    let prefix = q.q.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let all_offices = user.can_see_office("");

    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT id_kredit, status FROM permohonan_kredit
          WHERE cif=$1 AND deleted_at IS NULL
            AND ($2::text IS NULL OR id_kredit LIKE $2 || '%')
            AND ($3 OR kode_kantor=$4)
          ORDER BY id_kredit DESC
          LIMIT $5",
    )
    .bind(&debtor_id)
    .bind(prefix.as_deref())
    .bind(all_offices)
    .bind(&user.kode_kantor)
    .bind(limit)
    .fetch_all(&st.pool)
    .await?;

    Ok(Json(
        rows.into_iter()
            .map(|(credit_id, status)| CreditItem {
                label: format!("{credit_id} - {status}"),
                id_kredit: credit_id,
            })
            .collect(),
    ))
}
