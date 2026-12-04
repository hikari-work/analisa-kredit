//! AKU-3: detail.

use super::*;

pub(super) async fn detail(
    State(st): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<Json<AnalysisView>> {
    Ok(Json(fetch(&st.pool, id).await?))
}
