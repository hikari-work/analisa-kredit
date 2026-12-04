//! AGN-12 / AGN-13 aliases: same logic with an injected group.

use super::*;

pub(super) fn collateral_group(collateral_id: String) -> Group {
    Group {
        entitas: "AGUNAN".to_string(),
        entitas_id: collateral_id,
        kategori: "AGUNAN".to_string(),
        jenis_usaha: None,
        id_kredit: None,
    }
}

pub(super) async fn collateral_list_photo(
    State(st): State<AppState>,
    _user: AuthUser,
    Path(collateral_id): Path<String>,
    Query(q): Query<ListQuery>,
) -> ApiResult<Json<List<PhotoItem>>> {
    let exists: Option<(i32,)> =
        sqlx::query_as("SELECT 1 FROM agunan WHERE id_agunan=$1 AND deleted_at IS NULL")
            .bind(&collateral_id)
            .fetch_optional(&st.pool)
            .await?;
    if exists.is_none() {
        return Err(ApiError::not_found("Agunan tidak ditemukan."));
    }
    let page = page_of(q.page, q.per_page)?;
    let g = collateral_group(collateral_id);
    let f = GroupQuery {
        entitas: Some(g.entitas),
        entitas_id: Some(g.entitas_id),
        kategori: Some(g.kategori),
        jenis_usaha: None,
        id_kredit: None,
    };
    list_impl(&st, &f, page).await
}

pub(super) async fn collateral_upload_photo(
    State(st): State<AppState>,
    user: AuthUser,
    Path(collateral_id): Path<String>,
    mp: Multipart,
) -> ApiResult<(StatusCode, Json<PhotoItem>)> {
    let g = collateral_group(collateral_id);
    upload_impl(&st, &user, &g, mp).await
}
