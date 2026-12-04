//! AGN-4: create an agunan.

use super::*;

pub(super) fn body_str(map: &Map<String, Value>, key: &str) -> ApiResult<String> {
    map.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .ok_or_else(|| field_err(key, "wajib diisi"))
}

pub(super) fn object_field(map: &Map<String, Value>, key: &str) -> ApiResult<Map<String, Value>> {
    match map.get(key) {
        None => Ok(Map::new()),
        Some(Value::Object(o)) => Ok(o.clone()),
        Some(_) => Err(field_err(key, "harus objek")),
    }
}

pub(super) async fn create_collateral(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    user.require_role(&["AO"])?;
    let map = body
        .as_object()
        .ok_or_else(|| field_err("body", "harus objek"))?;
    let credit_id = body_str(map, "id_kredit")?;
    let kind_code = body_str(map, "kode_jenis")?;
    let detail = object_field(map, "detail")?;
    let relation = parse_relation(map.get("relasi").cloned().unwrap_or(Value::Null))?;
    validate_relation(&relation)?;

    let (name, group) = kind_info(&st.pool, &kind_code).await?;
    let shape = shape_of(&group, &kind_code);
    validate_detail(shape, &detail)?;
    let (market, bank, appr_p, appr_l) = parent_values(shape, &detail)?;

    let office_code: String = sqlx::query_scalar(
        "SELECT kode_kantor FROM permohonan_kredit WHERE id_kredit = $1 AND deleted_at IS NULL",
    )
    .bind(&credit_id)
    .fetch_optional(&st.pool)
    .await?
    .ok_or_else(|| ApiError::not_found("Kredit tidak ditemukan."))?;

    let ip = crate::shared::audit::client_ip(&headers);
    let mut tx = st.pool.begin().await?;
    ensure_guarantor(&mut tx, &relation).await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(&credit_id)
        .execute(&mut *tx)
        .await?;
    let seq: i64 = sqlx::query_scalar("SELECT count(*) FROM agunan WHERE id_agunan LIKE $1")
        .bind(format!("AGN-{credit_id}-%"))
        .fetch_one(&mut *tx)
        .await?;
    let id = format!("AGN-{}-{:03}", credit_id, seq + 1);

    sqlx::query(
        "INSERT INTO agunan
             (id_agunan, kode_jenis, kode_kantor, nilai_pasar, nilai_bank,
              nilai_appraisal_pasar, nilai_appraisal_likuidasi, created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind(&id)
    .bind(&kind_code)
    .bind(&office_code)
    .bind(market)
    .bind(bank)
    .bind(appr_p)
    .bind(appr_l)
    .bind(user.id)
    .execute(&mut *tx)
    .await?;

    insert_detail(&mut tx, shape, &id, &detail).await?;
    insert_relation(&mut tx, &id, &credit_id, &relation, user.id).await?;
    crate::shared::audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "CREATE",
        "agunan",
        Some(&id),
        Some(json!({
            "kode_jenis": kind_code,
            "id_kredit": credit_id,
            "relasi": relation_payload(&relation),
        })),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    let detail_out = Value::Object(detail_payload(&id, shape, &detail));
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id_agunan": id,
            "legacy_id_agunan": Value::Null,
            "kode_jenis": kind_code,
            "nama_jenis": name,
            "bentuk": shape,
            "nilai_pasar": f64v(market),
            "nilai_bank": f64v(bank),
            "nilai_appraisal_pasar": f64v(appr_p),
            "nilai_appraisal_likuidasi": f64v(appr_l),
            "detail": detail_out,
            "relasi": relation_payload(&relation),
        })),
    ))
}
