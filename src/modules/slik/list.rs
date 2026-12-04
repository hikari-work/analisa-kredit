//! SLK-1.

use super::*;

#[derive(Deserialize)]
pub(super) struct ListQuery {
    pub(super) id_kredit: Option<String>,
    pub(super) id_debitur: Option<String>,
    pub(super) page: Option<i64>,
    pub(super) per_page: Option<i64>,
}

pub(super) fn non_empty(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub(super) async fn list(
    State(st): State<AppState>,
    user: AuthUser,
    Query(q): Query<ListQuery>,
) -> ApiResult<Json<List<SlikItem>>> {
    let page = PageParams {
        page: q.page,
        per_page: q.per_page,
    }
    .resolve()?;

    if let Some(credit_id) = non_empty(q.id_kredit) {
        let (_, office_code) = credit_ctx(&st.pool, &credit_id).await?;
        if !user.can_see_office(&office_code) {
            return Err(ApiError::forbidden("Kredit di luar kantor Anda."));
        }
        let total: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM slik WHERE id_kredit=$1 AND deleted_at IS NULL",
        )
        .bind(&credit_id)
        .fetch_one(&st.pool)
        .await?;
        let sql = format!(
            "SELECT {ITEM_COLS} WHERE s.id_kredit=$1 AND s.deleted_at IS NULL
              ORDER BY s.id LIMIT $2 OFFSET $3"
        );
        let items = sqlx::query_as::<_, SlikItem>(&sql)
            .bind(&credit_id)
            .bind(page.per_page)
            .bind(page.offset)
            .fetch_all(&st.pool)
            .await?;
        return Ok(Json(List::new(items, total, &page)));
    }

    if let Some(cif) = non_empty(q.id_debitur) {
        if cif.len() != 16 || !cif.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad("id_debitur", "harus 16 digit"));
        }
        let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM debitur WHERE cif=$1)")
            .bind(&cif)
            .fetch_one(&st.pool)
            .await?;
        if !exists {
            return Err(ApiError::not_found("Debitur tidak ditemukan."));
        }
        let all_offices = user.can_see_office("");
        let scope = "($2 OR s.id_kredit IS NULL OR EXISTS (
                SELECT 1 FROM permohonan_kredit p
                 WHERE p.id_kredit = s.id_kredit AND p.kode_kantor = $3))";
        let total: i64 = sqlx::query_scalar(&format!(
            "SELECT count(*) FROM slik s
              WHERE s.cif=$1 AND s.deleted_at IS NULL AND {scope}"
        ))
        .bind(&cif)
        .bind(all_offices)
        .bind(&user.kode_kantor)
        .fetch_one(&st.pool)
        .await?;
        let sql = format!(
            "SELECT {ITEM_COLS} WHERE s.cif=$1 AND s.deleted_at IS NULL AND {scope}
              ORDER BY s.id LIMIT $4 OFFSET $5"
        );
        let items = sqlx::query_as::<_, SlikItem>(&sql)
            .bind(&cif)
            .bind(all_offices)
            .bind(&user.kode_kantor)
            .bind(page.per_page)
            .bind(page.offset)
            .fetch_all(&st.pool)
            .await?;
        return Ok(Json(List::new(items, total, &page)));
    }

    Err(bad("id_kredit", "id_kredit atau id_debitur wajib diisi"))
}
