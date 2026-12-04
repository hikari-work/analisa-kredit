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
    let cif = match body.get("cif") {
        Some(v) => req_text(v.clone(), "cif")?,
        None => return Err(bad("cif", "wajib diisi")),
    };
    if !valid_cif(&cif) {
        return Err(bad("cif", "harus 16 digit"));
    }
    require_keys(&body, &REQUIRED_CREATE)?;

    let mut p = blank_profile();
    p.cif = cif.clone();
    apply_patch(&st, &mut p, body).await?;
    p.umur = Some(compute_age(p.tanggal_lahir, Utc::now().date_naive()));

    let mut tx = st.pool.begin().await?;
    insert_profile(&mut tx, &p, user.id).await?;
    let ip = audit::client_ip(&headers);
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "CREATE",
        "debitur",
        Some(&cif),
        Some(json!({"cif": p.cif, "nama_sesuai_id": p.nama_sesuai_id})),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(fetch_profile(&st, &cif).await?)))
}
