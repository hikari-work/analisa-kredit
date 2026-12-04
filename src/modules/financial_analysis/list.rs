//! AKU-1: list.

use super::*;

#[derive(Deserialize)]
pub(super) struct ListQuery {
    pub(super) q: Option<String>,
    pub(super) page: Option<i64>,
    pub(super) per_page: Option<i64>,
}

pub(super) async fn list(
    State(st): State<AppState>,
    _user: AuthUser,
    Query(q): Query<ListQuery>,
) -> ApiResult<Json<List<Header>>> {
    let page = PageParams {
        page: q.page,
        per_page: q.per_page,
    }
    .resolve()?;
    let qv = q.q.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let filter = "a.deleted_at IS NULL
        AND ($1::text IS NULL
             OR lower(d.nama_sesuai_id) LIKE '%' || lower($1) || '%'
             OR a.cif LIKE $1 || '%')";

    let total: (i64,) = sqlx::query_as(&format!(
        "SELECT COUNT(*) FROM analisa_keuangan a JOIN debitur d ON d.cif=a.cif WHERE {filter}"
    ))
    .bind(qv.as_deref())
    .fetch_one(&st.pool)
    .await?;

    let rows = sqlx::query_as::<_, HeaderRow>(&format!(
        "SELECT a.id, a.cif, d.nama_sesuai_id AS nama_debitur, a.id_kredit,
                a.jenis_repayment, a.periode_laporan, a.tahun, a.catatan, a.status,
                a.finalized_at, a.created_at, a.updated_at
           FROM analisa_keuangan a JOIN debitur d ON d.cif=a.cif
          WHERE {filter}
          ORDER BY a.updated_at DESC, a.id DESC
          LIMIT $2 OFFSET $3"
    ))
    .bind(qv.as_deref())
    .bind(page.per_page)
    .bind(page.offset)
    .fetch_all(&st.pool)
    .await?;

    Ok(Json(List::new(
        rows.into_iter().map(Header::from).collect(),
        total.0,
        &page,
    )))
}
