//! DEB-2/3/13.

use super::*;

pub(super) async fn get_debtor(
    State(st): State<AppState>,
    _user: AuthUser,
    Path(cif): Path<String>,
) -> ApiResult<Json<Profile>> {
    if !valid_cif(&cif) {
        return Err(bad("cif", "harus 16 digit"));
    }
    Ok(Json(fetch_profile(&st, &cif).await?))
}

pub(super) async fn update_debtor(
    State(st): State<AppState>,
    user: AuthUser,
    Path(cif): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Map<String, Value>>,
) -> ApiResult<Json<Profile>> {
    if !valid_cif(&cif) {
        return Err(bad("cif", "harus 16 digit"));
    }
    user.require_role(&["ADMIN", "AO"])?;
    let mut p = fetch_profile(&st, &cif).await?;
    let changes = Value::Object(body.clone());
    apply_patch(&st, &mut p, body).await?;
    p.umur = Some(compute_age(p.tanggal_lahir, Utc::now().date_naive()));

    let mut tx = st.pool.begin().await?;
    let duplicate: Option<(i32,)> =
        sqlx::query_as("SELECT 1 FROM debitur WHERE nik=$1 AND cif<>$2")
            .bind(&p.nik)
            .bind(&cif)
            .fetch_optional(&mut *tx)
            .await?;
    if duplicate.is_some() {
        return Err(ApiError::conflict("NIK sudah terdaftar.").field("nik", "sudah terdaftar"));
    }
    write_profile(&mut tx, &p, user.id).await?;
    let ip = audit::client_ip(&headers);
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "debitur",
        Some(&cif),
        Some(changes),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(fetch_profile(&st, &cif).await?))
}

pub(super) async fn create_debtor(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Json(body): Json<Map<String, Value>>,
) -> ApiResult<(StatusCode, Json<Profile>)> {
    user.require_role(&["ADMIN", "AO"])?;
    require_keys(&body, &REQUIRED_CREATE)?;
    let requested_cif = match body.get("cif") {
        Some(v) => {
            let cif = req_text(v.clone(), "cif")?;
            if !valid_cif(&cif) {
                return Err(bad("cif", "harus 16 digit"));
            }
            Some(cif)
        }
        None => None,
    };

    let mut p = blank_profile();
    apply_patch(&st, &mut p, body).await?;
    p.umur = Some(compute_age(p.tanggal_lahir, Utc::now().date_naive()));

    let mut tx = st.pool.begin().await?;
    let duplicate: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM debitur WHERE nik=$1")
        .bind(&p.nik)
        .fetch_optional(&mut *tx)
        .await?;
    if duplicate.is_some() {
        return Err(ApiError::conflict("NIK sudah terdaftar.").field("nik", "sudah terdaftar"));
    }
    let cif = match requested_cif {
        Some(cif) => {
            consume_cif_tx(&mut tx, user.id, &cif).await?;
            cif
        }
        None => allocate_cif_tx(&mut tx).await?,
    };
    p.cif = cif.clone();
    insert_profile(&mut tx, &p, user.id).await?;

    let ip = audit::client_ip(&headers);
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "CREATE",
        "debitur",
        Some(&cif),
        Some(json!({"cif": p.cif, "nik": p.nik, "nama_sesuai_id": p.nama_sesuai_id})),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(fetch_profile(&st, &cif).await?)))
}
