//! AGN-1: jenis agunan list.

use super::*;

#[derive(Serialize)]
pub(super) struct KindOut {
    pub(super) kode: String,
    pub(super) nama: String,
    pub(super) bentuk: &'static str,
}

pub(super) async fn list_kind(
    State(st): State<AppState>,
    _user: AuthUser,
) -> ApiResult<Json<Vec<KindOut>>> {
    let rows = sqlx::query_as::<_, (String, String, String)>(
        "SELECT kode, nama, kelompok FROM ref_jenis_agunan WHERE aktif ORDER BY urut, kode",
    )
    .fetch_all(&st.pool)
    .await?;
    let items = rows
        .into_iter()
        .map(|(code, name, group)| KindOut {
            bentuk: shape_of(&group, &code),
            kode: code,
            nama: name,
        })
        .collect();
    Ok(Json(items))
}
