//! Catalog lookups: opsi, laporan, kantor, ljk, sektor ekonomi, and bootstrap.

use super::*;

pub(super) async fn options(
    State(st): State<AppState>,
    _user: AuthUser,
    Path(domain): Path<String>,
) -> ApiResult<Cached<Items<RefRow>>> {
    if !is_domain(&domain) {
        return Err(ApiError::not_found("Domain opsi tidak dikenal."));
    }
    let rows = sqlx::query_as::<_, RefRow>(
        "SELECT kode, nama FROM ref_opsi WHERE domain=$1 AND aktif ORDER BY urut, kode",
    )
    .bind(domain)
    .fetch_all(&st.pool)
    .await?;
    Ok(Cached(Items::new(rows)))
}

pub(super) async fn report(
    State(st): State<AppState>,
    _user: AuthUser,
    Query(q): Query<ReportQuery>,
) -> ApiResult<Cached<Items<ReportRow>>> {
    let kind = match optional(q.jenis) {
        None => None,
        Some(s) => {
            let n: i16 = s.parse().map_err(|_| {
                ApiError::validation("jenis harus 1, 2, atau 9.")
                    .field("jenis", "harus 1, 2, atau 9")
            })?;
            if !matches!(n, 1 | 2 | 9) {
                return Err(ApiError::validation("jenis harus 1, 2, atau 9.")
                    .field("jenis", "harus 1, 2, atau 9"));
            }
            Some(n)
        }
    };
    let rows = sqlx::query_as::<_, ReportRow>(
        "SELECT kode, jenis, nama, template_key, page_breaks FROM ref_laporan
          WHERE aktif AND ($1::smallint IS NULL OR jenis=$1)
          ORDER BY jenis, urut, kode",
    )
    .bind(kind)
    .fetch_all(&st.pool)
    .await?;
    Ok(Cached(Items::new(rows)))
}

pub(super) async fn office(
    State(st): State<AppState>,
    _user: AuthUser,
    Query(q): Query<QQuery>,
) -> ApiResult<Cached<Items<RefRow>>> {
    let rows = sqlx::query_as::<_, RefRow>(
        "SELECT kode, nama FROM ref_kantor
          WHERE aktif
            AND ($1::text IS NULL OR lower(f_unaccent(nama)) LIKE '%' || lower(f_unaccent($1)) || '%'
                 OR kode LIKE '%' || $1 || '%')
          ORDER BY kode",
    )
    .bind(optional(q.q))
    .fetch_all(&st.pool)
    .await?;
    Ok(Cached(Items::new(rows)))
}

pub(super) async fn ljk(
    State(st): State<AppState>,
    _user: AuthUser,
    Query(q): Query<QQuery>,
) -> ApiResult<Cached<Items<RefRow>>> {
    let rows = sqlx::query_as::<_, RefRow>(
        "SELECT kode, nama FROM ref_ljk
          WHERE aktif
            AND ($1::text IS NULL OR lower(f_unaccent(nama)) LIKE '%' || lower(f_unaccent($1)) || '%'
                 OR kode LIKE '%' || $1 || '%')
          ORDER BY kode",
    )
    .bind(optional(q.q))
    .fetch_all(&st.pool)
    .await?;
    Ok(Cached(Items::new(rows)))
}

pub(super) async fn economic_sector(
    State(st): State<AppState>,
    _user: AuthUser,
    Query(q): Query<SectorQuery>,
) -> ApiResult<Cached<Items<RefRow>>> {
    let limit = LimitParams { limit: q.limit }.resolve(50)?;
    let rows = sqlx::query_as::<_, RefRow>(
        "SELECT kode, nama FROM ref_sektor_ekonomi
          WHERE aktif
            AND ($1::text IS NULL OR lower(f_unaccent(nama)) LIKE '%' || lower(f_unaccent($1)) || '%'
                 OR kode LIKE '%' || $1 || '%')
          ORDER BY kode LIMIT $2",
    )
    .bind(optional(q.q))
    .bind(limit)
    .fetch_all(&st.pool)
    .await?;
    Ok(Cached(Items::new(rows)))
}

pub(super) async fn bootstrap(
    State(st): State<AppState>,
    _user: AuthUser,
) -> ApiResult<Cached<Bootstrap>> {
    let offices =
        sqlx::query_as::<_, RefRow>("SELECT kode, nama FROM ref_kantor WHERE aktif ORDER BY kode")
            .fetch_all(&st.pool)
            .await?;
    let ljk =
        sqlx::query_as::<_, RefRow>("SELECT kode, nama FROM ref_ljk WHERE aktif ORDER BY kode")
            .fetch_all(&st.pool)
            .await?;
    let economic_sectors = sqlx::query_as::<_, RefRow>(
        "SELECT kode, nama FROM ref_sektor_ekonomi WHERE aktif ORDER BY kode",
    )
    .fetch_all(&st.pool)
    .await?;
    let project_locations =
        sqlx::query_as::<_, RefRow>("SELECT kode, nama FROM ref_kabupaten ORDER BY kode")
            .fetch_all(&st.pool)
            .await?;
    let collateral_kinds = sqlx::query_as::<_, CollateralKindRow>(
        "SELECT kode, nama, kelompok FROM ref_jenis_agunan WHERE aktif ORDER BY urut, kode",
    )
    .fetch_all(&st.pool)
    .await?;
    let reports = sqlx::query_as::<_, ReportRow>(
        "SELECT kode, jenis, nama, template_key, page_breaks FROM ref_laporan
          WHERE aktif ORDER BY jenis, urut, kode",
    )
    .fetch_all(&st.pool)
    .await?;
    let option_rows = sqlx::query_as::<_, OptionRow>(
        "SELECT domain, kode, nama FROM ref_opsi WHERE aktif ORDER BY domain, urut, kode",
    )
    .fetch_all(&st.pool)
    .await?;

    let mut options: BTreeMap<String, Vec<RefRow>> = DOMAINS
        .iter()
        .map(|d| (d.to_string(), Vec::new()))
        .collect();
    for r in option_rows {
        if let Some(list) = options.get_mut(&r.domain) {
            list.push(RefRow {
                kode: r.kode,
                nama: r.nama,
            });
        }
    }

    Ok(Cached(Bootstrap {
        kantor: offices,
        ljk,
        sektor_ekonomi: economic_sectors,
        lokasi_proyek: project_locations,
        jenis_agunan: collateral_kinds,
        laporan: reports,
        opsi: options,
    }))
}
