//! Foto list query: shared columns and the paged list implementation.

use super::*;

pub(super) const PHOTO_COLS: &str = "id, entitas, entitas_id, kategori, jenis_usaha, id_kredit,
        mime, size_bytes, keterangan, kesimpulan, lokasi,
        latitude::float8 AS latitude, longitude::float8 AS longitude,
        urutan, created_by, created_at";

pub(super) async fn list_impl(
    st: &AppState,
    f: &GroupQuery,
    page: Page,
) -> ApiResult<Json<List<PhotoItem>>> {
    let rows = sqlx::query_as::<_, PhotoRow>(&format!(
        "SELECT {PHOTO_COLS} FROM foto
          WHERE deleted_at IS NULL
            AND ($1::text IS NULL OR entitas=$1)
            AND ($2::text IS NULL OR entitas_id=$2)
            AND ($3::text IS NULL OR kategori=$3)
            AND ($4::smallint IS NULL OR jenis_usaha=$4)
            AND ($5::text IS NULL OR id_kredit=$5)
          ORDER BY urutan, id
          LIMIT $6 OFFSET $7"
    ))
    .bind(f.entitas.as_deref())
    .bind(f.entitas_id.as_deref())
    .bind(f.kategori.as_deref())
    .bind(f.jenis_usaha)
    .bind(f.id_kredit.as_deref())
    .bind(page.per_page)
    .bind(page.offset)
    .fetch_all(&st.pool)
    .await?;

    let total: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM foto
          WHERE deleted_at IS NULL
            AND ($1::text IS NULL OR entitas=$1)
            AND ($2::text IS NULL OR entitas_id=$2)
            AND ($3::text IS NULL OR kategori=$3)
            AND ($4::smallint IS NULL OR jenis_usaha=$4)
            AND ($5::text IS NULL OR id_kredit=$5)",
    )
    .bind(f.entitas.as_deref())
    .bind(f.entitas_id.as_deref())
    .bind(f.kategori.as_deref())
    .bind(f.jenis_usaha)
    .bind(f.id_kredit.as_deref())
    .fetch_one(&st.pool)
    .await?;

    let items = rows.into_iter().map(PhotoRow::into_item).collect();
    Ok(Json(List::new(items, total, &page)))
}
