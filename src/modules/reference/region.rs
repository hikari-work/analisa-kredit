//! Region lookups: provinsi, kabupaten, kecamatan, desa, and the cross-level search.

use super::*;

pub(super) async fn province(
    State(st): State<AppState>,
    _user: AuthUser,
) -> ApiResult<Cached<Items<RefRow>>> {
    let rows = sqlx::query_as::<_, RefRow>("SELECT kode, nama FROM ref_provinsi ORDER BY kode")
        .fetch_all(&st.pool)
        .await?;
    Ok(Cached(Items::new(rows)))
}

pub(super) async fn regency(
    State(st): State<AppState>,
    _user: AuthUser,
    Query(q): Query<ProvinceQuery>,
) -> ApiResult<Cached<Items<RefRow>>> {
    let province = required(q.provinsi, "provinsi")?;
    let rows = sqlx::query_as::<_, RefRow>(
        "SELECT kode, nama FROM ref_kabupaten WHERE kode_provinsi=$1 ORDER BY kode",
    )
    .bind(province)
    .fetch_all(&st.pool)
    .await?;
    Ok(Cached(Items::new(rows)))
}

pub(super) async fn district(
    State(st): State<AppState>,
    _user: AuthUser,
    Query(q): Query<RegencyQuery>,
) -> ApiResult<Cached<Items<RefRow>>> {
    let regency = required(q.kabupaten, "kabupaten")?;
    let rows = sqlx::query_as::<_, RefRow>(
        "SELECT kode, nama FROM ref_kecamatan WHERE kode_kabupaten=$1 ORDER BY kode",
    )
    .bind(regency)
    .fetch_all(&st.pool)
    .await?;
    Ok(Cached(Items::new(rows)))
}

pub(super) async fn village(
    State(st): State<AppState>,
    _user: AuthUser,
    Query(q): Query<VillageQuery>,
) -> ApiResult<Cached<Items<RefRow>>> {
    let district = required(q.kecamatan, "kecamatan")?;
    let limit = LimitParams { limit: q.limit }.resolve(50)?;
    let rows = sqlx::query_as::<_, RefRow>(
        "SELECT kode, nama FROM ref_desa
          WHERE kode_kecamatan=$1
            AND ($2::text IS NULL OR lower(f_unaccent(nama)) LIKE '%' || lower(f_unaccent($2)) || '%')
          ORDER BY nama, kode LIMIT $3",
    )
    .bind(district)
    .bind(optional(q.q))
    .bind(limit)
    .fetch_all(&st.pool)
    .await?;
    Ok(Cached(Items::new(rows)))
}

pub(super) async fn region_search(
    State(st): State<AppState>,
    _user: AuthUser,
    Query(q): Query<SearchQuery>,
) -> ApiResult<Cached<Items<SearchRow>>> {
    let query = optional(q.q).ok_or_else(|| {
        ApiError::validation("Parameter q wajib diisi.").field("q", "wajib diisi")
    })?;
    if query.chars().count() < 3 {
        return Err(ApiError::validation("q minimal 3 karakter.").field("q", "minimal 3 karakter"));
    }
    let limit = LimitParams { limit: q.limit }.resolve(50)?;
    let rows = sqlx::query_as::<_, SearchRow>(
        "SELECT kode, nama, 'desa'::text AS jenis FROM ref_desa
          WHERE lower(f_unaccent(nama)) LIKE '%' || lower(f_unaccent($1)) || '%'
         UNION ALL
         SELECT kode, nama, 'kecamatan'::text AS jenis FROM ref_kecamatan
          WHERE lower(f_unaccent(nama)) LIKE '%' || lower(f_unaccent($1)) || '%'
         ORDER BY nama, kode LIMIT $2",
    )
    .bind(&query)
    .bind(limit)
    .fetch_all(&st.pool)
    .await?;
    Ok(Cached(Items::new(rows)))
}
