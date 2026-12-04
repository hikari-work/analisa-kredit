//! PRM-1.

use super::*;

#[derive(Deserialize)]
pub(super) struct ListQuery {
    pub(super) page: Option<i64>,
    pub(super) per_page: Option<i64>,
    pub(super) q: Option<String>,
    pub(super) status: Option<String>,
    pub(super) kewenangan: Option<String>,
    pub(super) kantor: Option<String>,
    pub(super) id_debitur: Option<String>,
}

pub(super) const LIST_COLS: &str = "id_kredit, cif, kode_kantor, status, status_pinjaman, sistem_angsuran, \
     nominal_ajuan, plafon, jangka_waktu, suku_bunga, provisi, nominal_provisi, kewenangan, \
     tanggal_ajuan, realisasi, jatuh_tempo";

pub(super) async fn list(
    State(st): State<AppState>,
    user: AuthUser,
    Query(q): Query<ListQuery>,
) -> ApiResult<Json<List<Summary>>> {
    let page = PageParams {
        page: q.page,
        per_page: q.per_page,
    }
    .resolve()?;

    let status = optional(q.status);
    if let Some(s) = &status
        && !valid_status(s)
    {
        return Err(bad("status", "tidak dikenal"));
    }
    let authority = match optional(q.kewenangan) {
        None => None,
        Some(s) => Some(
            s.parse::<i16>()
                .ok()
                .filter(|n| matches!(n, 10 | 20 | 40 | 50))
                .ok_or_else(|| bad("kewenangan", "harus 10, 20, 40, atau 50"))?,
        ),
    };
    let office = if user.can_see_office("") {
        optional(q.kantor)
    } else {
        Some(user.kode_kantor.clone())
    };
    let qtext = optional(q.q);
    let debtor_id = optional(q.id_debitur);

    let filter = "deleted_at IS NULL
        AND ($1::text IS NULL OR id_kredit LIKE $1 || '%')
        AND ($2::text IS NULL OR status=$2)
        AND ($3::smallint IS NULL OR kewenangan=$3)
        AND ($4::text IS NULL OR kode_kantor=$4)
        AND ($5::text IS NULL OR cif::text=$5)";

    let sql = format!(
        "SELECT {LIST_COLS} FROM permohonan_kredit WHERE {filter}
          ORDER BY created_at DESC, id_kredit DESC LIMIT $6 OFFSET $7"
    );
    let rows = sqlx::query_as::<_, Summary>(&sql)
        .bind(&qtext)
        .bind(&status)
        .bind(authority)
        .bind(&office)
        .bind(&debtor_id)
        .bind(page.per_page)
        .bind(page.offset)
        .fetch_all(&st.pool)
        .await?;

    let count_sql = format!("SELECT count(*) FROM permohonan_kredit WHERE {filter}");
    let total: i64 = sqlx::query_scalar(&count_sql)
        .bind(&qtext)
        .bind(&status)
        .bind(authority)
        .bind(&office)
        .bind(&debtor_id)
        .fetch_one(&st.pool)
        .await?;

    Ok(Json(List::new(rows, total, &page)))
}
