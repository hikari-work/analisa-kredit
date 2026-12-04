//! PRM-8/9/10/11.

use super::*;

pub(super) async fn deviation_rows(st: &AppState, credit_id: &str) -> ApiResult<Vec<Deviation>> {
    let sql = format!(
        "SELECT {DEVIATION_COLS} FROM deviasi_kebijakan
          WHERE id_kredit=$1 AND deleted_at IS NULL ORDER BY urut, id"
    );
    Ok(sqlx::query_as::<_, Deviation>(&sql)
        .bind(credit_id)
        .fetch_all(&st.pool)
        .await?)
}

pub(super) async fn list_deviations(
    State(st): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> ApiResult<Json<Vec<Deviation>>> {
    let p = load(&st, &id).await?;
    ensure_scope(&user, &p.kode_kantor)?;
    Ok(Json(deviation_rows(&st, &id).await?))
}

pub(super) struct DeviationInput {
    pub(super) penyimpangan: String,
    pub(super) ketentuan: String,
    pub(super) dasar_pertimbangan: String,
    pub(super) urut: i16,
}

pub(super) fn parse_deviation(
    m: &Map<String, Value>,
    partial: bool,
    current: Option<&Deviation>,
) -> ApiResult<DeviationInput> {
    let pick = |field: &str, old: Option<&str>| -> ApiResult<String> {
        match m.get(field) {
            Some(v) => req_text(v, field),
            None if partial => old
                .map(str::to_string)
                .ok_or_else(|| bad(field, "wajib diisi")),
            None => Err(bad(field, "wajib diisi")),
        }
    };
    let deviation = pick("penyimpangan", current.map(|d| d.penyimpangan.as_str()))?;
    let provision = pick("ketentuan", current.map(|d| d.ketentuan.as_str()))?;
    let basis = pick(
        "dasar_pertimbangan",
        current.map(|d| d.dasar_pertimbangan.as_str()),
    )?;
    let order = match m.get("urut") {
        Some(v) => small(v, "urut")?,
        None => current.map(|d| d.urut).unwrap_or(0),
    };
    Ok(DeviationInput {
        penyimpangan: deviation,
        ketentuan: provision,
        dasar_pertimbangan: basis,
        urut: order,
    })
}

pub(super) async fn create_deviation(
    State(st): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Map<String, Value>>,
) -> ApiResult<(StatusCode, Json<Deviation>)> {
    user.require_role(&["AO", "KEPALA_CABANG"])?;
    let p = load(&st, &id).await?;
    ensure_scope(&user, &p.kode_kantor)?;
    let d = parse_deviation(&body, false, None)?;

    let sql = format!(
        "INSERT INTO deviasi_kebijakan
           (id_kredit, penyimpangan, ketentuan, dasar_pertimbangan, urut, created_by)
         VALUES ($1,$2,$3,$4,$5,$6) RETURNING {DEVIATION_COLS}"
    );
    let mut tx = st.pool.begin().await?;
    let row = sqlx::query_as::<_, Deviation>(&sql)
        .bind(&id)
        .bind(&d.penyimpangan)
        .bind(&d.ketentuan)
        .bind(&d.dasar_pertimbangan)
        .bind(d.urut)
        .bind(user.id)
        .fetch_one(&mut *tx)
        .await?;
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "CREATE",
        "DEVIA_KEBIJAKAN",
        Some(&row.id.to_string()),
        Some(json!({
            "id_kredit": id,
            "penyimpangan": d.penyimpangan,
            "ketentuan": d.ketentuan,
            "dasar_pertimbangan": d.dasar_pertimbangan,
            "urut": d.urut,
        })),
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(row)))
}

pub(super) async fn deviation_owner(st: &AppState, id: i64) -> ApiResult<(Deviation, String)> {
    let sql = format!(
        "SELECT {DEVIATION_COLS} FROM deviasi_kebijakan WHERE id=$1 AND deleted_at IS NULL"
    );
    let row = sqlx::query_as::<_, Deviation>(&sql)
        .bind(id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::not_found("Deviasi tidak ditemukan."))?;
    let code: Option<(String,)> = sqlx::query_as(
        "SELECT kode_kantor FROM permohonan_kredit WHERE id_kredit=$1 AND deleted_at IS NULL",
    )
    .bind(&row.id_kredit)
    .fetch_optional(&st.pool)
    .await?;
    let code = code
        .map(|k| k.0)
        .ok_or_else(|| ApiError::not_found("Permohonan tidak ditemukan."))?;
    Ok((row, code))
}

pub(super) async fn update_deviation(
    State(st): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Json(body): Json<Map<String, Value>>,
) -> ApiResult<Json<Deviation>> {
    user.require_role(&["AO", "KEPALA_CABANG"])?;
    let (old, code) = deviation_owner(&st, id).await?;
    ensure_scope(&user, &code)?;
    let d = parse_deviation(&body, true, Some(&old))?;

    let sql = format!(
        "UPDATE deviasi_kebijakan
            SET penyimpangan=$2, ketentuan=$3, dasar_pertimbangan=$4, urut=$5
          WHERE id=$1 AND deleted_at IS NULL RETURNING {DEVIATION_COLS}"
    );
    let mut tx = st.pool.begin().await?;
    let row = sqlx::query_as::<_, Deviation>(&sql)
        .bind(id)
        .bind(&d.penyimpangan)
        .bind(&d.ketentuan)
        .bind(&d.dasar_pertimbangan)
        .bind(d.urut)
        .fetch_one(&mut *tx)
        .await?;
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "DEVIA_KEBIJAKAN",
        Some(&id.to_string()),
        Some(json!({
            "penyimpangan": d.penyimpangan,
            "ketentuan": d.ketentuan,
            "dasar_pertimbangan": d.dasar_pertimbangan,
            "urut": d.urut,
        })),
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(row))
}

pub(super) async fn delete_deviation(
    State(st): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> ApiResult<StatusCode> {
    user.require_role(&["AO", "KEPALA_CABANG"])?;
    let (_old, code) = deviation_owner(&st, id).await?;
    ensure_scope(&user, &code)?;

    let mut tx = st.pool.begin().await?;
    sqlx::query("UPDATE deviasi_kebijakan SET deleted_at=now() WHERE id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "DELETE",
        "DEVIA_KEBIJAKAN",
        Some(&id.to_string()),
        None,
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
