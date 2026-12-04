//! Foto CRUD, kesimpulan, and the file download handler.

use super::*;

pub(super) async fn list_photo(
    State(st): State<AppState>,
    _user: AuthUser,
    Query(q): Query<ListQuery>,
) -> ApiResult<Json<List<PhotoItem>>> {
    let f = q.filters();
    check_filters(&f)?;
    let page = page_of(q.page, q.per_page)?;
    list_impl(&st, &f, page).await
}

pub(super) async fn upload_photo(
    State(st): State<AppState>,
    user: AuthUser,
    Query(q): Query<GroupQuery>,
    mp: Multipart,
) -> ApiResult<(StatusCode, Json<PhotoItem>)> {
    let g = normalize_group(&q)?;
    upload_impl(&st, &user, &g, mp).await
}

pub(super) async fn patch_photo(
    State(st): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Json(body): Json<serde_json::Value>,
) -> ApiResult<Json<PhotoItem>> {
    let patch: PatchBody = serde_json::from_value(body).map_err(|_| {
        ApiError::validation("Body hanya boleh berisi keterangan.")
            .field("keterangan", "field lain ditolak")
    })?;
    let description = required(patch.keterangan, "keterangan")?;
    if description.chars().count() > 255 {
        return Err(ApiError::validation("keterangan maksimal 255 karakter.")
            .field("keterangan", "maksimal 255 karakter"));
    }

    let owner: Option<(Uuid,)> =
        sqlx::query_as("SELECT created_by FROM foto WHERE id=$1 AND deleted_at IS NULL")
            .bind(id)
            .fetch_optional(&st.pool)
            .await?;
    let Some((created_by,)) = owner else {
        return Err(ApiError::not_found("Foto tidak ditemukan."));
    };
    if !can_write(&user, created_by) {
        return Err(ApiError::forbidden("Anda tidak berhak mengubah foto ini."));
    }

    let mut tx = st.pool.begin().await?;
    let updated = sqlx::query_as::<_, PhotoRow>(&format!(
        "UPDATE foto SET keterangan=$2
          WHERE id=$1 AND deleted_at IS NULL
          RETURNING {PHOTO_COLS}"
    ))
    .bind(id)
    .bind(description.as_str())
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = updated else {
        return Err(ApiError::not_found("Foto tidak ditemukan."));
    };
    let id_str = id.to_string();
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "foto",
        Some(id_str.as_str()),
        Some(json!({ "keterangan": &description })),
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(row.into_item()))
}

pub(super) async fn delete_photo(
    State(st): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    let owner: Option<(Uuid,)> =
        sqlx::query_as("SELECT created_by FROM foto WHERE id=$1 AND deleted_at IS NULL")
            .bind(id)
            .fetch_optional(&st.pool)
            .await?;
    let Some((created_by,)) = owner else {
        return Err(ApiError::not_found("Foto tidak ditemukan."));
    };
    if user.role != "ADMIN" && user.id != created_by {
        return Err(ApiError::forbidden(
            "Hanya ADMIN atau pembuat yang boleh menghapus.",
        ));
    }

    let mut tx = st.pool.begin().await?;
    let res = sqlx::query(
        "UPDATE foto SET deleted_at=now(), deleted_by=$2
          WHERE id=$1 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(user.id)
    .execute(&mut *tx)
    .await?;
    if res.rows_affected() == 0 {
        return Err(ApiError::not_found("Foto tidak ditemukan."));
    }
    let id_str = id.to_string();
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "DELETE",
        "foto",
        Some(id_str.as_str()),
        None,
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn file_photo(
    State(st): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<Response> {
    let row: Option<(String, String)> =
        sqlx::query_as("SELECT path, mime FROM foto WHERE id=$1 AND deleted_at IS NULL")
            .bind(id)
            .fetch_optional(&st.pool)
            .await?;
    let Some((stored, mime)) = row else {
        return Err(ApiError::not_found("Foto tidak ditemukan."));
    };

    let bytes = st.storage.get(&stored).await?;

    let fname = stored
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("berkas");

    let ctype =
        HeaderValue::from_str(&mime).map_err(|_| ApiError::internal("Tipe berkas tidak valid."))?;
    let cdisp = HeaderValue::from_str(&format!("inline; filename=\"{fname}\""))
        .map_err(|_| ApiError::internal("Nama berkas tidak valid."))?;

    let mut resp = bytes.into_response();
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, ctype);
    h.insert(header::CONTENT_DISPOSITION, cdisp);
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=300"),
    );
    Ok(resp)
}

pub(super) const SUMMARY_SQL: &str = "SELECT count(*) OVER () AS jumlah_foto, kesimpulan, lokasi,
        latitude::float8 AS latitude, longitude::float8 AS longitude
   FROM foto
  WHERE entitas=$1 AND entitas_id=$2 AND kategori=$3
    AND jenis_usaha IS NOT DISTINCT FROM $4::smallint
    AND id_kredit IS NOT DISTINCT FROM $5::text
    AND deleted_at IS NULL
  ORDER BY id
  LIMIT 1";

pub(super) fn group_response(g: &Group, s: SummaryRow) -> ConclusionResponse {
    ConclusionResponse {
        entitas: g.entitas.clone(),
        entitas_id: g.entitas_id.clone(),
        kategori: g.kategori.clone(),
        jenis_usaha: g.jenis_usaha,
        id_kredit: g.id_kredit.clone(),
        kesimpulan: s.kesimpulan,
        lokasi: s.lokasi,
        latitude: s.latitude,
        longitude: s.longitude,
        jumlah_foto: s.jumlah_foto,
    }
}

pub(super) async fn get_conclusion(
    State(st): State<AppState>,
    _user: AuthUser,
    Query(q): Query<GroupQuery>,
) -> ApiResult<Json<ConclusionResponse>> {
    let g = normalize_group(&q)?;
    let summary = sqlx::query_as::<_, SummaryRow>(SUMMARY_SQL)
        .bind(&g.entitas)
        .bind(&g.entitas_id)
        .bind(&g.kategori)
        .bind(g.jenis_usaha)
        .bind(g.id_kredit.as_deref())
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::not_found("Grup foto belum memiliki foto."))?;
    Ok(Json(group_response(&g, summary)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PatchBody {
    pub(super) keterangan: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct ConclusionBody {
    pub(super) kesimpulan: Option<String>,
    pub(super) lokasi: Option<String>,
    pub(super) latitude: Option<f64>,
    pub(super) longitude: Option<f64>,
}

pub(super) async fn put_conclusion(
    State(st): State<AppState>,
    user: AuthUser,
    Query(q): Query<GroupQuery>,
    Json(body): Json<ConclusionBody>,
) -> ApiResult<Json<ConclusionResponse>> {
    user.require_role(&["AO", "ANALIS"])?;
    let g = normalize_group(&q)?;

    let conclusion = required(body.kesimpulan, "kesimpulan")?;
    if conclusion.chars().count() > 2000 {
        return Err(ApiError::validation("kesimpulan maksimal 2000 karakter.")
            .field("kesimpulan", "maksimal 2000 karakter"));
    }

    let location_input = body
        .lokasi
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let location = match g.kategori.as_str() {
        "USAHA" => match location_input {
            Some(s) if s.chars().count() <= 255 => Some(s),
            Some(_) => {
                return Err(ApiError::validation("lokasi maksimal 255 karakter.")
                    .field("lokasi", "maksimal 255 karakter"));
            }
            None => {
                return Err(ApiError::validation("lokasi wajib untuk USAHA.")
                    .field("lokasi", "wajib diisi"));
            }
        },
        "AGUNAN" => match location_input {
            Some(s) if s.chars().count() <= 255 => Some(s),
            Some(_) => {
                return Err(ApiError::validation("lokasi maksimal 255 karakter.")
                    .field("lokasi", "maksimal 255 karakter"));
            }
            None => None,
        },
        _ => {
            if location_input.is_some() {
                return Err(
                    ApiError::validation("lokasi harus null untuk kategori ini.")
                        .field("lokasi", "harus null"),
                );
            }
            None
        }
    };

    let (latitude, longitude) = match (body.latitude, body.longitude) {
        (Some(la), Some(lo)) => {
            if !(-90.0..=90.0).contains(&la) {
                return Err(ApiError::validation("latitude harus -90..90.")
                    .field("latitude", "harus -90..90"));
            }
            if !(-180.0..=180.0).contains(&lo) {
                return Err(ApiError::validation("longitude harus -180..180.")
                    .field("longitude", "harus -180..180"));
            }
            (Some(la), Some(lo))
        }
        (None, None) => (None, None),
        _ => {
            return Err(
                ApiError::validation("latitude dan longitude harus diisi berpasangan.")
                    .field("latitude", "harus berpasangan dengan longitude")
                    .field("longitude", "harus berpasangan dengan latitude"),
            );
        }
    };

    let mut tx = st.pool.begin().await?;
    let res = sqlx::query(
        "UPDATE foto
            SET kesimpulan=$1, lokasi=$2,
                latitude=$3::float8::numeric, longitude=$4::float8::numeric
          WHERE entitas=$5 AND entitas_id=$6 AND kategori=$7
            AND jenis_usaha IS NOT DISTINCT FROM $8::smallint
            AND id_kredit IS NOT DISTINCT FROM $9::text
            AND deleted_at IS NULL",
    )
    .bind(&conclusion)
    .bind(location.as_deref())
    .bind(latitude)
    .bind(longitude)
    .bind(&g.entitas)
    .bind(&g.entitas_id)
    .bind(&g.kategori)
    .bind(g.jenis_usaha)
    .bind(g.id_kredit.as_deref())
    .execute(&mut *tx)
    .await?;
    if res.rows_affected() == 0 {
        return Err(ApiError::not_found("Grup foto belum memiliki foto."));
    }

    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "foto",
        Some(g.entitas_id.as_str()),
        Some(json!({
            "grup": {
                "entitas": g.entitas,
                "kategori": g.kategori,
                "jenis_usaha": g.jenis_usaha,
                "id_kredit": g.id_kredit,
            },
            "jumlah_foto": res.rows_affected(),
        })),
        None,
    )
    .await?;
    tx.commit().await?;

    Ok(Json(ConclusionResponse {
        entitas: g.entitas,
        entitas_id: g.entitas_id,
        kategori: g.kategori,
        jenis_usaha: g.jenis_usaha,
        id_kredit: g.id_kredit,
        kesimpulan: Some(conclusion),
        lokasi: location,
        latitude,
        longitude,
        jumlah_foto: res.rows_affected() as i64,
    }))
}
